// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::notifications::jobs::ReconcileJob;
use superhost::jobs::{Job, JobContext, JobError};
use superhost::state::AppState;
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tower::ServiceExt;
use uuid::Uuid;

const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";
const WEBHOOK_SECRET: &str = "whsec_testsecret0000000000";
const EVENT_TOKEN: &str = "ev_token_for_tests-0123456789ABCDEFabcdef";
const APPSTRACT_PATH: &str = "/public/webhooks/appstract-sms";
const ONESIGNAL_PATH: &str = "/public/webhooks/onesignal";
const CREATED_AT: &str = "2026-12-02T10:00:00Z";
const ALLOWED_DATA_KEYS: [&str; 6] = [
    "id",
    "status",
    "segments",
    "errorCode",
    "refunded",
    "batchId",
];

// ---------------------------------------------------------------------------------------------
// HMAC-SHA256 for the test signatures. This crate has no hashing dependency, and the connector only
// exposes the Paystack (SHA-512) helper, so the test carries a small SHA-256 and checks it against
// published vectors before any signature is trusted.
// ---------------------------------------------------------------------------------------------

const ROUND: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(input: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = input.to_vec();
    let bit_length = (input.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                block[4 * index],
                block[4 * index + 1],
                block[4 * index + 2],
                block[4 * index + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(choose)
                .wrapping_add(ROUND[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut digest = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        digest[4 * index..4 * index + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
    inner.extend_from_slice(message);
    let inner_digest = sha256(&inner);
    let mut outer: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
    outer.extend_from_slice(&inner_digest);
    sha256(&outer)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn appstract_header(secret: &str, t: i64, body: &[u8]) -> String {
    let mut signed = format!("{t}.").into_bytes();
    signed.extend_from_slice(body);
    format!("t={t},v1={}", hex(&hmac_sha256(secret.as_bytes(), &signed)))
}

fn now_unix() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

#[test]
fn the_test_hmac_matches_published_vectors_and_the_connector() {
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    let body = br#"{"id":"evt_x"}"#;
    let header = appstract_header(WEBHOOK_SECRET, now_unix(), body);
    assert!(
        superhost_connectors::appstract_sms::verify_webhook_signature(
            WEBHOOK_SECRET.as_bytes(),
            &header,
            body,
            now_unix(),
        )
    );
}

// ---------------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------------

const FIXTURE: &[u8] = br#"{"id":"evt_test_1","type":"message.delivered","createdAt":"2026-12-02T10:00:00Z","data":{"id":"msg_test_1","to":"+233241234567","from":"EbaarHomes","status":"delivered","segments":1,"reference":"otp-abc123","batchId":null,"errorCode":null,"refunded":false}}"#;

fn appstract_event(id: &str, kind: &str, data: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({ "id": id, "type": kind, "createdAt": CREATED_AT, "data": data }))
        .unwrap()
}

fn onesignal_event(id: &str, kind: &str, message: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "id": id,
        "kind": kind,
        "timestamp": CREATED_AT,
        "messageId": message,
        "subscriptionId": "5d1c2f3a-7b8e-4f9a-8c0d-1e2f3a4b5c6d",
    }))
    .unwrap()
}

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
    other_org: Uuid,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    // The first organisation of an empty test database is the storefront.
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let other_owner = insert_user(&pool, "sub-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, other_owner, "Elsewhere").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        keys,
        pool,
        org,
        other_org,
    }
}

fn state_for(world: &World, endpoints: ProviderEndpoints) -> AppState {
    state_with_db(world.pool.clone(), &world.keys)
        .with_app_env("development")
        .with_internal_token(Some(INTERNAL))
        .with_admin_url(Some("https://app.example.test"))
        .with_encryption_key(Some(EncryptionKey::from_bytes([0x5a; 32])))
        .with_provider_endpoints(endpoints)
}

async fn put_provider(app: &Router, world: &World, provider: &str, body: Value) {
    let (status, reply) = send(
        app,
        Method::PUT,
        &format!("/integrations/{provider}"),
        Some(world.owner.as_str()),
        Some(world.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
}

async fn appstract(app: &Router, world: &World, live: bool) {
    put_provider(
        app,
        world,
        "appstract_sms",
        json!({
            "config": { "senderId": "EbaarHomes" },
            "secrets": { "apiKey": "appstract_test_key_0000000000", "webhookSecret": WEBHOOK_SECRET },
            "enabled": live,
        }),
    )
    .await;
}

async fn onesignal(app: &Router, world: &World, live: bool) {
    put_provider(
        app,
        world,
        "onesignal",
        json!({
            "config": {
                "appId": "0f6b7c2e-9a1d-4c3b-8e5f-2a7d9c1b4e60",
                "emailFromAddress": "bookings@ebaarhomes.test",
                "smsFrom": "+233302123456",
            },
            "secrets": { "apiKey": "os_v2_app_test0000000000000000", "eventStreamToken": EVENT_TOKEN },
            "enabled": live,
        }),
    )
    .await;
}

struct Seeded {
    log: Uuid,
    attempt: Uuid,
}

async fn seed(
    pool: &PgPool,
    org: Uuid,
    provider: &str,
    message: &str,
    channel: &str,
    status: &str,
) -> Seeded {
    let is_final = matches!(
        status,
        "delivered" | "undelivered" | "failed" | "expired" | "bounced" | "suppressed"
    );
    let log: Uuid = sqlx::query_scalar(
        "INSERT INTO app.notification_log
            (org_id, channel, provider, template, recipient_masked, recipient_hash, status, created_at)
         VALUES ($1, $2::app.notification_channel, $3, 'booking_confirmed_sms', '+23324*****67',
                 'hash-for-tests', $4::app.notification_status, now() - interval '20 minutes')
         RETURNING id",
    )
    .bind(org)
    .bind(channel)
    .bind(provider)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap();
    let attempt: Uuid = sqlx::query_scalar(
        "INSERT INTO app.notification_attempts
            (org_id, log_id, seq, provider, status, provider_message_id, sent_at, final_at, created_at)
         VALUES ($1, $2, 1, $3, $4::app.notification_status, $5, now() - interval '19 minutes',
                 CASE WHEN $6 THEN now() END, now() - interval '20 minutes')
         RETURNING id",
    )
    .bind(org)
    .bind(log)
    .bind(provider)
    .bind(status)
    .bind(message)
    .bind(is_final)
    .fetch_one(pool)
    .await
    .unwrap();
    Seeded { log, attempt }
}

async fn attempt_state(pool: &PgPool, attempt: Uuid) -> (String, bool, Option<String>) {
    let (status, final_at, via): (String, Option<OffsetDateTime>, Option<String>) = sqlx::query_as(
        "SELECT status::text, final_at, delivered_via FROM app.notification_attempts WHERE id = $1",
    )
    .bind(attempt)
    .fetch_one(pool)
    .await
    .unwrap();
    (status, final_at.is_some(), via)
}

async fn events_of(pool: &PgPool, attempt: Uuid) -> Vec<(String, String, bool)> {
    sqlx::query_as(
        "SELECT source, status::text, applied FROM app.notification_status_events
          WHERE attempt_id = $1 ORDER BY recorded_at, id",
    )
    .bind(attempt)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn claimed(pool: &PgPool, provider: &str) -> Vec<(String, String, Value)> {
    sqlx::query_as(
        "SELECT provider_event_id, status, payload FROM app.provider_events
          WHERE provider = $1::app.provider ORDER BY created_at, id",
    )
    .bind(provider)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn post(
    app: &Router,
    path: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("content-type", "application/json");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}

async fn post_appstract(app: &Router, secret: &str, body: Vec<u8>) -> (StatusCode, Value) {
    let header = appstract_header(secret, now_unix(), &body);
    post(
        app,
        APPSTRACT_PATH,
        &[("x-signature", header.as_str())],
        body,
    )
    .await
}

async fn post_onesignal(app: &Router, token: &str, body: Vec<u8>) -> (StatusCode, Value) {
    let bearer = format!("Bearer {token}");
    post(
        app,
        ONESIGNAL_PATH,
        &[("authorization", bearer.as_str())],
        body,
    )
    .await
}

// ---------------------------------------------------------------------------------------------
// A stand-in provider: scripted answers and a record of every request it received.
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Script {
    answers: HashMap<String, (u16, String)>,
    seen: Vec<String>,
}

struct StandIn {
    base: String,
    script: Arc<Mutex<Script>>,
    _task: JoinHandle<()>,
}

impl StandIn {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let script = Arc::new(Mutex::new(Script::default()));
        let shared = Arc::clone(&script);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut head = Vec::new();
                let mut chunk = [0u8; 1024];
                while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < 16384 {
                    let read = stream.read(&mut chunk).await.unwrap_or(0);
                    if read == 0 {
                        break;
                    }
                    head.extend_from_slice(&chunk[..read]);
                }
                let text = String::from_utf8_lossy(&head).to_string();
                let line = text.lines().next().unwrap_or_default().to_owned();
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let target = parts.next().unwrap_or_default();
                let path = target.split('?').next().unwrap_or_default().to_owned();
                let key = format!("{method} {path}");
                let (status, body) = {
                    let mut script = shared.lock().unwrap();
                    script.seen.push(key.clone());
                    script
                        .answers
                        .get(&key)
                        .cloned()
                        .unwrap_or((404, "{}".to_owned()))
                };
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        Self {
            base,
            script,
            _task: task,
        }
    }

    fn answer(&self, method: &str, path: &str, status: u16, body: &str) {
        self.script
            .lock()
            .unwrap()
            .answers
            .insert(format!("{method} {path}"), (status, body.to_owned()));
    }

    fn seen(&self) -> Vec<String> {
        self.script.lock().unwrap().seen.clone()
    }

    fn endpoints(&self) -> ProviderEndpoints {
        ProviderEndpoints {
            plunk: self.base.clone(),
            appstract_sms: self.base.clone(),
            onesignal: self.base.clone(),
            paystack: self.base.clone(),
        }
    }
}

fn unreachable_endpoints() -> ProviderEndpoints {
    ProviderEndpoints {
        plunk: "http://127.0.0.1:9".to_owned(),
        appstract_sms: "http://127.0.0.1:9".to_owned(),
        onesignal: "http://127.0.0.1:9".to_owned(),
        paystack: "http://127.0.0.1:9".to_owned(),
    }
}

async fn run_reconcile(state: &AppState, pool: &PgPool) -> Result<u32, JobError> {
    ReconcileJob
        .run(
            JobContext {
                state,
                pool,
                started_at: OffsetDateTime::now_utc(),
            },
            Instant::now() + Duration::from_secs(8),
        )
        .await
}

// ---------------------------------------------------------------------------------------------
// AppStract: signature, token-less and replay refusals (negative first).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_forged_appstract_signature_is_401_and_stores_nothing(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let forged = format!("t={},v1={}", now_unix(), "0".repeat(64));
    let (status, body) = post(
        &app,
        APPSTRACT_PATH,
        &[("x-signature", forged.as_str())],
        FIXTURE.to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(
        claimed(&w.pool, "appstract_sms").await.is_empty(),
        "a forged event is claimed"
    );
    assert!(events_of(&w.pool, seeded.attempt).await.is_empty());
    assert_eq!(attempt_state(&w.pool, seeded.attempt).await.0, "sent");
}

#[sqlx::test]
async fn a_signature_made_with_another_secret_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (status, body) =
        post_appstract(&app, "whsec_anothersecret00000000", FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(claimed(&w.pool, "appstract_sms").await.is_empty());
}

#[sqlx::test]
async fn a_stale_or_future_timestamp_is_401_and_one_inside_the_window_is_accepted(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    for skew in [-310_i64, 310] {
        let body = appstract_event(
            "evt_skew",
            "message.delivered",
            json!({ "id": "msg_test_1", "status": "delivered" }),
        );
        let header = appstract_header(WEBHOOK_SECRET, now_unix() + skew, &body);
        let (status, reply) = post(
            &app,
            APPSTRACT_PATH,
            &[("x-signature", header.as_str())],
            body,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "skew {skew}: {reply}");
    }
    assert!(
        claimed(&w.pool, "appstract_sms").await.is_empty(),
        "a stale event is claimed"
    );

    let body = appstract_event(
        "evt_edge",
        "message.delivered",
        json!({ "id": "msg_test_1", "status": "delivered" }),
    );
    let header = appstract_header(WEBHOOK_SECRET, now_unix() - 240, &body);
    let (status, reply) = post(
        &app,
        APPSTRACT_PATH,
        &[("x-signature", header.as_str())],
        body,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
}

#[sqlx::test]
async fn a_missing_or_malformed_signature_header_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let t = now_unix();
    let v1 = "0".repeat(64);
    let malformed = [
        String::new(),
        format!("t={t}"),
        format!("v1={v1}"),
        format!("t=abc,v1={v1}"),
        format!("t={t},t={t},v1={v1}"),
        format!("t={t},v1=ABCDEF{}", "0".repeat(58)),
        format!("t={t},v1={}", "0".repeat(63)),
    ];
    for header in malformed {
        let (status, reply) = post(
            &app,
            APPSTRACT_PATH,
            &[("x-signature", header.as_str())],
            FIXTURE.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{header}: {reply}");
    }
    let (status, reply) = post(&app, APPSTRACT_PATH, &[], FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "no header: {reply}");
    assert!(claimed(&w.pool, "appstract_sms").await.is_empty());
}

#[sqlx::test]
async fn with_no_stored_secret_every_appstract_event_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (status, body) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(claimed(&w.pool, "appstract_sms").await.is_empty());
}

#[sqlx::test]
async fn an_oversized_body_is_413_only_once_it_is_signed(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let padding = "x".repeat(17 * 1024);
    let big = appstract_event(
        "evt_big",
        "message.sent",
        json!({ "id": "msg_test_1", "status": "sent", "pad": padding }),
    );
    let (status, body) = post_appstract(&app, WEBHOOK_SECRET, big.clone()).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");

    let (status, body) = post(&app, APPSTRACT_PATH, &[("x-signature", "t=1,v1=00")], big).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "an unsigned oversized body is refused as unsigned: {body}"
    );
    assert!(
        claimed(&w.pool, "appstract_sms").await.is_empty(),
        "a 413 claims nothing"
    );
}

#[sqlx::test]
async fn a_replayed_appstract_event_is_200_and_adds_no_second_status_event(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (first, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(first, StatusCode::OK, "{reply}");
    let (second, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(second, StatusCode::OK, "{reply}");

    assert_eq!(
        claimed(&w.pool, "appstract_sms").await.len(),
        1,
        "one claim per event id"
    );
    let events = events_of(&w.pool, seeded.attempt).await;
    assert_eq!(
        events,
        vec![("webhook".into(), "delivered".into(), true)],
        "the replay adds nothing"
    );
}

#[sqlx::test]
async fn an_appstract_event_for_an_unknown_message_changes_no_attempt(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_other_1",
        "sms",
        "sent",
    )
    .await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(attempt_state(&w.pool, seeded.attempt).await.0, "sent");
    assert!(events_of(&w.pool, seeded.attempt).await.is_empty());
    let rows = claimed(&w.pool, "appstract_sms").await;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].1, "ignored",
        "an unknown message is recorded as ignored"
    );
}

#[sqlx::test]
async fn an_appstract_event_for_another_orgs_message_changes_nothing(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let foreign = seed(
        &w.pool,
        w.other_org,
        "appstract_sms",
        "msg_test_1",
        "sms",
        "sent",
    )
    .await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(
        attempt_state(&w.pool, foreign.attempt).await.0,
        "sent",
        "another org's attempt moved"
    );
    assert!(events_of(&w.pool, foreign.attempt).await.is_empty());
}

#[sqlx::test]
async fn a_webhook_never_sends_a_message(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    let app = app(state_for(&w, stand_in.endpoints()));
    // Both providers are live, so a send would have somewhere to go.
    appstract(&app, &w, true).await;
    onesignal(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (status, _) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK);
    let body = onesignal_event("evt_os_send", "message.sms.delivered", "msg_test_1");
    let (status, _) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        stand_in.seen().is_empty(),
        "a webhook reached a provider: {:?}",
        stand_in.seen()
    );
}

#[sqlx::test]
async fn the_stored_appstract_payload_keeps_only_the_allow_listed_fields(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (status, _) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK);
    let rows = claimed(&w.pool, "appstract_sms").await;
    assert_eq!(rows.len(), 1);
    let stored = rows[0].2.to_string();
    for forbidden in [
        "+233241234567",
        "EbaarHomes",
        "otp-abc123",
        "\"to\"",
        "\"from\"",
        "\"reference\"",
    ] {
        assert!(
            !stored.contains(forbidden),
            "the stored payload holds {forbidden}: {stored}"
        );
    }
    let data = rows[0].2["data"].as_object().expect("data is stored");
    for key in data.keys() {
        assert!(
            ALLOWED_DATA_KEYS.contains(&key.as_str()),
            "{key} is not allow-listed"
        );
    }
    assert_eq!(data["id"], "msg_test_1");
    assert_eq!(data["status"], "delivered");
    assert_eq!(rows[0].2["type"], "message.delivered");
}

#[sqlx::test]
async fn a_delivered_after_undelivered_is_recorded_with_applied_false(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_test_1",
        "sms",
        "undelivered",
    )
    .await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(
        attempt_state(&w.pool, seeded.attempt).await.0,
        "undelivered"
    );
    assert_eq!(
        events_of(&w.pool, seeded.attempt).await,
        vec![("webhook".into(), "delivered".into(), false)]
    );
}

#[sqlx::test]
async fn a_late_delivered_after_expired_is_applied(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_test_1",
        "sms",
        "expired",
    )
    .await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let (status_now, final_set, via) = attempt_state(&w.pool, seeded.attempt).await;
    assert_eq!(status_now, "delivered");
    assert!(final_set);
    assert_eq!(via.as_deref(), Some("sms"));
    assert_eq!(
        events_of(&w.pool, seeded.attempt).await,
        vec![("webhook".into(), "delivered".into(), true)]
    );
}

#[sqlx::test]
async fn a_malformed_body_after_a_valid_signature_is_400(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, b"not json".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{reply}");
    let no_id = serde_json::to_vec(&json!({ "type": "message.sent", "data": {} })).unwrap();
    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, no_id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{reply}");
    assert!(claimed(&w.pool, "appstract_sms").await.is_empty());
}

#[sqlx::test]
async fn a_valid_delivered_event_marks_the_attempt_delivered_via_sms(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;

    let (status, reply) = post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let (state_now, final_set, via) = attempt_state(&w.pool, seeded.attempt).await;
    assert_eq!(
        (state_now.as_str(), final_set, via.as_deref()),
        ("delivered", true, Some("sms"))
    );
    let log: (String, Option<String>) = sqlx::query_as(
        "SELECT status::text, delivered_via FROM app.notification_log WHERE id = $1",
    )
    .bind(seeded.log)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        log,
        ("delivered".to_owned(), Some("sms".to_owned())),
        "the log row mirrors the attempt"
    );
}

// ---------------------------------------------------------------------------------------------
// OneSignal: token refusals, replays, unknown messages and the allow-list.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_onesignal_event_without_a_token_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_1", "message.sms.delivered", "msg_os_1");
    let (status, reply) = post(&app, ONESIGNAL_PATH, &[], body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{reply}");
    assert!(claimed(&w.pool, "onesignal").await.is_empty());
    assert_eq!(attempt_state(&w.pool, seeded.attempt).await.0, "sent");
}

#[sqlx::test]
async fn a_wrong_onesignal_token_or_the_appstract_secret_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    appstract(&app, &w, true).await;
    seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_2", "message.sms.delivered", "msg_os_1");
    for wrong in [
        "ev_token_for_tests-0123456789ABCDEFabcdeX".to_owned(),
        format!("{EVENT_TOKEN}x"),
        WEBHOOK_SECRET.to_owned(),
        String::new(),
    ] {
        let (status, reply) = post_onesignal(&app, &wrong, body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{wrong}: {reply}");
    }
    let bare = post(
        &app,
        ONESIGNAL_PATH,
        &[("authorization", EVENT_TOKEN)],
        body.clone(),
    )
    .await;
    assert_eq!(
        bare.0,
        StatusCode::UNAUTHORIZED,
        "a token without the Bearer scheme: {}",
        bare.1
    );
    assert!(claimed(&w.pool, "onesignal").await.is_empty());
}

#[sqlx::test]
async fn with_no_onesignal_token_every_event_is_401(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_3", "message.sms.delivered", "msg_os_1");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{reply}");
    assert!(claimed(&w.pool, "onesignal").await.is_empty());
}

#[sqlx::test]
async fn an_oversized_onesignal_body_is_413_and_a_malformed_one_is_400(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;

    let padding = "x".repeat(17 * 1024);
    let big = serde_json::to_vec(
        &json!({ "id": "evt_big", "kind": "message.sms.delivered", "pad": padding }),
    )
    .unwrap();
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, big).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{reply}");

    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, b"{".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{reply}");
    let missing =
        serde_json::to_vec(&json!({ "kind": "message.sms.delivered", "messageId": "msg_os_1" }))
            .unwrap();
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, missing).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a missing id: {reply}");
    let no_kind = serde_json::to_vec(&json!({ "id": "evt_nk", "messageId": "msg_os_1" })).unwrap();
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, no_kind).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a missing kind: {reply}");
    assert!(claimed(&w.pool, "onesignal").await.is_empty());
}

#[sqlx::test]
async fn a_replayed_onesignal_event_adds_no_second_status_event(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_4", "message.sms.undelivered", "msg_os_1");
    let (first, reply) = post_onesignal(&app, EVENT_TOKEN, body.clone()).await;
    assert_eq!(first, StatusCode::OK, "{reply}");
    let (second, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(second, StatusCode::OK, "{reply}");
    assert_eq!(claimed(&w.pool, "onesignal").await.len(), 1);
    assert_eq!(
        events_of(&w.pool, seeded.attempt).await,
        vec![("webhook".into(), "undelivered".into(), true)]
    );
}

#[sqlx::test]
async fn an_sms_delivered_event_schedules_one_check_two_minutes_out(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_5", "message.sms.delivered", "msg_os_1");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let (state_now, final_set, via) = attempt_state(&w.pool, seeded.attempt).await;
    assert_eq!(state_now, "delivered");
    assert!(final_set);
    assert_eq!(
        via, None,
        "the channel is learnt later from the View message endpoint"
    );
    let next: Option<f64> = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM (next_check_at - now()))::float8 FROM app.notification_attempts WHERE id = $1",
    )
    .bind(seeded.attempt)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    let seconds = next.expect("one extra check is scheduled");
    assert!(
        (100.0..=125.0).contains(&seconds),
        "the check is two minutes out, got {seconds}"
    );
}

#[sqlx::test]
async fn an_email_received_event_delivers_by_email_with_no_extra_check(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "onesignal", "msg_os_mail", "email", "sent").await;

    let body = onesignal_event("evt_os_6", "message.email.received", "msg_os_mail");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(
        attempt_state(&w.pool, seeded.attempt).await,
        ("delivered".to_owned(), true, Some("email".to_owned()))
    );
    let next: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT next_check_at FROM app.notification_attempts WHERE id = $1")
            .bind(seeded.attempt)
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert!(next.is_none());
}

#[sqlx::test]
async fn an_onesignal_event_for_an_unknown_message_changes_no_attempt(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;
    let foreign = seed(
        &w.pool,
        w.other_org,
        "onesignal",
        "msg_os_foreign",
        "sms",
        "sent",
    )
    .await;

    let unknown = onesignal_event("evt_os_7", "message.sms.delivered", "msg_os_nobody");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, unknown).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let other = onesignal_event("evt_os_8", "message.sms.delivered", "msg_os_foreign");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, other).await;
    assert_eq!(status, StatusCode::OK, "{reply}");

    assert_eq!(attempt_state(&w.pool, seeded.attempt).await.0, "sent");
    assert_eq!(
        attempt_state(&w.pool, foreign.attempt).await.0,
        "sent",
        "another org's attempt moved"
    );
    assert!(events_of(&w.pool, seeded.attempt).await.is_empty());
    assert!(events_of(&w.pool, foreign.attempt).await.is_empty());
    let rows = claimed(&w.pool, "onesignal").await;
    assert!(rows.iter().all(|row| row.1 == "ignored"), "{rows:?}");
}

#[sqlx::test]
async fn the_stored_onesignal_payload_keeps_kind_message_and_timestamp_only(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    seed(&w.pool, w.org, "onesignal", "msg_os_1", "sms", "sent").await;

    let body = onesignal_event("evt_os_9", "message.sms.delivered", "msg_os_1");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let rows = claimed(&w.pool, "onesignal").await;
    assert_eq!(rows.len(), 1);
    let payload = rows[0].2.as_object().expect("an object");
    let mut keys: Vec<&str> = payload.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["kind", "messageId", "timestamp"]);
    assert!(
        !rows[0].2.to_string().contains("5d1c2f3a"),
        "a subscription id was stored"
    );
}

#[sqlx::test]
async fn a_push_unsubscribed_event_revokes_the_subscription_of_any_user(pool: PgPool) {
    let w = world(pool).await;
    let app = app(state_for(&w, unreachable_endpoints()));
    onesignal(&app, &w, true).await;
    let guest = insert_user(&w.pool, "sub-guest", "guest@example.test", "Ama").await;
    sqlx::query(
        "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id)
         VALUES ($1, $2, 'web', '5d1c2f3a-7b8e-4f9a-8c0d-1e2f3a4b5c6d')",
    )
    .bind(w.org)
    .bind(guest)
    .execute(&w.pool)
    .await
    .unwrap();

    let body = onesignal_event("evt_os_push", "message.push.unsubscribed", "msg_push_1");
    let (status, reply) = post_onesignal(&app, EVENT_TOKEN, body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let revoked: bool = sqlx::query_scalar(
        "SELECT revoked_at IS NOT NULL FROM app.push_subscriptions WHERE org_id = $1 AND subscription_id = '5d1c2f3a-7b8e-4f9a-8c0d-1e2f3a4b5c6d'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert!(revoked, "the subscription of another user is still live");
}

// ---------------------------------------------------------------------------------------------
// A webhook and the reconcile job meet on one attempt: the change is applied once.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_concurrent_webhook_and_reconcile_apply_the_same_attempt_once(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/v1/messages/msg_test_1",
        200,
        r#"{"id":"msg_test_1","status":"delivered","segments":1,"cost":null,"errorCode":null,"sentAt":null,"deliveredAt":null,"test":false}"#,
    );
    let app = app(state_for(&w, stand_in.endpoints()));
    appstract(&app, &w, true).await;
    let seeded = seed(&w.pool, w.org, "appstract_sms", "msg_test_1", "sms", "sent").await;
    // Due for its first check now.
    sqlx::query("UPDATE app.notification_attempts SET next_check_at = now() - interval '1 minute' WHERE id = $1")
        .bind(seeded.attempt)
        .execute(&w.pool)
        .await
        .unwrap();
    let state = state_for(&w, stand_in.endpoints());

    let (webhook, reconcile) = tokio::join!(
        post_appstract(&app, WEBHOOK_SECRET, FIXTURE.to_vec()),
        run_reconcile(&state, &w.pool),
    );
    assert_eq!(webhook.0, StatusCode::OK, "{}", webhook.1);
    reconcile.expect("the reconcile run finishes");

    assert_eq!(attempt_state(&w.pool, seeded.attempt).await.0, "delivered");
    let events = events_of(&w.pool, seeded.attempt).await;
    let applied: Vec<_> = events.iter().filter(|event| event.2).collect();
    assert_eq!(applied.len(), 1, "exactly one input applied: {events:?}");
    assert_eq!(applied[0].1, "delivered");
}
