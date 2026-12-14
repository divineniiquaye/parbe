// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io;
use std::sync::{Arc, Mutex, OnceLock};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use common::{
    TestKeys, add_member, insert_org, insert_other_org, insert_user, send, state_with_db, token_for,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use superhost::state::AppState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tower::ServiceExt;
use uuid::Uuid;

const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";
fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

// ---------------------------------------------------------------------------------------------
// Tracing capture: one global subscriber per test binary, every line kept.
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
            // Another test in this binary may have installed it first; either way lines are kept.
            let _ = tracing::subscriber::set_global_default(subscriber);
            buffer
        })
        .clone()
}

fn logs() -> String {
    String::from_utf8_lossy(&captured().lock().unwrap()).into_owned()
}

fn leaks(text: &str, code: &str) -> bool {
    text.match_indices(code).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + code.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

fn fresh_code() -> String {
    format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000)
}

// ---------------------------------------------------------------------------------------------
// Stand-in provider server.
// ---------------------------------------------------------------------------------------------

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

struct StandIn {
    base_url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: JoinHandle<()>,
}

impl StandIn {
    async fn serve(status: u16, body: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                if let Some(request) = read_request(&mut stream).await {
                    log.lock().unwrap().push(request);
                }
                let response = format!(
                    "HTTP/1.1 {status} Stand-in\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            seen,
            task,
        }
    }

    fn endpoints(&self) -> ProviderEndpoints {
        ProviderEndpoints {
            plunk: self.base_url.clone(),
            appstract_sms: self.base_url.clone(),
            onesignal: self.base_url.clone(),
            paystack: self.base_url.clone(),
        }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for StandIn {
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
    let seen_head = Seen {
        head: head.clone(),
        body: String::new(),
    };
    let length = seen_head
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

fn unreachable_endpoints() -> ProviderEndpoints {
    ProviderEndpoints {
        plunk: "http://127.0.0.1:9".to_owned(),
        appstract_sms: "http://127.0.0.1:9".to_owned(),
        onesignal: "http://127.0.0.1:9".to_owned(),
        paystack: "http://127.0.0.1:9".to_owned(),
    }
}

// ---------------------------------------------------------------------------------------------
// World: a storefront org with an owner, a manager and a cleaner.
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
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
    let cleaner = insert_user(&pool, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        manager: token_for(&keys, "sub-manager", "manager@ebaarhomes.test", "Mina"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        keys,
        pool,
        org,
    }
}

impl World {
    fn state(
        &self,
        env: &str,
        key: Option<EncryptionKey>,
        endpoints: ProviderEndpoints,
    ) -> AppState {
        state_with_db(self.pool.clone(), &self.keys)
            .with_app_env(env)
            .with_internal_token(Some(INTERNAL))
            .with_admin_url(Some("https://app.example.test"))
            .with_encryption_key(key)
            .with_provider_endpoints(endpoints)
    }

    fn apps(
        &self,
        env: &str,
        key: Option<EncryptionKey>,
        endpoints: ProviderEndpoints,
    ) -> (Router, Router) {
        let state = self.state(env, key, endpoints);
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

    async fn rows(&self) -> Vec<LogRow> {
        log_rows(&self.pool, self.org).await
    }
}

type LogRow = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    bool,
);

async fn log_rows(pool: &PgPool, org: Uuid) -> Vec<LogRow> {
    sqlx::query_as(
        "SELECT provider, status::text, template, recipient_masked, recipient_hash,
                provider_message_id, error, test
           FROM app.notification_log
          WHERE org_id = $1
          ORDER BY created_at, id",
    )
    .bind(org)
    .fetch_all(pool)
    .await
    .unwrap()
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

fn email_body(to: &str, code: &str) -> Value {
    json!({ "channel": "email", "to": to, "code": code, "purpose": "sign-in" })
}

fn sms_body(to: &str, code: &str) -> Value {
    json!({ "channel": "sms", "to": to, "code": code, "purpose": "sign-in" })
}

// ---------------------------------------------------------------------------------------------
// The internal gate.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_missing_wrong_or_staff_token_is_401_and_the_body_is_never_read(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());
    let code = fresh_code();

    let (status, _, body) = raw(&internal, Method::POST, "/otp", None, "not json at all").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");

    let wrong = format!("Bearer {}", "z".repeat(INTERNAL.len()));
    let (status, _, _) = raw(&internal, Method::POST, "/otp", Some(wrong), "{}").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A staff or guest JWT is not an internal credential.
    let (status, _, _) = raw(
        &internal,
        Method::POST,
        "/otp",
        Some(format!("Bearer {}", w.owner)),
        &email_body("guest@example.com", &code).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A well-formed body without the token is 401, not 400: the token is checked first.
    let (status, _, body) = raw(
        &internal,
        Method::POST,
        "/otp",
        None,
        &email_body("bad", "1").to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");

    assert!(w.rows().await.is_empty(), "a refused call writes nothing");
}

#[sqlx::test]
async fn an_unset_or_too_short_internal_token_refuses_every_call(pool: PgPool) {
    let keys = TestKeys::new();
    let unset = superhost::internal::router()
        .with_state(state_with_db(pool.clone(), &keys).with_app_env("development"));
    let (status, _, _) = raw(
        &unset,
        Method::POST,
        "/otp",
        Some(format!("Bearer {INTERNAL}")),
        &email_body("guest@example.com", "1234").to_string(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "an unset token refuses everything"
    );

    let short = "y".repeat(31);
    let too_short = superhost::internal::router().with_state(
        state_with_db(pool, &keys)
            .with_app_env("development")
            .with_internal_token(Some(&short)),
    );
    let (status, _, _) = raw(
        &too_short,
        Method::POST,
        "/otp",
        Some(format!("Bearer {short}")),
        &email_body("guest@example.com", "1234").to_string(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "a 31-character token is never accepted"
    );
}

#[sqlx::test]
async fn without_a_storefront_nothing_is_sent_or_logged(pool: PgPool) {
    let w = world(pool).await;
    sqlx::query("UPDATE app.organizations SET is_storefront = false WHERE id = $1")
        .bind(w.org)
        .execute(&w.pool)
        .await
        .unwrap();
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    let (status, _, body) = otp(&internal, email_body("guest@example.com", &fresh_code())).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "PROVIDER_NOT_CONFIGURED");
    assert_eq!(body["error"]["details"]["channel"], "email");
    assert!(w.rows().await.is_empty());
}

// ---------------------------------------------------------------------------------------------
// Validation (`api.md` §19.1).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn bad_codes_channels_and_purposes_are_400_by_field(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    for code in ["123", "123456789", "12a4", ""] {
        let (status, _, body) = otp(
            &internal,
            json!({ "channel": "email", "to": "guest@example.com", "code": code, "purpose": "sign-in" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "code {code:?}");
        assert_eq!(
            body["error"]["details"]["fields"]["code"],
            "must be 4 to 8 digits"
        );
    }

    let (status, _, body) = otp(
        &internal,
        json!({ "channel": "pigeon", "to": "guest@example.com", "code": "1234", "purpose": "login" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["details"]["fields"]["channel"],
        "must be email or sms"
    );
    assert_eq!(
        body["error"]["details"]["fields"]["purpose"],
        "unknown purpose"
    );
    assert!(w.rows().await.is_empty(), "a refused body writes no row");
}

#[sqlx::test]
async fn a_foreign_sms_number_and_a_placeholder_email_are_refused_by_name(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    let (status, _, body) = otp(&internal, sms_body("+14155550123", "1234")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["details"]["fields"]["to"],
        "sms_country_unsupported"
    );

    let (status, _, body) = otp(&internal, sms_body("0241234567", "1234")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "local format is not E.164");
    assert_eq!(
        body["error"]["details"]["fields"]["to"],
        "must be an E.164 number"
    );

    let (status, _, body) = otp(
        &internal,
        email_body("phone-3f2a9c@phone.ebaar.invalid", "1234"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["details"]["fields"]["to"],
        "placeholder_address"
    );
}

#[sqlx::test]
async fn an_unknown_field_is_refused_and_its_value_is_never_echoed(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    let (status, _, body) = raw(
        &internal,
        Method::POST,
        "/otp",
        Some(format!("Bearer {INTERNAL}")),
        r#"{"channel":"email","to":"guest@example.com","code":"1234","purpose":"sign-in","extra":"S3CRET-VALUE"}"#,
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body.to_string().contains("S3CRET-VALUE"), "{body}");
}

// ---------------------------------------------------------------------------------------------
// The log sender per APP_ENV (`providers.md` §3) and the code never in a log or response.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn development_logs_the_code_once_returns_logged_and_stores_a_masked_row(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());
    let code = fresh_code();

    let (status, _, body) = otp(&internal, email_body("guest@example.com", &code)).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "logged" }));
    assert!(
        !leaks(&body.to_string(), &code),
        "the code is never in a response"
    );
    let expected_line =
        format!("[development only] otp_email for g***@example.com: one-time code {code}");
    assert!(
        logs().contains(&expected_line),
        "the development line prints the code"
    );

    let rows = w.rows().await;
    assert_eq!(rows.len(), 1);
    let (provider, status, template, masked, hash, message_id, error, test) = &rows[0];
    assert_eq!(provider, "log");
    assert_eq!(status, "logged");
    assert_eq!(template, "otp_email");
    assert_eq!(masked, "g***@example.com");
    assert_eq!(hash.len(), 32, "recipient_hash is an md5 hex");
    assert!(!hash.contains("guest"), "the hash never shows the address");
    assert!(message_id.is_none() && error.is_none() && !test);
}

#[sqlx::test]
async fn production_refuses_codes_with_503_skipped_rows_and_never_logs_the_code(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let (_, internal) = w.apps("production", None, unreachable_endpoints());
    let email_code = fresh_code();
    let sms_code = fresh_code();

    let (status, _, body) = otp(&internal, email_body("guest@example.com", &email_code)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "PROVIDER_NOT_CONFIGURED");
    assert_eq!(body["error"]["details"]["channel"], "email");

    let (status, _, body) = otp(&internal, sms_body("+233241234567", &sms_code)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["details"]["channel"], "sms");

    let rows = w.rows().await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.1 == "skipped" && row.0 == "log"));
    let everything = format!("{rows:?} {}", logs());
    assert!(
        !leaks(&everything, &email_code),
        "no code in the log or the table"
    );
    assert!(
        !leaks(&everything, &sms_code),
        "no code in the log or the table"
    );
}

#[sqlx::test]
async fn an_unset_or_unknown_app_env_fails_closed_and_no_code_reaches_the_logs(pool: PgPool) {
    let _ = captured();
    // The value the process gets when APP_ENV is not set at all.
    let unset = superhost::config::Config::from_lookup(|_| None).app_env;
    assert_eq!(unset, "production", "unset APP_ENV reads as production");
    let w = world(pool).await;
    let environments = [
        unset.as_str(),
        "",
        "Development",
        "dev",
        "staging",
        "preview",
    ];
    let mut codes = Vec::new();
    for (index, env) in environments.into_iter().enumerate() {
        let (_, internal) = w.apps(env, None, unreachable_endpoints());
        let code = fresh_code();
        // A different address per environment, so the per-recipient limit never answers first.
        let to = format!("person{index}@example.com");
        let (status, _, body) = otp(&internal, email_body(&to, &code)).await;
        assert_eq!(
            status,
            StatusCode::SERVICE_UNAVAILABLE,
            "APP_ENV {env:?}: {body}"
        );
        assert!(
            !leaks(&body.to_string(), &code),
            "APP_ENV {env:?}: no code in the response"
        );
        codes.push(code);
    }
    let everything = format!("{:?} {}", w.rows().await, logs());
    for code in &codes {
        assert!(
            !leaks(&everything, code),
            "no code in the logs or the table"
        );
    }
}

#[sqlx::test]
async fn preview_behaves_like_production_and_never_prints_a_code(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let (_, internal) = w.apps("preview", None, unreachable_endpoints());
    let code = fresh_code();

    let (status, _, _) = otp(&internal, email_body("guest@example.com", &code)).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(!leaks(&logs(), &code));
}

#[sqlx::test]
async fn a_live_plunk_send_is_200_sent_with_the_provider_id_and_no_code_in_any_log(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let stand = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"cnt_1","event":"evt_1"}}"#,
    )
    .await;
    let (app, internal) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0001",
    )
    .await;
    let code = fresh_code();

    let (status, _, body) = otp(&internal, email_body("guest@example.com", &code)).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "sent" }));
    let seen = stand.seen();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].head.starts_with("POST /v1/send"));
    assert_eq!(seen[0].json()["to"], "guest@example.com");
    assert_eq!(seen[0].json()["subject"], "Your Ebaar Homes code");
    assert!(
        seen[0].json()["body"].as_str().unwrap().contains(&code),
        "the provider receives the code"
    );
    let rows = w.rows().await;
    assert_eq!(rows[0].0, "plunk");
    assert_eq!(rows[0].1, "sent");
    assert_eq!(rows[0].5.as_deref(), Some("evt_1"));
    assert_eq!(rows[0].3, "g***@example.com");
    let everything = format!("{rows:?} {}", logs());
    assert!(
        !leaks(&everything, &code),
        "the code is never logged or stored"
    );
}

#[sqlx::test]
async fn a_live_appstract_send_is_queued_with_an_idempotency_key_and_a_masked_number(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let stand = StandIn::serve(
        202,
        r#"{"id":"msg_1","to":"+233241234567","status":"queued","test":false}"#,
    )
    .await;
    let (app, internal) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "appstract_sms",
        json!({ "senderId": "EbaarHomes" }),
        "appstract_key_example_1234",
    )
    .await;
    let code = fresh_code();

    let (status, _, body) = otp(&internal, sms_body("+233241234567", &code)).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "queued" }));
    let seen = stand.seen();
    assert!(seen[0].head.starts_with("POST /v1/messages"));
    assert!(
        seen[0]
            .header("idempotency-key")
            .is_some_and(|key| key.len() == 32)
    );
    assert_eq!(seen[0].json()["from"], "EbaarHomes");
    assert_eq!(seen[0].json()["to"], "+233241234567");
    assert!(seen[0].json()["text"].as_str().unwrap().contains(&code));
    let rows = w.rows().await;
    assert_eq!(rows[0].0, "appstract_sms");
    assert_eq!(rows[0].1, "queued");
    assert_eq!(rows[0].3, "+23324*****67");
    assert_eq!(rows[0].5.as_deref(), Some("msg_1"));
    assert!(!leaks(&format!("{rows:?} {}", logs()), &code));
}

#[sqlx::test]
async fn a_provider_refusal_is_502_and_the_row_fails_without_the_code(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let stand = StandIn::serve(
        422,
        r#"{"success":false,"error":{"code":"BAD","message":"sender not verified"}}"#,
    )
    .await;
    let (app, internal) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0002",
    )
    .await;
    let code = fresh_code();

    let (status, _, body) = otp(&internal, email_body("guest@example.com", &code)).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body["error"]["code"], "UPSTREAM_ERROR");
    assert!(!leaks(&body.to_string(), &code));
    let rows = w.rows().await;
    assert_eq!(rows[0].1, "failed");
    assert!(
        rows[0]
            .6
            .as_deref()
            .is_some_and(|text| text.contains("sender not verified"))
    );
    assert!(!leaks(&format!("{rows:?} {}", logs()), &code));
}

// ---------------------------------------------------------------------------------------------
// Limits (`api.md` §19.1).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_second_code_to_the_same_address_within_30_seconds_is_429_with_retry_after(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    let (first, _, _) = otp(&internal, email_body("guest@example.com", &fresh_code())).await;
    assert_eq!(first, StatusCode::OK);
    let (status, headers, body) =
        otp(&internal, email_body("Guest@Example.com", &fresh_code())).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    let retry: i64 = headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=30).contains(&retry), "retry {retry}");
    assert_eq!(body["error"]["details"]["retryAfterSeconds"], retry);
    assert_eq!(w.rows().await.len(), 1, "a refused send writes no row");
}

#[sqlx::test]
async fn a_different_address_is_not_limited_by_another_addresss_burst(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());

    let (first, _, _) = otp(&internal, email_body("one@example.com", &fresh_code())).await;
    let (second, _, _) = otp(&internal, email_body("two@example.com", &fresh_code())).await;

    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::OK);
}

#[sqlx::test]
async fn five_codes_in_the_hour_block_the_sixth_until_the_fifth_leaves(pool: PgPool) {
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());
    let hash: String = sqlx::query_scalar("SELECT md5($1 || ':' || lower($2))")
        .bind(INTERNAL)
        .bind("busy@example.com")
        .fetch_one(&w.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO app.notification_log
             (org_id, channel, provider, template, recipient_masked, recipient_hash, status, created_at)
         SELECT $1, 'email', 'log', 'otp_email', 'b***@example.com', $2, 'logged', now() - interval '10 minutes'
           FROM generate_series(1, 5)",
    )
    .bind(w.org)
    .bind(&hash)
    .execute(&w.pool)
    .await
    .unwrap();

    let (status, headers, body) =
        otp(&internal, email_body("busy@example.com", &fresh_code())).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    let retry: i64 = headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    // The fifth send was ten minutes ago, so it leaves the hour in about fifty minutes.
    assert!((2990..=3000).contains(&retry), "retry {retry}");
}

#[sqlx::test]
async fn the_sms_cap_refuses_sms_with_an_error_log_and_email_is_unaffected(pool: PgPool) {
    let _ = captured();
    let w = world(pool).await;
    let (_, internal) = w.apps("development", None, unreachable_endpoints());
    sqlx::query(
        "INSERT INTO app.notification_log
             (org_id, channel, provider, template, recipient_masked, recipient_hash, status, created_at)
         SELECT $1, 'sms', 'log', 'otp_sms', '+23324*****67', 'h' || g, 'logged', now() - interval '5 minutes'
           FROM generate_series(1, 300) AS g",
    )
    .bind(w.org)
    .execute(&w.pool)
    .await
    .unwrap();

    let (status, headers, body) = otp(&internal, sms_body("+233241234567", &fresh_code())).await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    let retry: i64 = headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    // The 300th send was five minutes ago, so the cap clears in about fifty-five minutes.
    assert!((3290..=3300).contains(&retry), "retry {retry}");
    assert!(
        logs().contains("SMS one-time code cap reached"),
        "the cap is logged at error level"
    );

    let (email_status, _, _) = otp(&internal, email_body("guest@example.com", &fresh_code())).await;
    assert_eq!(
        email_status,
        StatusCode::OK,
        "email codes have no global cap"
    );
}

// ---------------------------------------------------------------------------------------------
// The notification log (`api.md` §18).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_log_is_for_owners_and_managers_paged_masked_and_org_scoped(pool: PgPool) {
    let w = world(pool).await;
    let (app, internal) = w.apps("development", None, unreachable_endpoints());
    otp(&internal, email_body("alpha@example.com", &fresh_code())).await;
    otp(&internal, sms_body("+233241234567", &fresh_code())).await;
    otp(&internal, email_body("beta@example.com", &fresh_code())).await;
    let other_owner = insert_user(&w.pool, "sub-other", "other@elsewhere.test", "Other").await;
    let other_org = insert_other_org(&w.pool, other_owner, "Elsewhere").await;
    sqlx::query(
        "INSERT INTO app.notification_log (org_id, channel, provider, template, recipient_masked, recipient_hash, status)
         VALUES ($1, 'email', 'log', 'otp_email', 'z***@elsewhere.test', 'zz', 'logged')",
    )
    .bind(other_org)
    .execute(&w.pool)
    .await
    .unwrap();

    let (status, body) = send(
        &app,
        Method::GET,
        "/notifications/log",
        Some(w.cleaner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    let (status, page) = send(
        &app,
        Method::GET,
        "/notifications/log?limit=2",
        Some(w.manager.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["data"].as_array().unwrap().len(), 2);
    let cursor = page["nextCursor"]
        .as_str()
        .expect("a second page exists")
        .to_owned();
    // Newest first: the first page holds the two latest sends.
    let text = page.to_string();
    assert!(
        text.contains("b***@example.com") && !text.contains("beta@example.com"),
        "{text}"
    );
    assert!(
        !text.contains("z***@elsewhere.test"),
        "another org's rows are invisible"
    );

    let (_, next) = send(
        &app,
        Method::GET,
        &format!("/notifications/log?limit=2&cursor={cursor}"),
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(next["data"].as_array().unwrap().len(), 1);
    assert!(next["nextCursor"].is_null());
    assert_eq!(
        next["data"][0]["recipient"], "a***@example.com",
        "the oldest send is on page two"
    );

    let (_, sms_only) = send(
        &app,
        Method::GET,
        "/notifications/log?channel=sms",
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    let rows = sms_only["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["recipient"], "+23324*****67");
    assert_eq!(rows[0]["channel"], "sms");
}

#[sqlx::test]
async fn a_provider_test_send_writes_one_test_row_with_no_code_or_body(pool: PgPool) {
    let w = world(pool).await;
    let stand = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"cnt_9","event":"evt_9"}}"#,
    )
    .await;
    let (app, _) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0003",
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(w.owner.as_str()),
        Some(w.org),
        Some(json!({ "to": "owner@example.com" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["ok"], true);
    let rows: Vec<LogRow> = w.rows().await;
    let tests: Vec<&LogRow> = rows.iter().filter(|row| row.7).collect();
    assert_eq!(tests.len(), 1, "exactly one test row");
    assert_eq!(tests[0].0, "plunk");
    assert_eq!(tests[0].1, "sent");
    assert_eq!(tests[0].2, "integration_test");
    assert_eq!(tests[0].3, "o***@example.com");
    assert_eq!(tests[0].5.as_deref(), Some("evt_9"));
    assert!(tests[0].6.is_none());
    let sent = stand.seen();
    assert_eq!(sent.len(), 1, "the test sent exactly one message");
}

// ---------------------------------------------------------------------------------------------
// Staff invitations (`api.md` §3, `providers.md` §2.3).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_live_invitation_email_is_sent_with_the_sign_up_link_and_logged(pool: PgPool) {
    let w = world(pool).await;
    let stand = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"cnt_2","event":"evt_2"}}"#,
    )
    .await;
    let (app, _) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0004",
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/org/invitations",
        Some(w.owner.as_str()),
        Some(w.org),
        Some(json!({ "email": "new.person@ebaar.example", "role": "cleaner" })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "invited");
    assert_eq!(body["emailStatus"], "sent");
    let seen = stand.seen();
    assert_eq!(seen.len(), 1);
    let sent = seen[0].json();
    assert_eq!(sent["to"], "new.person@ebaar.example");
    assert_eq!(sent["subject"], "You are invited to join Ebaar Homes");
    assert!(
        sent["body"]
            .as_str()
            .unwrap()
            .contains("https://app.example.test/sign-up?email=new.person%40ebaar.example"),
        "the sign-up link carries the encoded address"
    );
    let rows = w.rows().await;
    assert_eq!(rows[0].2, "staff_invitation");
    assert_eq!(rows[0].3, "n***@ebaar.example");
    assert_eq!(rows[0].1, "sent");
}

#[sqlx::test]
async fn a_placeholder_address_is_never_mailed_and_its_row_is_skipped(pool: PgPool) {
    let w = world(pool).await;
    let stand = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"c","event":"e"}}"#,
    )
    .await;
    let (app, _) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0006",
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/org/invitations",
        Some(w.owner.as_str()),
        Some(w.org),
        Some(json!({ "email": "phone-3f2a9c@phone.ebaar.invalid", "role": "cleaner" })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["emailStatus"], "skipped");
    assert!(
        stand.seen().is_empty(),
        "no provider call for a placeholder"
    );
    let rows = w.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, "skipped");
}

#[sqlx::test]
async fn an_invitation_with_no_email_provider_is_skipped_and_still_succeeds(pool: PgPool) {
    let w = world(pool).await;
    let (app, _) = w.apps("production", None, unreachable_endpoints());

    let (status, body) = send(
        &app,
        Method::POST,
        "/org/invitations",
        Some(w.owner.as_str()),
        Some(w.org),
        Some(json!({ "email": "later@ebaar.example", "role": "manager" })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["emailStatus"], "skipped");
    let (pending,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM app.invitations WHERE org_id = $1 AND email = 'later@ebaar.example'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        pending, 1,
        "the invitation committed despite the skipped email"
    );
}

// ---------------------------------------------------------------------------------------------
// Public capabilities (`api.md` §15.5).
// ---------------------------------------------------------------------------------------------

async fn capabilities(app: &Router) -> (StatusCode, HeaderMap, Value) {
    raw(app, Method::GET, "/public/capabilities", None, "").await
}

#[sqlx::test]
async fn capabilities_have_the_flags_with_a_cache_header_and_no_org_header(pool: PgPool) {
    let w = world(pool).await;
    let (app, _) = w.apps("production", Some(master_key()), unreachable_endpoints());

    let (status, headers, body) = capabilities(&app).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=30");
    // api.md §32.10: the two SMS and push keys were added by NT-04; defaults answer as before.
    assert_eq!(
        body,
        json!({
            "emailCodes": false,
            "smsCodes": false,
            "smsCodeCountries": [],
            "bookings": false,
            "push": null
        })
    );
}

#[sqlx::test]
async fn capabilities_follow_the_live_providers_and_published_homes(pool: PgPool) {
    let w = world(pool).await;
    let stand = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"c","event":"e"}}"#,
    )
    .await;
    let (app, _) = w.apps("production", Some(master_key()), stand.endpoints());
    w.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null }),
        "plunk_key_example_0005",
    )
    .await;

    let (_, _, body) = capabilities(&app).await;
    assert_eq!(body["emailCodes"], true, "an active Plunk row is live");
    assert_eq!(body["smsCodes"], false, "no AppStract row");
    assert_eq!(body["bookings"], false, "no published home yet");

    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at)
         VALUES ($1, 'Osu Garden Flat', 'osu-garden-flat', now()) RETURNING id",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency, status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu Garden Flat', 95000, 'GHS', 'active', $3)",
    )
    .bind(w.org)
    .bind(property)
    .bind(Uuid::new_v4().simple().to_string() + &Uuid::new_v4().simple().to_string())
    .execute(&w.pool)
    .await
    .unwrap();

    let (_, _, body) = capabilities(&app).await;
    assert_eq!(
        body["bookings"], true,
        "a published home with one active direct listing"
    );
}

#[sqlx::test]
async fn development_offers_both_code_channels_even_with_no_provider(pool: PgPool) {
    let w = world(pool).await;
    let (app, _) = w.apps("development", None, unreachable_endpoints());

    let (_, _, body) = capabilities(&app).await;

    assert_eq!(
        body,
        json!({ "emailCodes": true, "smsCodes": true, "smsCodeCountries": ["+233"], "bookings": false, "push": null })
    );
}
