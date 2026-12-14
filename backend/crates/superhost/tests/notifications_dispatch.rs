// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io;
use std::sync::{Arc, Mutex, OnceLock};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use common::{TestKeys, add_member, insert_org, insert_user, send, state_with_db, token_for};
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tower::ServiceExt;
use uuid::Uuid;

const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";
const PLUNK_KEY: &str = "plunk_secret_example_1234";
const APPSTRACT_KEY: &str = "appstract_key_example_1234";
const ONESIGNAL_KEY: &str = "os_v2_app_testkey0123456789abcdef";
const ONESIGNAL_APP: &str = "2b4f7a2e-9c1d-4f6a-8e3b-1a2b3c4d5e6f";
const ONESIGNAL_SMS_FROM: &str = "MG0123456789abcdef0123456789abcdef";
const GHANA: &str = "+233241234567";
const INTERNATIONAL: &str = "+4400000001";

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

// ---------------------------------------------------------------------------------------------
// Tracing capture: a log line may not carry a code, a number or a body.
// ---------------------------------------------------------------------------------------------

struct Sink(Arc<Mutex<Vec<u8>>>);

impl io::Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn captured() -> Arc<Mutex<Vec<u8>>> {
    static BUFFER: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    BUFFER
        .get_or_init(|| {
            let buffer = Arc::new(Mutex::new(Vec::new()));
            let writer = Arc::clone(&buffer);
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::TRACE)
                .with_writer(move || Sink(Arc::clone(&writer)))
                .finish();
            let _ = tracing::subscriber::set_global_default(subscriber);
            buffer
        })
        .clone()
}

fn logs() -> String {
    String::from_utf8_lossy(&captured().lock().unwrap()).into_owned()
}

/// The captured lines that contain `needle`, cut to 400 characters. The target is at the start of each line.
fn log_lines_with(needle: &str) -> Vec<String> {
    logs()
        .lines()
        .filter(|line| line.contains(needle))
        .map(|line| line.chars().take(400).collect())
        .collect()
}

fn fresh_code() -> String {
    format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000)
}

// ---------------------------------------------------------------------------------------------
// Stand-in providers.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum Reply {
    Answer(u16, &'static str),
    Reset,
}

#[derive(Debug, Clone, Default)]
struct Seen {
    head: String,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_owned())
        })
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

struct Stand {
    base_url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: JoinHandle<()>,
}

impl Stand {
    async fn serve(reply: Reply) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let Some(request) = read_request(&mut stream).await else {
                    continue;
                };
                log.lock().unwrap().push(request);
                match reply {
                    Reply::Answer(status, body) => {
                        let response = format!(
                            "HTTP/1.1 {status} Stand-in\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                    Reply::Reset => {
                        let _ = stream.shutdown().await;
                    }
                }
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            seen,
            task,
        }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn read_request(stream: &mut TcpStream) -> Option<Seen> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let probe = Seen {
        head: head.clone(),
        body: String::new(),
    };
    let length = probe
        .header("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    while buffer.len() < header_end + length {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let end = (header_end + length).min(buffer.len());
    Some(Seen {
        head,
        body: String::from_utf8_lossy(&buffer[header_end..end]).into_owned(),
    })
}

struct Providers {
    plunk: Stand,
    appstract: Stand,
    onesignal: Stand,
}

impl Providers {
    async fn answering(plunk: Reply, appstract: Reply, onesignal: Reply) -> Self {
        Self {
            plunk: Stand::serve(plunk).await,
            appstract: Stand::serve(appstract).await,
            onesignal: Stand::serve(onesignal).await,
        }
    }

    fn endpoints(&self) -> ProviderEndpoints {
        ProviderEndpoints {
            plunk: self.plunk.base_url.clone(),
            appstract_sms: self.appstract.base_url.clone(),
            onesignal: self.onesignal.base_url.clone(),
            paystack: "http://127.0.0.1:9".to_owned(),
        }
    }
}

const PLUNK_OK: &str = r#"{"success":true,"data":{"contact":"cnt_1","event":"evt_1"}}"#;
const APPSTRACT_OK: &str = r#"{"id":"msg_1","to":"+233241234567","status":"queued","encoding":"GSM-7","segments":1,"test":false}"#;
const ONESIGNAL_OK: &str = r#"{"id":"c3d1e2f0-1234-4abc-9def-0123456789ab","recipients":1}"#;
const ONESIGNAL_EMPTY: &str = r#"{"id":""}"#;
const ONESIGNAL_BAD: &str = r#"{"errors":["the recipient is not valid"]}"#;
const APPSTRACT_BAD: &str = r#"{"error":{"code":"validation_error","message":"bad"}}"#;

// ---------------------------------------------------------------------------------------------
// World: a storefront with an owner and the provider rows a test enables.
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    sqlx::query("UPDATE app.organizations SET is_storefront = true WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    let manager = insert_user(&pool, "sub-manager", "manager@ebaarhomes.test", "Mina").await;
    add_member(&pool, org, manager, "manager").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        keys,
        pool,
        org,
    }
}

impl World {
    fn apps(&self, endpoints: ProviderEndpoints) -> (Router, Router) {
        let state = state_with_db(self.pool.clone(), &self.keys)
            .with_app_env("production")
            .with_internal_token(Some(INTERNAL))
            .with_admin_url(Some("https://app.example.test"))
            .with_encryption_key(Some(master_key()))
            .with_provider_endpoints(endpoints);
        (
            superhost::router().with_state(state.clone()),
            superhost::internal::router().with_state(state),
        )
    }

    async fn enable(&self, app: &Router, provider: &str, config: Value, api_key: &str) {
        let (status, body) = send(
            app,
            Method::PUT,
            &format!("/integrations/{provider}"),
            Some(self.owner.as_str()),
            Some(self.org),
            Some(json!({ "config": config, "secrets": { "apiKey": api_key }, "enabled": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn switches(&self, app: &Router, body: Value) {
        let (status, answer) = send(
            app,
            Method::PUT,
            "/notifications/settings",
            Some(self.owner.as_str()),
            Some(self.org),
            Some(body),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }

    async fn attempts(&self) -> Vec<(i16, String, String, Option<String>)> {
        sqlx::query_as(
            "SELECT seq, provider, status::text, error_code
               FROM app.notification_attempts
              WHERE org_id = $1
              ORDER BY created_at, seq",
        )
        .bind(self.org)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn log(&self) -> Vec<(String, String, Option<String>, i16)> {
        sqlx::query_as(
            "SELECT provider, status::text, route, attempt_count
               FROM app.notification_log
              WHERE org_id = $1
              ORDER BY created_at, id",
        )
        .bind(self.org)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

fn switch_body(
    email: &str,
    ghana: &str,
    fallback: bool,
    intl: (bool, i64),
    otp: (bool, bool),
) -> Value {
    json!({
        "emailProvider": email,
        "ghanaSmsProvider": ghana,
        "fallbackEnabled": fallback,
        "internationalSms": {
            "enabled": intl.0,
            "dailyCap": intl.1,
            "countryPrefixes": ["+44", "+33", "+34", "+39", "+41"]
        },
        "otp": { "viaOnesignal": otp.0, "internationalEnabled": otp.1 },
        "pushEnabled": false
    })
}

fn plunk_config() -> Value {
    json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes" })
}

fn onesignal_config() -> Value {
    json!({
        "appId": ONESIGNAL_APP,
        "emailFromAddress": "bookings@ebaarhomes.com",
        "emailFromName": "Ebaar Homes",
        "smsFrom": ONESIGNAL_SMS_FROM
    })
}

fn appstract_config() -> Value {
    json!({ "senderId": "EbaarHomes" })
}

async fn enable_all(w: &World, app: &Router) {
    w.enable(app, "plunk", plunk_config(), PLUNK_KEY).await;
    w.enable(app, "appstract_sms", appstract_config(), APPSTRACT_KEY)
        .await;
    w.enable(app, "onesignal", onesignal_config(), ONESIGNAL_KEY)
        .await;
}

async fn otp(app: &Router, body: Value) -> (StatusCode, HeaderMap, Value) {
    raw(
        app,
        Method::POST,
        "/otp",
        Some(format!("Bearer {INTERNAL}")),
        &body.to_string(),
    )
    .await
}

async fn raw(
    app: &Router,
    method: Method,
    uri: &str,
    authorization: Option<String>,
    body: &str,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(value) = authorization {
        builder = builder.header(header::AUTHORIZATION, value);
    }
    let request = builder
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, headers, json)
}

fn email_code(to: &str, code: &str) -> Value {
    json!({ "channel": "email", "to": to, "code": code, "purpose": "sign-in" })
}

fn sms_code(to: &str, code: &str) -> Value {
    json!({ "channel": "sms", "to": to, "code": code, "purpose": "sign-in" })
}

fn number(prefix: &str, i: u32) -> String {
    format!("{prefix}{i:08}")
}

async fn skipped_with(pool: &PgPool, org: Uuid, reason: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_log
          WHERE org_id = $1 AND status = 'skipped' AND error = $2",
    )
    .bind(org)
    .bind(reason)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn utc_minute(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT to_char(now() AT TIME ZONE 'UTC', 'YYYYMMDDHH24MI')")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn section_42_key(
    pool: &PgPool,
    to: &str,
    template: &str,
    reference: &str,
    minute: &str,
) -> String {
    sqlx::query_scalar("SELECT md5($1 || ':' || $2 || ':' || $3 || ':' || $4)")
        .bind(to)
        .bind(template)
        .bind(reference)
        .bind(minute)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn stored_errors(pool: &PgPool, org: Uuid) -> Vec<String> {
    let mut texts: Vec<String> = sqlx::query_scalar(
        "SELECT error FROM app.notification_attempts WHERE org_id = $1 AND error IS NOT NULL",
    )
    .bind(org)
    .fetch_all(pool)
    .await
    .unwrap();
    let logged: Vec<String> = sqlx::query_scalar(
        "SELECT error FROM app.notification_log WHERE org_id = $1 AND error IS NOT NULL",
    )
    .bind(org)
    .fetch_all(pool)
    .await
    .unwrap();
    texts.extend(logged);
    texts
}

fn has_digit_run(text: &str, length: usize) -> bool {
    let mut run = 0_usize;
    for ch in text.chars() {
        run = if ch.is_ascii_digit() { run + 1 } else { 0 };
        if run >= length {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------
// Negative first: an ambiguous answer is never retried through another provider.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_500_from_plunk_is_one_failed_attempt_and_onesignal_is_never_asked(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(500, r#"{"error":"down"}"#),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    // Codes by email go through OneSignal only when the owner switches them there; a Plunk refusal of
    // that kind is the case under test.
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (true, false)),
    )
    .await;
    let code = fresh_code();

    let (status, _, body) = otp(&internal, email_code("guest@example.com", &code)).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(providers.plunk.count(), 1);
    assert_eq!(
        providers.onesignal.count(),
        0,
        "an ambiguous 500 must never fall back"
    );
    let attempts = w.attempts().await;
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert_eq!(attempts[0].1, "plunk");
    assert_eq!(attempts[0].2, "failed");
    assert_eq!(attempts[0].3.as_deref(), Some("plunk.ambiguous"));
    assert!(!logs().contains(&code));
}

#[sqlx::test]
async fn a_connection_reset_from_plunk_is_ambiguous_and_never_falls_back(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Reset,
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (true, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, email_code("reset@example.com", &fresh_code())).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(providers.plunk.count(), 1);
    assert_eq!(providers.onesignal.count(), 0);
    let attempts = w.attempts().await;
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert_eq!(attempts[0].3.as_deref(), Some("plunk.ambiguous"));
}

#[sqlx::test]
async fn an_empty_onesignal_id_is_suppressed_and_never_reaches_appstract(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_EMPTY),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    // Ghana codes through OneSignal, with AppStract as the fallback the rule would allow.
    w.switches(
        &app,
        switch_body("plunk", "onesignal", true, (false, 100), (true, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, sms_code(GHANA, &fresh_code())).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "suppressed" }));
    assert_eq!(providers.onesignal.count(), 1);
    assert_eq!(
        providers.appstract.count(),
        0,
        "an opt-out must never fall back to AppStract"
    );
    let attempts = w.attempts().await;
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert_eq!(attempts[0].1, "onesignal");
    assert_eq!(attempts[0].2, "suppressed");
    assert_eq!(attempts[0].3.as_deref(), Some("onesignal.not_subscribed"));
}

#[sqlx::test]
async fn a_definite_onesignal_refusal_falls_back_once_to_appstract(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(400, ONESIGNAL_BAD),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "onesignal", true, (false, 100), (true, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, sms_code(GHANA, &fresh_code())).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "queued" }));
    assert_eq!(providers.onesignal.count(), 1);
    assert_eq!(providers.appstract.count(), 1);
    let attempts = w.attempts().await;
    assert_eq!(attempts.len(), 2, "{attempts:?}");
    assert_eq!((attempts[0].0, attempts[0].1.as_str()), (1, "onesignal"));
    assert_eq!(attempts[0].2, "failed");
    assert_eq!(attempts[0].3.as_deref(), Some("onesignal.bad_request"));
    assert_eq!(
        (attempts[1].0, attempts[1].1.as_str()),
        (2, "appstract_sms")
    );
    assert_eq!(attempts[1].2, "queued");
    let log = w.log().await;
    assert_eq!(log[0].3, 2, "the log counts both tries");
}

#[sqlx::test]
async fn two_definite_refusals_stop_after_two_attempts(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(400, APPSTRACT_BAD),
        Reply::Answer(400, ONESIGNAL_BAD),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "onesignal", true, (false, 100), (true, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, sms_code(GHANA, &fresh_code())).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(providers.onesignal.count(), 1);
    assert_eq!(providers.appstract.count(), 1);
    assert_eq!(w.attempts().await.len(), 2);
}

#[sqlx::test]
async fn codes_with_otp_via_onesignal_off_never_reach_onesignal(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    // Both routes point at OneSignal, but codes are switched off from OneSignal.
    w.switches(
        &app,
        switch_body("onesignal", "onesignal", true, (false, 100), (false, false)),
    )
    .await;

    let (status, _, _) = otp(&internal, sms_code(GHANA, &fresh_code())).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = otp(&internal, email_code("codes@example.com", &fresh_code())).await;
    assert_eq!(status, StatusCode::OK);

    assert_eq!(
        providers.onesignal.count(),
        0,
        "codes never reach OneSignal"
    );
    assert_eq!(providers.appstract.count(), 1);
    assert_eq!(providers.plunk.count(), 1);
}

#[sqlx::test]
async fn an_international_code_with_the_switch_off_is_400_and_sends_nothing(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    // International SMS off (the default): the answer is the same for every reason.
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (false, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, sms_code(INTERNATIONAL, &fresh_code())).await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["to"],
        "sms_country_unsupported"
    );
    assert_eq!(providers.onesignal.count(), 0);
    assert_eq!(providers.appstract.count(), 0);
    assert_eq!(providers.plunk.count(), 0);
}

#[sqlx::test]
async fn a_daily_cap_refuses_the_next_international_code_with_429(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (true, 1), (true, true)),
    )
    .await;

    let (first, _, body) = otp(&internal, sms_code(&number("+44", 1), &fresh_code())).await;
    assert_eq!(first, StatusCode::OK, "{body}");
    let (second, _, body) = otp(&internal, sms_code(&number("+33", 2), &fresh_code())).await;

    assert_eq!(second, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    assert_eq!(
        providers.onesignal.count(),
        1,
        "the capped code is never sent"
    );
    assert_eq!(skipped_with(&w.pool, w.org, "sms.daily_cap").await, 1);
}

#[sqlx::test]
async fn the_per_prefix_and_global_international_code_caps_hold(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (true, 100), (true, true)),
    )
    .await;

    // Five codes to one prefix are the per-prefix limit; the sixth is refused.
    for i in 0..5 {
        let (status, _, body) = otp(&internal, sms_code(&number("+44", i), &fresh_code())).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, _, body) = otp(&internal, sms_code(&number("+44", 5), &fresh_code())).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    assert_eq!(
        skipped_with(&w.pool, w.org, "sms.international_prefix_cap").await,
        1
    );

    // Four prefixes of five make twenty codes an hour; the twenty-first code of a fifth prefix is refused.
    for prefix in ["+33", "+34", "+39"] {
        for i in 0..5 {
            let (status, _, body) =
                otp(&internal, sms_code(&number(prefix, i), &fresh_code())).await;
            assert_eq!(status, StatusCode::OK, "{prefix} {body}");
        }
    }
    let (status, _, body) = otp(&internal, sms_code(&number("+41", 0), &fresh_code())).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(providers.onesignal.count(), 20);
    assert_eq!(
        skipped_with(&w.pool, w.org, "sms.international_code_cap").await,
        1
    );
    assert_eq!(
        skipped_with(&w.pool, w.org, "sms.international_prefix_cap").await,
        1
    );
}

#[sqlx::test]
async fn the_routed_send_is_queued_with_the_contract_key_and_a_check_time(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (false, false)),
    )
    .await;
    let code = fresh_code();

    let before = utc_minute(&w.pool).await;
    let (status, _, body) = otp(&internal, sms_code(GHANA, &code)).await;
    let after = utc_minute(&w.pool).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let seen = providers.appstract.seen();
    let key = seen[0].header("idempotency-key").unwrap();
    let sent = seen[0].json();
    let to = sent["to"].as_str().unwrap().to_owned();
    let reference = sent["reference"].as_str().unwrap().to_owned();
    // The key is the §4.2 md5 of the send's inputs, in the minute the send happened (before or after the
    // minute boundary, when one falls inside the call).
    let mut expected = Vec::new();
    for minute in [&before, &after] {
        expected.push(section_42_key(&w.pool, &to, "otp_sms", &reference, minute).await);
    }
    assert!(
        expected.contains(&key),
        "the key is the §4.2 md5 {expected:?}, got {key}"
    );
    let attempt_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM app.notification_attempts WHERE org_id = $1 AND provider = 'appstract_sms'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    // `providers.md` §4.2: an md5 hex digest of recipient, template, reference and minute.
    assert_eq!(key.len(), 32, "{key}");
    assert!(
        key.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
        "{key}"
    );
    let next: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT next_check_at FROM app.notification_attempts WHERE id = $1")
            .bind(attempt_id)
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert!(next.is_some(), "an SMS with a message id is checked later");
    let route: Option<String> = sqlx::query_scalar(
        "SELECT route FROM app.notification_log WHERE org_id = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(route.as_deref(), Some("ghana_sms"));
}

#[sqlx::test]
async fn a_code_by_email_through_onesignal_is_sent_once_with_the_account_rules(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    // Plunk is not configured: the primary is skipped and OneSignal takes the code once.
    w.enable(&app, "onesignal", onesignal_config(), ONESIGNAL_KEY)
        .await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (true, false)),
    )
    .await;

    let (status, _, body) = otp(&internal, email_code("guest@example.com", &fresh_code())).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(providers.onesignal.count(), 1);
    let sent = providers.onesignal.seen()[0].json();
    assert_eq!(
        sent["include_unsubscribed"], true,
        "a code reaches unsubscribed addresses"
    );
    assert_eq!(sent["disable_email_click_tracking"], true);
    let attempts = w.attempts().await;
    assert_eq!(attempts[0].1, "plunk");
    assert_eq!(attempts[0].2, "skipped");
    assert_eq!(attempts[0].3.as_deref(), Some("provider.off"));
    assert_eq!(attempts[1].1, "onesignal");
    assert_eq!(attempts[1].2, "sent");
}

const PLUNK_REFUSAL: &str = r#"{"success":false,"error":{"code":"invalid_recipient","message":"guest.4821@example.com was refused, call +233241234567 or 0241234567","statusCode":400,"requestId":"req_1"}}"#;

fn assert_masked(stored: &[String]) {
    assert!(!stored.is_empty(), "the refusal is stored");
    for text in stored {
        assert!(!text.contains('@'), "{text}");
        assert!(!text.contains("guest"), "{text}");
        assert!(!text.contains("example"), "{text}");
        assert!(!text.contains("+233"), "{text}");
        assert!(!text.contains("0241234567"), "{text}");
        assert!(!has_digit_run(text, 7), "{text}");
        assert!(text.contains("[redacted]"), "{text}");
    }
}

#[sqlx::test]
async fn a_plunk_400_that_repeats_the_address_stores_neither_the_address_nor_a_number(
    pool: PgPool,
) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(400, PLUNK_REFUSAL),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (false, false)),
    )
    .await;

    let (status, _, body) = otp(
        &internal,
        email_code("guest.4821@example.com", &fresh_code()),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_masked(&stored_errors(&w.pool, w.org).await);
    let attempts = w.attempts().await;
    assert_eq!(attempts[0].3.as_deref(), Some("plunk.rejected"));
}

#[sqlx::test]
async fn a_plunk_500_that_repeats_the_address_stores_neither_the_address_nor_a_number(
    pool: PgPool,
) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(500, PLUNK_REFUSAL),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(200, ONESIGNAL_OK),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "appstract_sms", true, (false, 100), (false, false)),
    )
    .await;

    let (status, _, body) = otp(
        &internal,
        email_code("guest.4821@example.com", &fresh_code()),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_masked(&stored_errors(&w.pool, w.org).await);
    let attempts = w.attempts().await;
    assert_eq!(attempts[0].3.as_deref(), Some("plunk.ambiguous"));
}

#[sqlx::test]
async fn no_full_number_or_code_is_in_an_attempt_row_or_a_log_line(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let providers = Providers::answering(
        Reply::Answer(200, PLUNK_OK),
        Reply::Answer(202, APPSTRACT_OK),
        Reply::Answer(400, ONESIGNAL_BAD),
    )
    .await;
    let (app, internal) = w.apps(providers.endpoints());
    enable_all(&w, &app).await;
    w.switches(
        &app,
        switch_body("plunk", "onesignal", true, (false, 100), (true, false)),
    )
    .await;
    let number = GHANA;
    let code = fresh_code();

    let _ = otp(&internal, sms_code(number, &code)).await;

    let lines: Vec<String> = sqlx::query_scalar(
        "SELECT concat_ws(' ', provider, status::text, provider_message_id, error_code, error)
           FROM app.notification_attempts WHERE org_id = $1",
    )
    .bind(w.org)
    .fetch_all(&w.pool)
    .await
    .unwrap();
    let rows = lines.join(" | ");
    assert!(!rows.contains(number), "{rows}");
    assert!(!rows.contains(&code), "{rows}");
    // Name the log lines that match, so a failure shows which target wrote them.
    let leaked = log_lines_with(number);
    assert!(
        leaked.is_empty(),
        "a log line carries the number: {leaked:?}"
    );
    let leaked = log_lines_with(&code);
    assert!(leaked.is_empty(), "a log line carries the code: {leaked:?}");
}

#[test]
fn the_send_paths_live_only_in_dispatch_and_the_test_route() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/features/notifications");
    for file in ["service.rs", "otp.rs", "routes.rs"] {
        let source = std::fs::read_to_string(format!("{dir}/{file}")).unwrap();
        assert!(
            !source.contains(".send("),
            "{file} calls a sender directly; send through dispatch"
        );
        assert!(
            !source.contains("transport_for("),
            "{file} builds a transport; only dispatch chooses a provider"
        );
    }
}
