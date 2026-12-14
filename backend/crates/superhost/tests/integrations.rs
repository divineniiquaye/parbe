// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{
    TestKeys, add_member, app, insert_org, insert_other_org, insert_user, json_body, send,
    state_with_db, token_for,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::{Aad, EncryptionKey, SecretMap};
use superhost::enums::Provider;
use superhost::features::integrations::{ProviderEndpoints, Resolved};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tower::ServiceExt;
use uuid::Uuid;

const PLUNK_KEY: &str = "re_live_example_KEYVALUE_7890";
const APPSTRACT_KEY: &str = "appstract_example_KEYVALUE_1234";
const OTHER_ORG_KEY: &str = "re_other_org_secret_ABCD_5555";
const PAYSTACK_TEST_KEY: &str = "sk_test_paystack_TEST_1234";
const PAYSTACK_LIVE_KEY: &str = "sk_live_paystack_LIVE_5678";

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x3c; 32])
}

// ---------------------------------------------------------------------------------------------
// Stand-in provider server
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

    async fn serve_numbered(status: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let number = match read_request(&mut stream).await {
                    Some(request) => {
                        let mut seen = log.lock().unwrap();
                        seen.push(request);
                        seen.len()
                    }
                    None => 0,
                };
                let body = format!(r#"{{"id":"notif-{number}"}}"#);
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
    let length = Seen {
        head: head.clone(),
        body: String::new(),
    }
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
    let body = String::from_utf8_lossy(&buffer[header_end..end]).into_owned();
    Some(Seen { head, body })
}

// ---------------------------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    maintenance: String,
    outsider: String,
    support: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes Limited").await;
    let manager = insert_user(&pool, "sub-manager", "manager@ebaarhomes.test", "Mina").await;
    add_member(&pool, org, manager, "manager").await;
    let cleaner = insert_user(&pool, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let maintenance = insert_user(&pool, "sub-maint", "maint@ebaarhomes.test", "Ama").await;
    add_member(&pool, org, maintenance, "maintenance").await;
    let support = insert_user(&pool, "sub-support", "support@ebaarhomes.test", "Sena").await;
    add_member(&pool, org, support, "support").await;
    insert_user(&pool, "sub-outsider", "outsider@elsewhere.test", "Nii").await;
    World {
        support: token_for(&keys, "sub-support", "support@ebaarhomes.test", "Sena"),
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        manager: token_for(&keys, "sub-manager", "manager@ebaarhomes.test", "Mina"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        maintenance: token_for(&keys, "sub-maint", "maint@ebaarhomes.test", "Ama"),
        outsider: token_for(&keys, "sub-outsider", "outsider@elsewhere.test", "Nii"),
        keys,
        pool,
        org,
    }
}

impl World {
    fn app(&self, key: Option<EncryptionKey>, endpoints: ProviderEndpoints) -> Router {
        app(state_with_db(self.pool.clone(), &self.keys)
            .with_encryption_key(key)
            .with_provider_endpoints(endpoints))
    }

    fn app_no_send(&self) -> Router {
        self.app(
            Some(master_key()),
            ProviderEndpoints {
                plunk: "http://127.0.0.1:9".to_owned(),
                appstract_sms: "http://127.0.0.1:9".to_owned(),
                onesignal: "http://127.0.0.1:9".to_owned(),
                paystack: "http://127.0.0.1:9".to_owned(),
            },
        )
    }

    async fn settings_row(&self, provider: &str) -> Option<(String, Option<Vec<u8>>, Value)> {
        sqlx::query_as(
            "SELECT status::text, secret_ciphertext, secret_last4
               FROM app.provider_settings
              WHERE org_id = $1 AND provider = $2::app.provider",
        )
        .bind(self.org)
        .bind(provider)
        .fetch_optional(&self.pool)
        .await
        .unwrap()
    }

    async fn audit_changes(&self) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, changes::text FROM app.audit_log
              WHERE org_id = $1 AND action LIKE 'integration.%' ORDER BY id",
        )
        .bind(self.org)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

fn plunk_body(api_key: Option<&str>, enabled: bool) -> Value {
    let mut body = json!({
        "config": { "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null },
        "enabled": enabled,
    });
    if let Some(key) = api_key {
        body["secrets"] = json!({ "apiKey": key });
    }
    body
}

fn sms_body(api_key: Option<&str>, enabled: bool) -> Value {
    let mut body = json!({ "config": { "senderId": "EbaarHomes" }, "enabled": enabled });
    if let Some(key) = api_key {
        body["secrets"] = json!({ "apiKey": key });
    }
    body
}

fn provider_by_label(view: &Value, label: &str) -> Value {
    view["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["provider"] == label)
        .cloned()
        .unwrap()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn cleaners_maintenance_and_managers_cannot_write_and_cleaners_cannot_read(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();
    let body = plunk_body(Some(PLUNK_KEY), true);

    let (status, _) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.cleaner),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "cleaner reads");
    let (status, _) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.maintenance),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "maintenance reads");
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.manager),
        Some(world.org),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "manager writes");
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.cleaner),
        Some(world.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "cleaner writes");
    let (status, _) = send(
        &app,
        Method::DELETE,
        "/integrations/plunk",
        Some(&world.manager),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "manager disables");
    let to = json!({ "to": "owner@ebaarhomes.test" });
    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.manager),
        Some(world.org),
        Some(to),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "manager tests");
    assert!(
        world.settings_row("plunk").await.is_none(),
        "no row was written by a refused caller"
    );
}

#[sqlx::test]
async fn a_role_refusal_wins_over_a_bad_body(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();
    let request = Request::builder()
        .method(Method::PUT)
        .uri("/integrations/plunk")
        .header(header::AUTHORIZATION, format!("Bearer {}", world.cleaner))
        .header("x-org-id", world.org.to_string())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("not json at all"))
        .unwrap();

    let response = app.clone().oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn a_non_member_org_header_is_forbidden_and_a_missing_one_is_a_validation_error(
    pool: PgPool,
) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let (status, body) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.outsider),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "FORBIDDEN");
    let (status, body) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
}

#[sqlx::test]
async fn another_orgs_settings_are_never_visible_or_used(pool: PgPool) {
    let world = world(pool.clone()).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());

    // A second org, owned by the outsider, holds its own active Plunk key (written directly: its
    // header resolves for nobody).
    let outsider_id: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE email = 'outsider@elsewhere.test'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let foreign_org = insert_other_org(&pool, outsider_id, "Somebody Else Stays").await;
    let sealed = master_key()
        .seal_secrets(
            &SecretMap::from_pairs([("apiKey", OTHER_ORG_KEY)]),
            &Aad::provider_settings(foreign_org, "plunk"),
        )
        .unwrap();
    sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider, status, config, secret_ciphertext, secret_nonce)
         VALUES ($1, 'plunk', 'active', $2, $3, $4)",
    )
    .bind(foreign_org)
    .bind(json!({ "fromEmail": "bookings@elsewhere.test" }))
    .bind(sealed.ciphertext())
    .bind(sealed.nonce().as_slice())
    .execute(&pool)
    .await
    .unwrap();
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.outsider),
        Some(foreign_org),
        Some(plunk_body(Some(OTHER_ORG_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    // The storefront owner sees nothing of it and cannot send through it.
    let (status, body) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let plunk = provider_by_label(&body, "plunk");
    assert_eq!(plunk["status"], "not_configured");
    assert_eq!(plunk["secretLast4"], json!({}));
    assert!(!body.to_string().contains(OTHER_ORG_KEY));
    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_required");
    assert!(
        stand_in.seen().is_empty(),
        "the foreign key was never sent with"
    );
}

#[sqlx::test]
async fn the_api_key_is_never_returned_logged_or_audited(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let secret = PLUNK_KEY;

    let (status, put) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(secret), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(put["secretLast4"]["apiKey"], "7890");
    assert!(!put.to_string().contains(secret));

    let (_, get) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert!(!get.to_string().contains(secret));

    // Error bodies never echo what the client sent: a wrong-typed secret, a short key, a key in the wrong field.
    for bad in [
        json!({ "config": { "fromEmail": "a@ebaarhomes.test" }, "enabled": false, "secrets": { "apiKey": 12345678901234567890u64 } }),
        json!({ "config": { "fromEmail": "a@ebaarhomes.test" }, "enabled": false, "secrets": { "apiKey": &secret[..5] } }),
        json!({ "config": { "fromEmail": "a@ebaarhomes.test" }, "enabled": false, "secrets": { "webhookSecret": secret } }),
        json!({ "config": { "fromEmail": secret }, "enabled": false }),
        json!({ "config": {}, "enabled": secret }),
        json!({ "config": { secret: "x" }, "enabled": false }),
    ] {
        let (status, body) = send(
            &app,
            Method::PUT,
            "/integrations/plunk",
            Some(&world.owner),
            Some(world.org),
            Some(bad),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            !body.to_string().contains(secret),
            "error body echoed the key: {body}"
        );
    }

    // Stored encrypted: the ciphertext does not contain the key.
    let ciphertext: Vec<u8> =
        sqlx::query_scalar("SELECT secret_ciphertext FROM app.provider_settings WHERE org_id = $1")
            .bind(world.org)
            .fetch_one(&world.pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&ciphertext).contains(secret));

    // Audit rows carry field names only.
    let audit = world.audit_changes().await;
    assert!(!audit.is_empty());
    for (_, changes) in &audit {
        assert!(!changes.contains(secret), "audit echoed the key: {changes}");
    }
    assert!(
        audit
            .iter()
            .any(|(_, changes)| changes.contains("secrets.apiKey"))
    );

    // The request that reached the provider carried it, and only there.
    let (status, test_body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let sent = stand_in.seen();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {secret}"))
    );
    assert!(
        !test_body.to_string().contains(secret),
        "test body echoed the key"
    );

    // Every view read after the test is clean too.
    let (_, after) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert!(!after.to_string().contains(secret));
}

#[sqlx::test]
async fn a_wrong_key_fails_closed_and_nothing_is_sent(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let original = world.app(Some(master_key()), stand_in.endpoints());
    let (status, _) = send(
        &original,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let rotated = world.app(
        Some(EncryptionKey::from_bytes([0x99; 32])),
        stand_in.endpoints(),
    );
    let (_, get) = send(
        &rotated,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    let plunk = provider_by_label(&get, "plunk");
    assert_eq!(plunk["status"], "active");
    assert_eq!(
        plunk["mode"], "log",
        "an unreadable key must not count as live"
    );

    let (status, body) = send(
        &rotated,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_unreadable");
    assert!(stand_in.seen().is_empty());
}

#[sqlx::test]
async fn a_tampered_ciphertext_is_rejected_and_nothing_is_sent(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    sqlx::query(
        "UPDATE app.provider_settings
            SET secret_ciphertext = set_byte(secret_ciphertext, 0, get_byte(secret_ciphertext, 0) # 1)
          WHERE org_id = $1",
    )
    .bind(world.org)
    .execute(&world.pool)
    .await
    .unwrap();

    // The resolution cache may still hold the value decrypted before the tamper (five minutes). A fresh
    // process, as after a restart, reads the row and must refuse it.
    let fresh = world.app(Some(master_key()), stand_in.endpoints());
    let (_, get) = send(
        &fresh,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(provider_by_label(&get, "plunk")["mode"], "log");
    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_unreadable");
    assert!(stand_in.seen().is_empty());
}

#[sqlx::test]
async fn without_a_master_key_writes_and_tests_fail_closed_with_a_generic_500(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app(None, ProviderEndpoints::default());

    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"]["code"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["message"], "Something went wrong.");
    assert!(!body.to_string().contains("APP_ENCRYPTION_KEY"));
    assert!(world.settings_row("plunk").await.is_none());

    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    // Reads still work and show log mode for both providers.
    let (status, get) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(provider_by_label(&get, "plunk")["mode"], "log");
    assert_eq!(provider_by_label(&get, "appstract_sms")["mode"], "log");
}

#[sqlx::test]
async fn enabling_without_a_secret_is_422_and_enabling_without_a_sender_is_400(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(None, true)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "secret_required");

    let no_sender = json!({ "config": { "fromEmail": null }, "enabled": true, "secrets": { "apiKey": PLUNK_KEY } });
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(no_sender),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["config.fromEmail"].is_string());

    let no_sender_id = json!({ "config": { "senderId": null }, "enabled": true, "secrets": { "apiKey": APPSTRACT_KEY } });
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        Some(&world.owner),
        Some(world.org),
        Some(no_sender_id),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["config.senderId"].is_string());
}

#[sqlx::test]
async fn unknown_fields_bad_values_and_unknown_providers_are_refused(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();
    let owner = Some(world.owner.as_str());
    let org = Some(world.org);

    let unknown_top = json!({ "config": {}, "enabled": false, "extra": true });
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        owner,
        org,
        Some(unknown_top),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["body"].is_string());

    let unknown_config = json!({ "config": { "webhook": "x" }, "enabled": false });
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        owner,
        org,
        Some(unknown_config),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let bad_email = json!({ "config": { "fromEmail": "not an address" }, "enabled": false });
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        owner,
        org,
        Some(bad_email),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["config.fromEmail"].is_string());

    let bad_sender = json!({ "config": { "senderId": "Ebaar Homes" }, "enabled": false });
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        owner,
        org,
        Some(bad_sender),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let short_key = json!({ "config": { "senderId": "EbaarHomes" }, "enabled": false, "secrets": { "apiKey": "short" } });
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        owner,
        org,
        Some(short_key),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["secrets.apiKey"].is_string());

    let not_object = json!({ "config": "plunk", "enabled": false });
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        owner,
        org,
        Some(not_object),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/didit",
        owner,
        org,
        Some(sms_body(None, false)),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a provider outside the registry is not a provider"
    );
    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/didit/test",
        owner,
        org,
        Some(json!({ "to": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------------------------
// Behaviour
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn get_always_lists_every_provider_and_reports_not_configured_without_a_row(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let (status, body) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.manager),
        Some(world.org),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let rows = body["data"].as_array().unwrap();
    let labels: Vec<&str> = rows
        .iter()
        .map(|row| row["provider"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["plunk", "appstract_sms", "onesignal", "paystack"]);
    for row in rows {
        assert_eq!(row["status"], "not_configured");
        assert_eq!(row["mode"], "log");
        assert_eq!(row["secretLast4"], json!({}));
    }
    assert_eq!(
        provider_by_label(&body, "plunk")["config"]["fromName"],
        Value::Null
    );
    // Only the two webhook providers carry a webhook block (api.md §32.2).
    assert!(provider_by_label(&body, "plunk").get("webhook").is_none());
    assert!(
        provider_by_label(&body, "paystack")
            .get("webhook")
            .is_none()
    );
    assert_eq!(
        provider_by_label(&body, "onesignal")["webhook"]["url"],
        "https://api.ebaarhomes.com/v1/public/webhooks/onesignal"
    );
    assert_eq!(
        provider_by_label(&body, "appstract_sms")["webhook"]["secretSet"],
        false
    );
}

#[sqlx::test]
async fn a_saved_plunk_setting_round_trips_and_keeps_the_secret_when_omitted(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());

    let (status, put) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(put["status"], "active");
    assert_eq!(put["mode"], "live");
    assert_eq!(put["config"]["fromEmail"], "bookings@ebaarhomes.com");
    assert_eq!(put["updatedBy"]["name"], "Owen");

    // Saving again without a secret keeps the stored one.
    let (status, again) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(None, true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["secretLast4"]["apiKey"], "7890");
    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "the kept key still opens");

    // The default sender name is applied when the owner leaves it blank.
    let blank_name = json!({ "config": { "fromEmail": "bookings@ebaarhomes.com", "fromName": "  " }, "enabled": true });
    let (_, defaulted) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(blank_name),
    )
    .await;
    assert_eq!(defaulted["config"]["fromName"], "Ebaar Homes");

    // The second save changed no secret, so its audit row names none.
    let audit = world.audit_changes().await;
    let updates: Vec<_> = audit
        .iter()
        .filter(|(action, _)| action == "integration.update")
        .collect();
    assert_eq!(updates.len(), 3);
    assert!(updates[0].1.contains("secrets.apiKey"));
    assert!(!updates[1].1.contains("secrets.apiKey"));
}

#[sqlx::test]
async fn a_test_sends_through_the_stored_settings_and_records_the_outcome(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(
        200,
        r#"{"success":true,"data":{"contact":"c","event":"e"}}"#,
    )
    .await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "ok": true, "status": "sent", "error": null }));
    let sent = stand_in.seen();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].head.starts_with("POST /v1/send "));
    let payload: Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(payload["to"], "owner@ebaarhomes.test");
    assert_eq!(payload["from"], "bookings@ebaarhomes.com");
    let (_, get) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert!(provider_by_label(&get, "plunk")["lastTestedAt"].is_string());
    assert!(provider_by_label(&get, "plunk")["lastTestError"].is_null());
    let audit = world.audit_changes().await;
    assert!(
        audit
            .iter()
            .any(|(action, changes)| action == "integration.test"
                && changes.contains("\"ok\": true"))
    );
}

#[sqlx::test]
async fn a_provider_refusal_is_an_outcome_not_an_error(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(
        422,
        r#"{"success":false,"error":{"message":"sender domain is not verified"}}"#,
    )
    .await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], false);
    assert_eq!(body["status"], "failed");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("sender domain is not verified")
    );
    assert!(!body.to_string().contains(PLUNK_KEY));
}

#[sqlx::test]
async fn a_test_runs_while_the_provider_is_disabled(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let (status, put) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), false)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(put["status"], "disabled");
    assert_eq!(put["mode"], "log", "a disabled row never sends for real");

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(stand_in.seen().len(), 1);
}

#[sqlx::test]
async fn a_bad_recipient_is_refused_before_anything_is_sent(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        Some(&world.owner),
        Some(world.org),
        Some(sms_body(Some(APPSTRACT_KEY), true)),
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "no at sign" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["to"].is_string());
    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/appstract_sms/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "+447700900123" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "AppStract covers Ghana only"
    );
    let (status, _) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "a@b.test", "cc": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(stand_in.seen().is_empty());
}

#[sqlx::test]
async fn a_test_without_a_stored_key_is_422_secret_required(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_required");
}

#[sqlx::test]
async fn the_sixth_test_in_an_hour_is_429_with_a_retry_after(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;

    for _ in 0..5 {
        let (status, _) = send(
            &app,
            Method::POST,
            "/integrations/plunk/test",
            Some(&world.owner),
            Some(world.org),
            Some(json!({ "to": "owner@ebaarhomes.test" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let request = Request::builder()
        .method(Method::POST)
        .uri("/integrations/plunk/test")
        .header(header::AUTHORIZATION, format!("Bearer {}", world.owner))
        .header("x-org-id", world.org.to_string())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "to": "owner@ebaarhomes.test" }).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let retry = response.headers()[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!((1..=3600).contains(&retry));
    let body = json_body(response).await;
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    assert_eq!(body["error"]["details"]["retryAfterSeconds"], retry);
    assert_eq!(
        stand_in.seen().len(),
        5,
        "the refused sixth test never reached the provider"
    );
}

#[sqlx::test]
async fn appstract_uses_the_ghana_number_rules_and_the_sender_id(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(202, r#"{"id":"msg_1","status":"queued","test":true}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        Some(&world.owner),
        Some(world.org),
        Some(sms_body(Some(APPSTRACT_KEY), true)),
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/appstract_sms/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "0241234567" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "ok": true, "status": "queued", "error": null })
    );
    let sent = stand_in.seen();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].head.starts_with("POST /v1/messages "));
    assert!(sent[0].header("idempotency-key").is_some());
    let payload: Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(payload["to"], "+233241234567");
    assert_eq!(payload["from"], "EbaarHomes");
}

#[sqlx::test]
async fn delete_disables_wipes_the_secret_and_keeps_the_sender_details(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;

    let request = Request::builder()
        .method(Method::DELETE)
        .uri("/integrations/plunk")
        .header(header::AUTHORIZATION, format!("Bearer {}", world.owner))
        .header("x-org-id", world.org.to_string())
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let (status, get) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let plunk = provider_by_label(&get, "plunk");
    assert_eq!(plunk["status"], "disabled");
    assert_eq!(plunk["secretLast4"], json!({}));
    assert_eq!(plunk["config"]["fromEmail"], "bookings@ebaarhomes.com");
    let (_, ciphertext, _) = world.settings_row("plunk").await.unwrap();
    assert!(ciphertext.is_none(), "the ciphertext is gone");
    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_required");
    let audit = world.audit_changes().await;
    assert!(
        audit
            .iter()
            .any(|(action, _)| action == "integration.disable")
    );
}

#[sqlx::test]
async fn deleting_a_missing_row_is_204_and_writes_nothing(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let request = Request::builder()
        .method(Method::DELETE)
        .uri("/integrations/appstract_sms")
        .header(header::AUTHORIZATION, format!("Bearer {}", world.owner))
        .header("x-org-id", world.org.to_string())
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(world.settings_row("appstract_sms").await.is_none());
    assert!(world.audit_changes().await.is_empty());
}

#[sqlx::test]
async fn a_resolution_is_cached_until_a_write_through_the_api_drops_it(pool: PgPool) {
    let world = world(pool.clone()).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let state = state_with_db(pool.clone(), &world.keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(stand_in.endpoints());
    let app = app(state.clone());
    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    assert!(matches!(
        state
            .providers
            .resolve(&pool, world.org, Provider::Plunk)
            .await
            .unwrap(),
        Resolved::Live(_)
    ));

    // A write that bypasses the API is not seen until the cache expires (five minutes).
    sqlx::query("UPDATE app.provider_settings SET status = 'disabled' WHERE org_id = $1")
        .bind(world.org)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        state
            .providers
            .resolve(&pool, world.org, Provider::Plunk)
            .await
            .unwrap(),
        Resolved::Live(_)
    ));

    // A write through this process drops the entry at once.
    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(None, false)),
    )
    .await;
    assert!(matches!(
        state
            .providers
            .resolve(&pool, world.org, Provider::Plunk)
            .await
            .unwrap(),
        Resolved::Log(_)
    ));
}

#[sqlx::test]
async fn every_write_audits_one_row_with_field_names_only(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());

    send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(plunk_body(Some(PLUNK_KEY), true)),
    )
    .await;
    send(
        &app,
        Method::POST,
        "/integrations/plunk/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "owner@ebaarhomes.test" })),
    )
    .await;
    let request = Request::builder()
        .method(Method::DELETE)
        .uri("/integrations/plunk")
        .header(header::AUTHORIZATION, format!("Bearer {}", world.owner))
        .header("x-org-id", world.org.to_string())
        .body(Body::empty())
        .unwrap();
    app.clone().oneshot(request).await.unwrap();

    let audit = world.audit_changes().await;
    let actions: Vec<&str> = audit.iter().map(|(action, _)| action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "integration.update",
            "integration.test",
            "integration.disable"
        ]
    );
    for (_, changes) in &audit {
        assert!(!changes.contains(PLUNK_KEY), "{changes}");
    }
    let (_, actor): (String, Option<Uuid>) = sqlx::query_as(
        "SELECT action, actor_user_id FROM app.audit_log WHERE org_id = $1 ORDER BY id LIMIT 1",
    )
    .bind(world.org)
    .fetch_one(&world.pool)
    .await
    .unwrap();
    assert!(actor.is_some(), "the audit row names the actor");
}

#[sqlx::test]
async fn paystack_keeps_a_test_and_live_key_and_tests_each_mode(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"status":true,"message":"ok","data":[]}"#).await;
    let app = app(state_with_db(world.pool.clone(), &world.keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(stand_in.endpoints()));

    let (status, saved) = send(
        &app,
        Method::PUT,
        "/integrations/paystack",
        Some(&world.owner),
        Some(world.org),
        Some(json!({
            "config": { "mode": "test" },
            "secrets": { "testApiKey": PAYSTACK_TEST_KEY },
            "enabled": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["provider"], "paystack");
    assert_eq!(saved["status"], "active");
    assert_eq!(saved["mode"], "live");
    assert_eq!(saved["config"], json!({ "mode": "test" }));
    assert_eq!(saved["secretLast4"]["testApiKey"], "1234");

    let (status, tested) = send(
        &app,
        Method::POST,
        "/integrations/paystack/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true);
    let seen = stand_in.seen();
    assert!(
        seen.iter().any(|request| {
            request.head.starts_with("GET /balance ")
                && request.header("authorization") == Some(format!("Bearer {PAYSTACK_TEST_KEY}"))
        }),
        "{seen:?}"
    );

    // A live key can be stored beside the test key. Saving live mode without one is refused.
    let (status, refused) = send(
        &app,
        Method::PUT,
        "/integrations/paystack",
        Some(&world.owner),
        Some(world.org),
        Some(json!({
            "config": { "mode": "live" },
            "enabled": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert_eq!(refused["error"]["details"]["rule"], "secret_required");

    let (status, saved) = send(
        &app,
        Method::PUT,
        "/integrations/paystack",
        Some(&world.owner),
        Some(world.org),
        Some(json!({
            "config": { "mode": "live" },
            "secrets": { "liveApiKey": PAYSTACK_LIVE_KEY },
            "enabled": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["config"], json!({ "mode": "live" }));
    assert_eq!(saved["secretLast4"]["testApiKey"], "1234");
    assert_eq!(saved["secretLast4"]["liveApiKey"], "5678");

    let (status, tested) = send(
        &app,
        Method::POST,
        "/integrations/paystack/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true);
    let seen = stand_in.seen();
    assert!(
        seen.iter().any(|request| {
            request.head.starts_with("GET /balance ")
                && request.header("authorization") == Some(format!("Bearer {PAYSTACK_LIVE_KEY}"))
        }),
        "{seen:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// OneSignal (NT-04, `providers.md` §11.1, `api.md` §32.2). Negative cases come first.
// ---------------------------------------------------------------------------------------------

const ONESIGNAL_KEY: &str = "os_v2_app_example_KEYVALUE_123456789";
const ONESIGNAL_ADMIN_KEY: &str = "os_v2_app_admin_KEYVALUE_987654321";
const EVENT_TOKEN: &str = "evt_token_KEYVALUE_0123456789_abcdefgh";
const APP_ID: &str = "7f1d2c3a-4b5e-4f60-8a71-92b3c4d5e6f7";
const ADMIN_APP_ID: &str = "1a2b3c4d-5e6f-4071-8293-a4b5c6d7e8f9";
const SMS_FROM: &str = "MG0123456789abcdef0123456789abcdef";

fn onesignal_body(enabled: bool) -> Value {
    json!({
        "config": {
            "appId": APP_ID,
            "adminAppId": null,
            "emailFromAddress": "bookings@ebaarhomes.com",
            "emailFromName": "Ebaar Homes",
            "emailReplyTo": null,
            "smsFrom": SMS_FROM,
            "smsFromOtp": null
        },
        "secrets": { "apiKey": ONESIGNAL_KEY },
        "enabled": enabled,
    })
}

#[sqlx::test]
async fn support_is_forbidden_on_every_integrations_route(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();
    let calls = [
        (Method::GET, "/integrations", None),
        (
            Method::PUT,
            "/integrations/onesignal",
            Some(onesignal_body(true)),
        ),
        (Method::DELETE, "/integrations/onesignal", None),
        (
            Method::POST,
            "/integrations/onesignal/test",
            Some(json!({ "channel": "push" })),
        ),
        (
            Method::PUT,
            "/integrations/appstract_sms",
            Some(sms_body(Some(APPSTRACT_KEY), true)),
        ),
        (Method::DELETE, "/integrations/plunk", None),
        (
            Method::POST,
            "/integrations/plunk/test",
            Some(json!({ "to": "owner@ebaarhomes.test" })),
        ),
    ];
    for (method, path, body) in calls {
        let (status, _) = send(
            &app,
            method.clone(),
            path,
            Some(&world.support),
            Some(world.org),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "support {method} {path}");
    }
    assert!(world.settings_row("onesignal").await.is_none());
    assert!(world.audit_changes().await.is_empty());
}

#[sqlx::test]
async fn onesignal_enable_needs_an_app_id_an_api_key_and_an_admin_pair(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();

    let mut no_app_id = onesignal_body(true);
    no_app_id["config"]["appId"] = Value::Null;
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(no_app_id),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["details"]["fields"]["config.appId"],
        "required"
    );

    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "config": onesignal_body(true)["config"].clone(), "enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_required");

    let mut admin_without_key = onesignal_body(false);
    admin_without_key["config"]["adminAppId"] = json!(ADMIN_APP_ID);
    let (status, body) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(admin_without_key),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "secret_required");

    let mut wrong_shape = onesignal_body(true);
    wrong_shape["secrets"]["apiKey"] = json!("re_not_onesignal_KEYVALUE_0000");
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(wrong_shape),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(world.settings_row("onesignal").await.is_none());
}

#[sqlx::test]
async fn onesignal_secrets_and_the_event_token_are_never_returned_or_audited(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app(
        Some(master_key()),
        ProviderEndpoints {
            plunk: "http://127.0.0.1:9".to_owned(),
            appstract_sms: "http://127.0.0.1:9".to_owned(),
            onesignal: "http://127.0.0.1:9".to_owned(),
            paystack: "http://127.0.0.1:9".to_owned(),
        },
    );
    let mut body = onesignal_body(true);
    body["config"]["adminAppId"] = json!(ADMIN_APP_ID);
    body["secrets"]["adminApiKey"] = json!(ONESIGNAL_ADMIN_KEY);
    body["secrets"]["eventStreamToken"] = json!(EVENT_TOKEN);

    let (status, put) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{put}");
    assert_eq!(put["secretLast4"]["apiKey"], "6789");
    assert_eq!(put["secretLast4"]["eventStreamToken"], "efgh");
    let (_, get) = send(
        &app,
        Method::GET,
        "/integrations",
        Some(&world.owner),
        Some(world.org),
        None,
    )
    .await;
    let audit = world.audit_changes().await;

    for secret in [ONESIGNAL_KEY, ONESIGNAL_ADMIN_KEY, EVENT_TOKEN] {
        assert!(
            !put.to_string().contains(secret),
            "PUT response leaks a secret"
        );
        assert!(
            !get.to_string().contains(secret),
            "GET response leaks a secret"
        );
        assert!(
            audit.iter().all(|(_, changes)| !changes.contains(secret)),
            "an audit row leaks a secret"
        );
    }
    assert_eq!(
        provider_by_label(&get, "onesignal")["webhook"]["secretSet"],
        true
    );
    assert_eq!(
        provider_by_label(&get, "onesignal")["webhook"]["lastReceivedAt"],
        Value::Null
    );
}

#[sqlx::test]
async fn the_appstract_webhook_secret_has_its_own_shape(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app_no_send();
    for bad in [
        "whsec_short",
        "whsec_has spaces in it 0000",
        "secret_no_prefix_0000",
    ] {
        let (status, _) = send(
            &app,
            Method::PUT,
            "/integrations/appstract_sms",
            Some(&world.owner),
            Some(world.org),
            Some(json!({
                "config": { "senderId": "EbaarHomes" },
                "secrets": { "webhookSecret": bad },
                "enabled": false
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
    assert!(world.settings_row("appstract_sms").await.is_none());

    // A valid secret is stored, and never echoed in a response or an audit row.
    let secret = "whsec_testsecret0000000000";
    let (status, saved) = send(
        &app,
        Method::PUT,
        "/integrations/appstract_sms",
        Some(&world.owner),
        Some(world.org),
        Some(json!({
            "config": { "senderId": "EbaarHomes" },
            "secrets": { "webhookSecret": secret },
            "enabled": false
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["secretLast4"]["webhookSecret"], "0000");
    assert_eq!(saved["webhook"]["secretSet"], true);
    assert!(
        !saved.to_string().contains(secret),
        "the response leaks the webhook secret"
    );
    assert!(
        world
            .audit_changes()
            .await
            .iter()
            .all(|(_, changes)| !changes.contains(secret)),
        "an audit row leaks the webhook secret"
    );
}

#[sqlx::test]
async fn onesignal_email_test_is_one_request_one_log_row_and_never_falls_back(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"id":"notif-1"}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(onesignal_body(true)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, tested) = send(
        &app,
        Method::POST,
        "/integrations/onesignal/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "channel": "email", "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true);
    assert_eq!(tested["status"], "sent");
    assert!(tested["logId"].is_string(), "{tested}");
    let seen = stand_in.seen();
    assert_eq!(seen.len(), 1, "one request, no fallback");
    assert!(
        seen[0].head.starts_with("POST /notifications?c=email "),
        "{}",
        seen[0].head
    );
    assert_eq!(
        seen[0].header("authorization"),
        Some(format!("Key {ONESIGNAL_KEY}"))
    );
    let payload: Value = serde_json::from_str(&seen[0].body).unwrap();
    assert_eq!(payload["email_to"], json!(["owner@ebaarhomes.test"]));
    assert_eq!(payload["email_from_address"], "bookings@ebaarhomes.com");

    let rows: Vec<(String, bool, String, String, String)> = sqlx::query_as(
        "SELECT provider, test, channel::text, status::text, recipient_masked
           FROM app.notification_log WHERE org_id = $1",
    )
    .bind(world.org)
    .fetch_all(&world.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 1);
    let (provider, test, channel, status, masked) = &rows[0];
    assert_eq!(
        (provider.as_str(), *test, channel.as_str(), status.as_str()),
        ("onesignal", true, "email", "sent")
    );
    // The row keeps the masked address only (`providers.md` §9.3).
    assert!(!masked.contains("owner@ebaarhomes.test"), "{masked}");
    let attempts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_attempts WHERE org_id = $1 AND provider = 'onesignal'",
    )
    .bind(world.org)
    .fetch_one(&world.pool)
    .await
    .unwrap();
    assert_eq!(attempts, 1);
}

#[sqlx::test]
async fn a_onesignal_server_error_is_recorded_and_never_retried_elsewhere(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(500, r#"{"errors":["boom"]}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(onesignal_body(true)),
    )
    .await;

    let (status, tested) = send(
        &app,
        Method::POST,
        "/integrations/onesignal/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "channel": "sms", "to": "+447700900123" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], false);
    assert_eq!(tested["status"], "failed");
    assert!(
        tested["error"].as_str().unwrap().starts_with("onesignal."),
        "{tested}"
    );
    assert_eq!(
        stand_in.seen().len(),
        1,
        "an ambiguous answer is never retried"
    );
}

#[sqlx::test]
async fn a_onesignal_push_test_needs_an_admin_subscription_and_sends_nothing(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"id":"push-1"}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    let mut body = onesignal_body(true);
    body["config"]["adminAppId"] = json!(ADMIN_APP_ID);
    body["secrets"]["adminApiKey"] = json!(ONESIGNAL_ADMIN_KEY);
    send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(body),
    )
    .await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/onesignal/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "channel": "push" })),
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "no_push_subscription");
    assert!(stand_in.seen().is_empty());
}

#[sqlx::test]
async fn a_onesignal_test_is_refused_before_any_send_when_the_body_is_wrong(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve(200, r#"{"id":"x"}"#).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(onesignal_body(true)),
    )
    .await;
    let bad = [
        json!({ "channel": "fax", "to": "owner@ebaarhomes.test" }),
        json!({ "channel": "email", "to": "not-an-email" }),
        json!({ "channel": "sms", "to": "0241234567" }),
        json!({ "channel": "push", "to": "owner@ebaarhomes.test" }),
        json!({ "to": "owner@ebaarhomes.test" }),
    ];
    for body in bad {
        let (status, _) = send(
            &app,
            Method::POST,
            "/integrations/onesignal/test",
            Some(&world.owner),
            Some(world.org),
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    assert!(stand_in.seen().is_empty());
}

#[sqlx::test]
async fn the_sixth_onesignal_test_in_an_hour_is_429_and_sends_nothing(pool: PgPool) {
    let world = world(pool).await;
    let stand_in = StandIn::serve_numbered(200).await;
    let app = world.app(Some(master_key()), stand_in.endpoints());
    send(
        &app,
        Method::PUT,
        "/integrations/onesignal",
        Some(&world.owner),
        Some(world.org),
        Some(onesignal_body(true)),
    )
    .await;
    for _ in 0..5 {
        let (status, _) = send(
            &app,
            Method::POST,
            "/integrations/onesignal/test",
            Some(&world.owner),
            Some(world.org),
            Some(json!({ "channel": "email", "to": "owner@ebaarhomes.test" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (status, body) = send(
        &app,
        Method::POST,
        "/integrations/onesignal/test",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "channel": "email", "to": "owner@ebaarhomes.test" })),
    )
    .await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(stand_in.seen().len(), 5);
}
