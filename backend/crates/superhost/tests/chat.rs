// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use superhost::features::chat::jobs::VisitorFollowupJob;
use superhost::jobs::{Job, JobContext};
use superhost::state::AppState;
use time::OffsetDateTime;
use tower::ServiceExt;
use uuid::Uuid;

const WEB: &str = "web-service-token-for-chat-tests-0123";
const SOCKET: &str = "wss://api.ebaarhomes.test/v1/chat/socket";
const CLIENT: &str = "0123456789abcdef0123456789abcdef";
const CLIENT_B: &str = "fedcba9876543210fedcba9876543210";

const GREETING: &str = "Hello. Ask us anything about a stay, or pick a question below.";
const ACK_CONTACT: &str = "Thanks. A member of the Ebaar Homes team will reply here.";
const ACK_NO_CONTACT: &str = "Thanks. A member of the Ebaar Homes team will reply here. If you may leave, tap Talk to a person and leave an email or phone number so we can let you know when we answer.";
const BUSY: &str = "Our chat is busy. Please use the contact page and we will reply by email.";

const NEVER_KEYS: [&str; 18] = [
    "email",
    "phone",
    "guestEmail",
    "guestPhone",
    "userId",
    "guestUserId",
    "bookingRef",
    "hiddenReason",
    "hiddenBy",
    "visitorId",
    "contactEmail",
    "contactPhone",
    "hiddenAt",
    "liftReason",
    "untilOn",
    "contactName",
    "staffName",
    "staffCount",
];

type Headers = Vec<(&'static str, String)>;

struct Resp {
    status: StatusCode,
    body: Value,
    headers: HeaderMap,
}

async fn go(
    app: &Router,
    method: Method,
    path: &str,
    headers: Headers,
    body: Option<Value>,
) -> Resp {
    let mut builder = Request::builder().method(method).uri(path);
    for (name, value) in &headers {
        builder = builder.header(*name, value.as_str());
    }
    let request = match body {
        Some(value) => builder
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&value).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    Resp {
        status,
        body,
        headers,
    }
}

async fn go_raw(app: &Router, path: &str, headers: Headers, bytes: &'static [u8]) -> Resp {
    let mut builder = Request::builder().method(Method::POST).uri(path);
    for (name, value) in &headers {
        builder = builder.header(*name, value.as_str());
    }
    let request = builder
        .header("content-type", "application/json")
        .body(Body::from(bytes))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Resp {
        status,
        body,
        headers,
    }
}

// ---------------------------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------------------------

fn state(pool: PgPool, keys: &TestKeys, socket: bool) -> AppState {
    let state = state_with_db(pool, keys).with_web_service_token(Some(WEB));
    if socket {
        state.with_chat_socket_url(Some(SOCKET))
    } else {
        state
    }
}

fn cookie() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

fn visitor(cookie: &str, client: &str) -> Headers {
    vec![
        ("x-web-service-token", WEB.to_owned()),
        ("x-chat-visitor", cookie.to_owned()),
        ("x-chat-client", client.to_owned()),
    ]
}

fn signed(mut headers: Headers, token: &str) -> Headers {
    headers.push(("authorization", bearer(token)));
    headers
}

fn staff(token: &str, org: Uuid) -> Headers {
    vec![
        ("authorization", bearer(token)),
        ("x-org-id", org.to_string()),
    ]
}

async fn shop(pool: &PgPool, keys: &TestKeys) -> (Uuid, String) {
    let owner = insert_user(pool, "sub-owner", "owner@ebaar.test", "Ama Owner").await;
    let org = insert_org(pool, owner, "Ebaar Homes").await;
    (
        org,
        token_for(keys, "sub-owner", "owner@ebaar.test", "Ama Owner"),
    )
}

async fn member(pool: &PgPool, keys: &TestKeys, org: Uuid, sub: &str, role: &str) -> String {
    let email = format!("{sub}@ebaar.test");
    let user = insert_user(pool, sub, &email, "Kofi Staff").await;
    add_member(pool, org, user, role).await;
    token_for(keys, sub, &email, "Kofi Staff")
}

async fn guest(pool: &PgPool, keys: &TestKeys, sub: &str, name: &str) -> (Uuid, String) {
    let email = format!("{sub}@guest.test");
    let user = insert_user(pool, sub, &email, name).await;
    (user, token_for(keys, sub, &email, name))
}

async fn seed_visitor(pool: &PgPool, org: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash)
         VALUES ($1, encode(sha256(convert_to($2, 'UTF8')), 'hex')) RETURNING id",
    )
    .bind(org)
    .bind(cookie())
    .fetch_one(pool)
    .await
    .expect("seed visitor")
}

async fn seed_conversation(
    pool: &PgPool,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
    status: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, guest_user_id, status, closed_at)
         VALUES ($1, $2, $3, $4, CASE WHEN $4 = 'closed' THEN now() END) RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .bind(status)
    .fetch_one(pool)
    .await
    .expect("seed conversation")
}

async fn guest_of(pool: &PgPool, conversation: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT guest_user_id FROM app.chat_conversations WHERE id = $1::uuid")
        .bind(conversation)
        .fetch_one(pool)
        .await
        .expect("conversation exists")
}

async fn say(app: &Router, visitor: &Headers, body: &str) -> Resp {
    go(
        app,
        Method::POST,
        "/chat/visitor/messages",
        visitor.clone(),
        Some(json!({ "clientId": Uuid::new_v4(), "body": body })),
    )
    .await
}

async fn session(app: &Router, visitor: &Headers) -> Resp {
    go(
        app,
        Method::POST,
        "/chat/visitor/session",
        visitor.clone(),
        Some(json!({ "page": "/homes/osu-garden-flat" })),
    )
    .await
}

async fn poll(app: &Router, visitor: &Headers) -> Resp {
    go(
        app,
        Method::GET,
        "/chat/visitor/conversation?afterSeq=0",
        visitor.clone(),
        None,
    )
    .await
}

fn conversation_id(body: &Value) -> String {
    body["conversation"]["id"]
        .as_str()
        .or_else(|| body["id"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn all_keys(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                out.insert(key.clone());
                all_keys(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| all_keys(item, out)),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Tracing capture (the analytics test pattern): one global subscriber, every line kept.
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

// ---------------------------------------------------------------------------------------------
// Negative: the web service token, the visitor headers and the roles come first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn visitor_routes_refuse_a_missing_or_wrong_web_service_token(pool: PgPool) {
    let keys = TestKeys::new();
    let (_org, _owner) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let c = cookie();

    // No token at all, and a wrong one of the right length.
    let no_token: Headers = vec![
        ("x-chat-visitor", c.clone()),
        ("x-chat-client", CLIENT.into()),
    ];
    let wrong: Headers = vec![
        ("x-web-service-token", "x".repeat(WEB.len())),
        ("x-chat-visitor", c.clone()),
        ("x-chat-client", CLIENT.into()),
    ];
    for headers in [no_token, wrong] {
        let r = go(
            &app,
            Method::POST,
            "/chat/visitor/session",
            headers,
            Some(json!({ "page": "/" })),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
        assert_eq!(r.body["error"]["code"], "UNAUTHENTICATED");
    }

    // The token is checked before the body is parsed: malformed JSON with a wrong token is 401.
    let wrong_with_bad_body: Headers = vec![
        ("x-web-service-token", "nope".into()),
        ("x-chat-visitor", c.clone()),
        ("x-chat-client", CLIENT.into()),
    ];
    let r = go_raw(
        &app,
        "/chat/visitor/messages",
        wrong_with_bad_body,
        b"{not json",
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);

    // Unset on the server: every call is refused, even with the same value.
    let unset = app_with_unset_token(&pool, &keys).await;
    let r = go(
        &unset,
        Method::POST,
        "/chat/visitor/session",
        visitor(&c, CLIENT),
        Some(json!({ "page": "/" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

async fn app_with_unset_token(pool: &PgPool, keys: &TestKeys) -> Router {
    app(state_with_db(pool.clone(), keys))
}

#[sqlx::test]
async fn a_malformed_visitor_cookie_is_400(pool: PgPool) {
    let keys = TestKeys::new();
    let (_org, _owner) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let too_short = "abc".to_owned();
    let too_long = "a".repeat(44);
    let bad_alphabet = format!("{}+", "a".repeat(42));
    for raw in [too_short, too_long, bad_alphabet] {
        let r = go(
            &app,
            Method::POST,
            "/chat/visitor/session",
            visitor(&raw, CLIENT),
            Some(json!({ "page": "/" })),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{raw}: {}", r.body);
        assert_eq!(r.body["error"]["code"], "VALIDATION_ERROR");
    }
}

#[sqlx::test]
async fn a_missing_or_malformed_client_hash_is_400(pool: PgPool) {
    let keys = TestKeys::new();
    let (_org, _owner) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let c = cookie();
    let missing: Headers = vec![
        ("x-web-service-token", WEB.into()),
        ("x-chat-visitor", c.clone()),
    ];
    let uppercase = CLIENT.to_uppercase();
    let short = CLIENT[..31].to_owned();
    let mut cases = vec![missing];
    for raw in [uppercase, short] {
        cases.push(visitor(&c, &raw));
    }
    for headers in cases {
        let r = go(
            &app,
            Method::GET,
            "/chat/visitor/conversation?afterSeq=0",
            headers,
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
        assert_eq!(r.body["error"]["code"], "VALIDATION_ERROR");
    }
}

#[sqlx::test]
async fn staff_chat_routes_refuse_cleaner_and_maintenance(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _owner) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    for (sub, role) in [("sub-cleaner", "cleaner"), ("sub-maint", "maintenance")] {
        let token = member(&pool, &keys, org, sub, role).await;
        for (method, path, body) in [
            (Method::GET, "/chat/summary", None),
            (Method::GET, "/chat/conversations", None),
            (Method::GET, "/chat/bot-answers", None),
            (
                Method::POST,
                "/chat/bot-answers",
                Some(json!({ "question": "Q", "answer": "A" })),
            ),
            (Method::GET, "/chat/canned-replies", None),
            (Method::POST, "/chat/ticket", Some(json!({}))),
        ] {
            let r = go(&app, method, path, staff(&token, org), body).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{role} {path}: {}", r.body);
            assert_eq!(r.body["error"]["code"], "FORBIDDEN");
        }
    }
}

#[sqlx::test]
async fn another_orgs_conversation_is_404(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let other_owner = insert_user(&pool, "sub-other", "other@ebaar.test", "Other Owner").await;
    let other = insert_other_org(&pool, other_owner, "Coastline Stays").await;
    let foreign_visitor = seed_visitor(&pool, other).await;
    let foreign = seed_conversation(&pool, other, foreign_visitor, None, "open").await;
    let app = app(state(pool, &keys, false));
    let path = format!("/chat/conversations/{foreign}");

    let r = go(&app, Method::GET, &path, staff(&owner_token, org), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    let r = go(
        &app,
        Method::POST,
        &format!("{path}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    let r = go(
        &app,
        Method::POST,
        &format!("{path}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    let r = go(
        &app,
        Method::POST,
        &format!("{path}/reopen"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

#[sqlx::test]
async fn staff_message_on_a_closed_conversation_is_422_conversation_closed(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    let r = say(&app, &v, "Is parking free?").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let id = conversation_id(&r.body);
    let r = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);

    let r = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "Yes, it is." })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.body["error"]["details"]["rule"], "conversation_closed");
}

#[sqlx::test]
async fn reopen_is_409_while_the_visitor_has_another_open_conversation(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    let first = conversation_id(&say(&app, &v, "First question").await.body);
    go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{first}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    // The visitor writes again after the close: a new conversation is open for the same browser.
    let second = conversation_id(&say(&app, &v, "Second question").await.body);
    assert_ne!(first, second);

    let r = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{first}/reopen"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "CONFLICT");
}

#[sqlx::test]
async fn the_eleventh_visitor_message_in_a_minute_is_429(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    for n in 1..=10 {
        let r = say(&app, &v, &format!("message {n}")).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    }
    let r = say(&app, &v, "message 11").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
    let retry = r.body["error"]["details"]["retryAfterSeconds"]
        .as_i64()
        .expect("retryAfterSeconds");
    assert!((1..=60).contains(&retry), "{retry}");
    assert_eq!(
        r.headers["retry-after"].to_str().unwrap(),
        retry.to_string()
    );
}

#[sqlx::test]
async fn the_sixty_first_visitor_message_in_an_hour_is_429(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _owner) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let c = cookie();
    let v = visitor(&c, CLIENT);
    // A closed conversation of the same browser holds 58 older visitor messages (2 to 59 minutes
    // ago: inside the hour, none inside the last minute).
    let visitor_row = seed_visitor_for_cookie(&pool, org, &c).await;
    let old = seed_conversation(&pool, org, visitor_row, None, "closed").await;
    sqlx::query(
        "INSERT INTO app.chat_messages (org_id, conversation_id, seq, author_kind, body, created_at)
         SELECT $1, $2, n, 'visitor', 'earlier', now() - make_interval(mins => 1 + n)
           FROM generate_series(1, 58) AS n",
    )
    .bind(org)
    .bind(old)
    .execute(&pool)
    .await
    .expect("seed messages");

    // 58 + the first message (59), then the 60th, then the 61st is refused.
    assert_eq!(say(&app, &v, "one").await.status, StatusCode::CREATED);
    assert_eq!(say(&app, &v, "two").await.status, StatusCode::CREATED);
    let r = say(&app, &v, "three").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
}

async fn seed_visitor_for_cookie(pool: &PgPool, org: Uuid, cookie: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash)
         VALUES ($1, encode(sha256(convert_to($2, 'UTF8')), 'hex')) RETURNING id",
    )
    .bind(org)
    .bind(cookie)
    .fetch_one(pool)
    .await
    .expect("seed visitor for cookie")
}

#[sqlx::test]
async fn the_121st_new_conversation_in_an_hour_is_429_with_the_busy_text(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _owner) = shop(&pool, &keys).await;
    // 120 conversations started in the last hour, each from its own browser and client.
    sqlx::query(
        "WITH v AS (
           INSERT INTO app.chat_visitors (org_id, token_hash)
           SELECT $1, encode(sha256(convert_to(gen_random_uuid()::text, 'UTF8')), 'hex')
             FROM generate_series(1, 120) RETURNING id)
         INSERT INTO app.chat_conversations (org_id, visitor_id, client_hash)
         SELECT $1, id, md5(id::text) FROM v",
    )
    .bind(org)
    .execute(&pool)
    .await
    .expect("seed 120 conversations");
    let app = app(state(pool, &keys, false));
    let r = say(&app, &visitor(&cookie(), CLIENT_B), "Can I arrive early?").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
    assert_eq!(r.body["error"]["message"], BUSY);
}

#[sqlx::test]
async fn the_eleventh_new_conversation_from_one_client_is_429_and_another_client_succeeds(
    pool: PgPool,
) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    for n in 1..=10 {
        let r = say(&app, &visitor(&cookie(), CLIENT), &format!("hello {n}")).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    }
    let r = say(&app, &visitor(&cookie(), CLIENT), "hello 11").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
    assert_ne!(r.body["error"]["message"], BUSY);
    assert!(r.body["error"]["details"]["retryAfterSeconds"].is_number());

    let r = say(&app, &visitor(&cookie(), CLIENT_B), "hello from elsewhere").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
}

#[sqlx::test]
async fn contact_needs_a_valid_email_or_phone(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    let cases = [
        json!({ "name": "Ama" }),
        json!({ "name": "Ama", "phone": "12" }),
        json!({ "name": "Ama", "phone": "+12" }),
        json!({ "name": "Ama", "email": "not-an-email" }),
        json!({ "name": "" , "email": "ama@example.com" }),
    ];
    for body in cases {
        let r = go(
            &app,
            Method::POST,
            "/chat/visitor/contact",
            v.clone(),
            Some(body.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {}", r.body);
        assert_eq!(r.body["error"]["code"], "VALIDATION_ERROR");
    }
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        v.clone(),
        Some(json!({ "name": "Ama", "phone": "+233 ABC" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    assert_eq!(
        r.body["error"]["details"]["fields"]["phone"],
        "invalid_phone"
    );
}

#[sqlx::test]
async fn the_21st_active_bot_answer_is_422_too_many_answers(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    for n in 1..=20 {
        let r = go(
            &app,
            Method::POST,
            "/chat/bot-answers",
            staff(&owner_token, org),
            Some(json!({ "question": format!("Question {n}"), "answer": format!("Answer {n}") })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    }
    let r = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&owner_token, org),
        Some(json!({ "question": "Question 21", "answer": "Answer 21" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.body["error"]["details"]["rule"], "too_many_answers");

    // An inactive answer does not count towards the 20.
    let r = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&owner_token, org),
        Some(json!({ "question": "Question 22", "answer": "Answer 22", "active": false })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
}

#[sqlx::test]
async fn staff_messages_are_limited_to_30_a_minute_per_user(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let id = conversation_id(&say(&app, &visitor(&cookie(), CLIENT), "Hi").await.body);
    for n in 1..=30 {
        let r = go(
            &app,
            Method::POST,
            &format!("/chat/conversations/{id}/messages"),
            staff(&owner_token, org),
            Some(json!({ "clientId": Uuid::new_v4(), "body": format!("reply {n}") })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{n}: {}", r.body);
    }
    let r = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "reply 31" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
}

#[sqlx::test]
async fn contact_forms_are_limited_to_five_an_hour_per_browser(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    for n in 1..=5 {
        let r = go(
            &app,
            Method::POST,
            "/chat/visitor/contact",
            v.clone(),
            Some(json!({ "name": format!("Ama {n}"), "email": "ama@example.com" })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{n}: {}", r.body);
    }
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        v.clone(),
        Some(json!({ "name": "Ama 6", "email": "ama@example.com" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
}

#[sqlx::test]
async fn tickets_are_limited_to_ten_per_ten_minutes(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, true));
    let v = visitor(&cookie(), CLIENT);
    for n in 1..=10 {
        let r = go(
            &app,
            Method::POST,
            "/chat/visitor/ticket",
            v.clone(),
            Some(json!({})),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{n}: {}", r.body);
    }
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/ticket",
        v.clone(),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "RATE_LIMITED");
}

#[sqlx::test]
async fn a_ticket_is_503_socket_unavailable_when_the_socket_url_is_unset(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/ticket",
        visitor(&cookie(), CLIENT),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "SOCKET_UNAVAILABLE");
}

#[sqlx::test]
async fn the_client_hash_never_appears_in_tracing_output(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let _ = captured();
    let app = app(state(pool, &keys, false));
    // A value no other test uses, so the captured output can only contain it from this test.
    let client = format!("{:032x}", Uuid::new_v4().as_u128());
    let v = visitor(&cookie(), &client);
    assert_eq!(
        say(&app, &v, "Hello there").await.status,
        StatusCode::CREATED
    );
    let bad = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        v.clone(),
        Some(json!({ "name": "Ama" })),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    for _ in 0..11 {
        let _ = say(&app, &v, "spam").await;
    }
    assert!(
        !logs().contains(&client),
        "the client hash reached the logs"
    );
}

// ---------------------------------------------------------------------------------------------
// Visitors: each browser sees only its own conversation.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn visitor_a_and_visitor_b_each_see_only_their_own_conversation(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let a = visitor(&cookie(), CLIENT);
    let b = visitor(&cookie(), CLIENT_B);
    let r_a = say(&app, &a, "hello from A").await;
    let r_b = say(&app, &b, "hello from B").await;
    assert_ne!(conversation_id(&r_a.body), conversation_id(&r_b.body));

    let seen_by_a = session(&app, &a).await;
    let texts_a: Vec<&str> = seen_by_a.body["conversation"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["body"].as_str())
        .collect();
    assert!(texts_a.contains(&"hello from A"));
    assert!(!texts_a.iter().any(|t| t.contains("from B")));

    let seen_by_b = poll(&app, &b).await;
    let texts_b = seen_by_b.body["conversation"]["messages"].to_string();
    assert!(texts_b.contains("hello from B"));
    assert!(!texts_b.contains("from A"));
}

#[sqlx::test]
async fn visitor_responses_never_carry_the_forbidden_keys(pool: PgPool) {
    let keys = TestKeys::new();
    let (_org, _owner) = shop(&pool, &keys).await;
    let (_guest_id, token) = guest(&pool, &keys, "sub-guest-keys", "Esi Guest").await;
    let app = app(state(pool, &keys, true));
    let anon = visitor(&cookie(), CLIENT);
    let signed_in = signed(visitor(&cookie(), CLIENT), &token);

    let mut responses = vec![
        session(&app, &anon).await,
        say(&app, &anon, "Hello").await,
        poll(&app, &anon).await,
        go(
            &app,
            Method::POST,
            "/chat/visitor/contact",
            anon.clone(),
            Some(json!({ "name": "Ama", "email": "ama@example.com", "phone": "0241234567" })),
        )
        .await,
        session(&app, &signed_in).await,
        go(
            &app,
            Method::POST,
            "/chat/visitor/contact",
            signed_in.clone(),
            Some(json!({ "name": "Esi" })),
        )
        .await,
        go(
            &app,
            Method::POST,
            "/chat/visitor/ticket",
            anon.clone(),
            Some(json!({})),
        )
        .await,
    ];
    responses.retain(|r| r.status.is_success());
    assert!(responses.len() >= 6, "{}", responses.len());
    for r in responses {
        let mut keys_seen = BTreeSet::new();
        all_keys(&r.body, &mut keys_seen);
        for forbidden in NEVER_KEYS {
            assert!(
                !keys_seen.contains(forbidden),
                "{forbidden} in a visitor response: {}",
                r.body
            );
        }
        // The stored contact values, as values: the email, the E.164 phone and the guest's email.
        let text = r.body.to_string();
        for value in [
            "ama@example.com",
            "+233241234567",
            "sub-guest-keys@guest.test",
        ] {
            assert!(
                !text.contains(value),
                "{value} in a visitor response: {text}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Shared browser (B6): a conversation linked to a guest is only ever shown to that guest.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_shared_browser_never_shows_one_guests_conversation_to_another(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let (guest_a, token_a) = guest(&pool, &keys, "sub-guest-a", "Ama Guest").await;
    let (guest_b, token_b) = guest(&pool, &keys, "sub-guest-b", "Kojo Guest").await;
    let app = app(state(pool.clone(), &keys, false));
    let c = cookie();
    let anon = visitor(&c, CLIENT);

    // The anonymous browser writes first; then guest A signs in on it and the conversation links.
    let first = conversation_id(&say(&app, &anon, "Is there a lift?").await.body);
    let as_a = signed(visitor(&c, CLIENT), &token_a);
    let r = session(&app, &as_a).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        conversation_id(&r.body),
        first,
        "the anonymous conversation links to A"
    );
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));

    // The same browser without a JWT, or as guest B, sees nothing of A's conversation.
    let r = session(&app, &anon).await;
    assert!(r.body["conversation"].is_null(), "{}", r.body);
    let r = poll(&app, &anon).await;
    assert!(r.body["conversation"].is_null(), "{}", r.body);
    let as_b = signed(visitor(&c, CLIENT), &token_b);
    let r = session(&app, &as_b).await;
    assert!(r.body["conversation"].is_null(), "{}", r.body);
    let r = poll(&app, &as_b).await;
    assert!(r.body["conversation"].is_null(), "{}", r.body);

    // B's first message starts a new conversation for B; A's link is unchanged.
    let r = say(&app, &as_b, "Do you have parking?").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let b_conv = conversation_id(&r.body);
    assert_ne!(b_conv, first);
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));
    assert_eq!(guest_of(&pool, &b_conv).await, Some(guest_b));

    // The anonymous visitor's next message is another new conversation, and A is not re-linked.
    let r = say(&app, &anon, "Anyone there?").await;
    let anon_conv = conversation_id(&r.body);
    assert_ne!(anon_conv, first);
    assert_ne!(anon_conv, b_conv);
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));
    let anon_guest: Option<Uuid> = guest_of(&pool, &anon_conv).await;
    assert_eq!(anon_guest, None);

    // A's own open conversation is their current one; the anonymous conversation is not linked
    // while A already has one (`data-model.md` §10.5.1).
    let r = session(&app, &as_a).await;
    assert_eq!(conversation_id(&r.body), first, "{}", r.body);
    assert_eq!(guest_of(&pool, &anon_conv).await, None);

    // With both browser conversations closed, A's closed conversation is still shown to A (under 24
    // hours), never to B, and the anonymous browser sees only its own closed one.
    for id in [&first, &anon_conv] {
        go(
            &app,
            Method::POST,
            &format!("/chat/conversations/{id}/close"),
            staff(&owner_token, org),
            Some(json!({})),
        )
        .await;
    }
    let r = session(&app, &as_a).await;
    assert_eq!(
        conversation_id(&r.body),
        first,
        "a closed conversation of A stays visible to A"
    );
    let r = session(&app, &as_b).await;
    assert_eq!(conversation_id(&r.body), b_conv);
    let r = session(&app, &anon).await;
    assert_eq!(
        conversation_id(&r.body),
        anon_conv,
        "the anonymous browser sees its own closed one"
    );
}

#[sqlx::test]
async fn a_guest_linked_conversation_is_never_re_linked_by_a_write(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let (guest_a, token_a) = guest(&pool, &keys, "sub-guest-link-a", "Ama Guest").await;
    let (_guest_b, token_b) = guest(&pool, &keys, "sub-guest-link-b", "Kojo Guest").await;
    let app = app(state(pool.clone(), &keys, false));
    let c = cookie();
    let anon = visitor(&c, CLIENT);
    let as_a = signed(visitor(&c, CLIENT), &token_a);
    let as_b = signed(visitor(&c, CLIENT), &token_b);
    let first = conversation_id(&say(&app, &as_a, "Hello from A").await.body);
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));

    // B writes with the same browser, through every write route: A's conversation keeps A.
    say(&app, &as_b, "Hello from B").await;
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/read",
        as_b.clone(),
        Some(json!({ "seq": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        as_b.clone(),
        Some(json!({ "name": "Kojo" })),
    )
    .await;
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));

    // The anonymous browser cannot see or change A's conversation either.
    let r = say(&app, &anon, "Anonymous").await;
    assert_ne!(conversation_id(&r.body), first);
    assert_eq!(guest_of(&pool, &first).await, Some(guest_a));
}

// ---------------------------------------------------------------------------------------------
// Positive: bot texts, handoff, staff replies, close and reopen, audit, sequencing, tickets.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_session_has_the_greeting_and_active_answers_in_position_order(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    for (question, answer) in [("Second?", "Second answer"), ("First?", "First answer")] {
        let r = go(
            &app,
            Method::POST,
            "/chat/bot-answers",
            staff(&owner_token, org),
            Some(json!({ "question": question, "answer": answer })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    }
    let r = session(&app, &visitor(&cookie(), CLIENT)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["greeting"], GREETING);
    assert_eq!(r.body["signedIn"], false);
    assert_eq!(r.body["socket"]["available"], false);
    assert!(r.body["conversation"].is_null());
    let questions: Vec<&str> = r.body["botAnswers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["question"].as_str().unwrap())
        .collect();
    assert_eq!(questions, ["Second?", "First?"]);
}

#[sqlx::test]
async fn a_quick_reply_appends_the_question_and_answer_without_awaiting(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let answer = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&owner_token, org),
        Some(json!({ "question": "How do I pay?", "answer": "By card or mobile money." })),
    )
    .await;
    let answer_id = answer.body["id"].as_str().unwrap().to_owned();
    let v = visitor(&cookie(), CLIENT);
    let r = go(
        &app,
        Method::POST,
        &format!("/chat/visitor/quick-replies/{answer_id}"),
        v.clone(),
        Some(json!({ "clientId": Uuid::new_v4() })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let messages = r.body["conversation"]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2, "{}", r.body);
    assert_eq!(messages[0]["authorKind"], "visitor");
    assert_eq!(messages[0]["body"], "How do I pay?");
    assert_eq!(messages[1]["authorKind"], "bot");
    assert_eq!(messages[1]["body"], "By card or mobile money.");
    assert_eq!(messages[1]["botAnswerId"], answer_id);
    assert_eq!(r.body["conversation"]["waiting"], false);

    // An unknown answer is 404.
    let r = go(
        &app,
        Method::POST,
        &format!("/chat/visitor/quick-replies/{}", Uuid::new_v4()),
        v,
        Some(json!({ "clientId": Uuid::new_v4() })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

#[sqlx::test]
async fn free_text_sets_waiting_and_one_acknowledgement_per_waiting_episode(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);

    let first = say(&app, &v, "Can I bring a cot?").await;
    let messages = first.body["conversation"]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2, "{}", first.body);
    assert_eq!(messages[1]["authorKind"], "bot");
    assert_eq!(messages[1]["body"], ACK_NO_CONTACT);
    assert_eq!(first.body["conversation"]["waiting"], true);
    let id = conversation_id(&first.body);

    // A second message in the same waiting episode gets no second acknowledgement.
    let second = say(&app, &v, "Also a high chair?").await;
    let bot_count = second.body["conversation"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["authorKind"] == "bot")
        .count();
    assert_eq!(bot_count, 0, "{}", second.body);

    // Staff reply: waiting clears and the first reply time is set.
    let reply = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "Yes to both." })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(reply.body["conversation"]["awaitingSince"], Value::Null);
    assert!(reply.body["conversation"]["firstStaffReplyAt"].is_string());
    assert_eq!(reply.body["message"]["authorName"], "Ama");

    // A new waiting episode gets a fresh acknowledgement.
    let third = say(&app, &v, "Thanks, one more thing.").await;
    let bots = third.body["conversation"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["authorKind"] == "bot")
        .count();
    assert_eq!(bots, 1, "{}", third.body);
}

#[sqlx::test]
async fn a_signed_in_visitor_gets_the_short_acknowledgement(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let (_guest_id, token) = guest(&pool, &keys, "sub-guest-ack", "Esi Guest").await;
    let app = app(state(pool, &keys, false));
    let r = say(
        &app,
        &signed(visitor(&cookie(), CLIENT), &token),
        "Early check-in?",
    )
    .await;
    let bot = r.body["conversation"]["messages"][1]["body"].clone();
    assert_eq!(bot, ACK_CONTACT, "{}", r.body);
}

#[sqlx::test]
async fn the_contact_form_writes_a_system_line_and_stores_normalised_contacts(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        v.clone(),
        Some(json!({ "name": "Ama", "email": "Ama@Example.com", "phone": "+233 24 123 4567" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["conversation"]["contact"]["name"], "Ama");
    assert_eq!(r.body["conversation"]["contact"]["hasEmail"], true);
    assert_eq!(r.body["conversation"]["contact"]["hasPhone"], true);
    let messages = r.body["conversation"]["messages"].as_array().unwrap();
    assert_eq!(messages[0]["authorKind"], "system");
    assert_eq!(messages[0]["body"], "Ama asked to talk to a person.");
    assert_eq!(messages[1]["body"], ACK_CONTACT);
    assert_eq!(r.body["conversation"]["waiting"], true);
}

#[sqlx::test]
async fn a_local_ghana_phone_is_normalised_to_e164(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        visitor(&cookie(), CLIENT),
        Some(json!({ "name": "Ama", "phone": "0241234567" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = conversation_id(&r.body);
    let detail = go(
        &app,
        Method::GET,
        &format!("/chat/conversations/{id}"),
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(
        detail.body["conversation"]["contact"]["phone"],
        "+233241234567"
    );
    assert_eq!(detail.body["conversation"]["contact"]["email"], Value::Null);
}

#[sqlx::test]
async fn a_signed_in_contact_uses_only_the_verified_email_and_phone(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let (_id, token) = guest(&pool, &keys, "sub-guest-verified", "Esi Guest").await;
    let app = app(state(pool, &keys, false));
    let signed_v = signed(visitor(&cookie(), CLIENT), &token);
    // The body carries no email or phone: the verified claims are used.
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        signed_v.clone(),
        Some(json!({ "name": "Esi", "email": "other@example.com" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);

    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        signed_v,
        Some(json!({ "name": "Esi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["conversation"]["contact"]["hasEmail"], true);
    let id = conversation_id(&r.body);
    let detail = go(
        &app,
        Method::GET,
        &format!("/chat/conversations/{id}"),
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(
        detail.body["conversation"]["contact"]["email"],
        "sub-guest-verified@guest.test"
    );
    assert!(
        detail.body["conversation"]["guest"]["id"]
            .as_str()
            .unwrap()
            .starts_with("u_")
    );
    assert_eq!(detail.body["conversation"]["guestRestriction"], Value::Null);
}

#[sqlx::test]
async fn staff_routes_return_the_contract_shape_and_the_guest_key(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let (guest_id, token) = guest(&pool, &keys, "sub-guest-shape", "Esi Guest").await;
    let app = app(state(pool, &keys, false));
    let r = say(
        &app,
        &signed(visitor(&cookie(), CLIENT), &token),
        "Is the wifi fast?",
    )
    .await;
    let id = conversation_id(&r.body);

    let summary = go(
        &app,
        Method::GET,
        "/chat/summary",
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(summary.status, StatusCode::OK, "{}", summary.body);
    assert_eq!(summary.body["waiting"], 1);
    assert_eq!(summary.body["open"], 1);
    assert!(summary.body["oldestWaitingSince"].is_string());

    let list = go(
        &app,
        Method::GET,
        "/chat/conversations?status=waiting",
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let item = &list.body["data"][0];
    assert_eq!(item["id"], id);
    assert_eq!(item["guest"]["id"], format!("u_{guest_id}"));
    assert_eq!(item["guest"]["name"], "Esi Guest");
    // A signed-in visitor's last message is the acknowledgement, so that is the preview.
    assert_eq!(item["preview"], ACK_CONTACT);
    assert_eq!(item["status"], "open");

    let bots = go(
        &app,
        Method::GET,
        "/chat/bot-answers",
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(bots.status, StatusCode::OK);
    assert_eq!(bots.body["nextCursor"], Value::Null);
}

#[sqlx::test]
async fn closing_and_reopening_are_audited(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let id = conversation_id(&say(&app, &visitor(&cookie(), CLIENT), "Hello").await.body);
    let closed = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.body);
    assert_eq!(closed.body["status"], "closed");
    assert!(closed.body["closedAt"].is_string());
    assert_eq!(closed.body["closedBy"]["name"], "Ama Owner");

    let again = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        again.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        again.body
    );
    assert_eq!(again.body["error"]["details"]["rule"], "invalid_transition");

    let reopened = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/reopen"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(reopened.status, StatusCode::OK, "{}", reopened.body);
    assert_eq!(reopened.body["status"], "open");
    assert_eq!(reopened.body["closedAt"], Value::Null);

    for action in ["chat.close", "chat.reopen"] {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM app.audit_log WHERE org_id = $1 AND action = $2 AND entity_id = $3::uuid",
        )
        .bind(org)
        .bind(action)
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count, 1, "{action} is audited once");
    }
}

#[sqlx::test]
async fn bot_answer_and_canned_reply_writes_are_audited_by_field_name(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let created = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&owner_token, org),
        Some(json!({ "question": "Parking?", "answer": "Yes, one bay." })),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let id = created.body["id"].as_str().unwrap().to_owned();
    let patched = go(
        &app,
        Method::PATCH,
        &format!("/chat/bot-answers/{id}"),
        staff(&owner_token, org),
        Some(json!({ "answer": "Secret new wording 4711." })),
    )
    .await;
    assert_eq!(patched.status, StatusCode::OK, "{}", patched.body);

    let update: Value = sqlx::query_scalar(
        "SELECT changes FROM app.audit_log WHERE org_id = $1 AND action = 'chat_bot_answer.update'",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(update["after"]["changed"], json!(["answer"]));
    assert!(!update.to_string().contains("4711"), "{update}");

    let canned = go(
        &app,
        Method::POST,
        "/chat/canned-replies",
        staff(&owner_token, org),
        Some(json!({ "title": "Check-in", "body": "Check-in is from 15:00." })),
    )
    .await;
    assert_eq!(canned.status, StatusCode::CREATED, "{}", canned.body);
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE org_id = $1 AND action = 'chat_canned_reply.create'",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn support_can_reply_and_manage_bot_answers(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _owner) = shop(&pool, &keys).await;
    let support = member(&pool, &keys, org, "sub-support", "support").await;
    let app = app(state(pool, &keys, false));
    let id = conversation_id(&say(&app, &visitor(&cookie(), CLIENT), "Hi").await.body);
    let reply = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&support, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "Hello from support." })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let bot = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&support, org),
        Some(json!({ "question": "Keys?", "answer": "Collect them at reception." })),
    )
    .await;
    assert_eq!(bot.status, StatusCode::CREATED, "{}", bot.body);
    let close = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/close"),
        staff(&support, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(close.status, StatusCode::OK, "{}", close.body);
}

#[sqlx::test]
async fn concurrent_staff_sends_get_gapless_sequence_numbers(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let id = conversation_id(&say(&app, &visitor(&cookie(), CLIENT), "Hi").await.body);

    let mut tasks = Vec::new();
    for n in 1..=20 {
        let app = app.clone();
        let token = owner_token.clone();
        let path = format!("/chat/conversations/{id}/messages");
        tasks.push(tokio::spawn(async move {
            go(
                &app,
                Method::POST,
                &path,
                staff(&token, org),
                Some(json!({ "clientId": Uuid::new_v4(), "body": format!("parallel {n}") })),
            )
            .await
        }));
    }
    for task in tasks {
        let r = task.await.unwrap();
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    }

    let detail = go(
        &app,
        Method::GET,
        &format!("/chat/conversations/{id}?afterSeq=0&limit=200"),
        staff(&owner_token, org),
        None,
    )
    .await;
    let seqs: Vec<i64> = detail.body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["seq"].as_i64().unwrap())
        .collect();
    let expected: Vec<i64> = (1..=i64::try_from(seqs.len()).unwrap()).collect();
    assert_eq!(seqs, expected, "no gaps, no duplicates");
    // The visitor's first message, its acknowledgement and twenty staff replies.
    assert_eq!(seqs.len(), 22);
}

#[sqlx::test]
async fn a_client_id_replay_returns_200_with_the_stored_message(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let v = visitor(&cookie(), CLIENT);
    let visitor_key = Uuid::new_v4();
    let first = go(
        &app,
        Method::POST,
        "/chat/visitor/messages",
        v.clone(),
        Some(json!({ "clientId": visitor_key, "body": "Same message" })),
    )
    .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let id = conversation_id(&first.body);
    let replay = go(
        &app,
        Method::POST,
        "/chat/visitor/messages",
        v,
        Some(json!({ "clientId": visitor_key, "body": "Same message" })),
    )
    .await;
    assert_eq!(replay.status, StatusCode::OK, "{}", replay.body);
    assert_eq!(conversation_id(&replay.body), id);
    let visitor_count = replay.body["conversation"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["authorKind"] == "visitor")
        .count();
    assert_eq!(
        visitor_count, 1,
        "the replay does not store a second message"
    );

    let staff_key = Uuid::new_v4();
    let body = json!({ "clientId": staff_key, "body": "Replying once" });
    let sent = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(body.clone()),
    )
    .await;
    assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.body);
    let again = go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(body),
    )
    .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body);
    assert_eq!(again.body["message"]["id"], sent.body["message"]["id"]);
}

#[sqlx::test]
async fn every_chat_write_notifies_ids_only(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let mut listener = PgListener::connect_with(&pool).await.unwrap();
    listener.listen("chat_events").await.unwrap();

    let secret_text = "Body text that must never reach a notification";
    let id = conversation_id(
        &say(&app, &visitor(&cookie(), CLIENT), secret_text)
            .await
            .body,
    );
    go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "Staff reply text" })),
    )
    .await;
    go(
        &app,
        Method::POST,
        &format!("/chat/conversations/{id}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;

    let mut payloads = Vec::new();
    while let Ok(Ok(notification)) =
        tokio::time::timeout(Duration::from_millis(400), listener.recv()).await
    {
        payloads.push(notification.payload().to_owned());
    }
    // One notification per write transaction: the visitor message, the staff reply and the close.
    assert!(payloads.len() >= 3, "{payloads:?}");
    for payload in &payloads {
        assert!(payload.len() <= 200, "{payload}");
        assert!(!payload.contains("text"), "{payload}");
        let value: Value = serde_json::from_str(payload).unwrap();
        let keys: BTreeSet<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let kind = value["k"].as_str().unwrap();
        match kind {
            "message" => assert_eq!(keys, BTreeSet::from(["c", "k", "o", "s"])),
            "conversation" => assert_eq!(keys, BTreeSet::from(["c", "k", "o"])),
            other => panic!("unexpected kind {other}"),
        }
        assert_eq!(value["o"], org.to_string());
        assert_eq!(value["c"], id);
    }
}

#[sqlx::test]
async fn a_visitor_ticket_records_the_guest_and_stores_only_the_hash(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _owner) = shop(&pool, &keys).await;
    let (guest_id, token) = guest(&pool, &keys, "sub-guest-ticket", "Esi Guest").await;
    let app = app(state(pool.clone(), &keys, true));
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/ticket",
        signed(visitor(&cookie(), CLIENT), &token),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let ticket = r.body["ticket"].as_str().unwrap().to_owned();
    assert_eq!(ticket.len(), 43);
    assert_eq!(r.body["socketUrl"], SOCKET);

    let digest: String = sqlx::query_scalar("SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(&ticket)
        .fetch_one(&pool)
        .await
        .unwrap();
    let row: (Uuid, Option<Uuid>, i64) = sqlx::query_as(
        "SELECT org_id, guest_user_id, extract(epoch FROM expires_at - created_at)::bigint
           FROM app.chat_tickets WHERE token_hash = $1",
    )
    .bind(&digest)
    .fetch_one(&pool)
    .await
    .expect("the ticket is stored by hash");
    assert_eq!(row.0, org);
    assert_eq!(row.1, Some(guest_id));
    assert_eq!(row.2, 60);
    let stored_raw: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.chat_tickets WHERE token_hash = $1 OR token_hash = $2",
    )
    .bind(&ticket)
    .bind(&ticket)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored_raw, 0, "the raw ticket is never stored");
}

#[sqlx::test]
async fn bot_answers_and_canned_replies_are_paged_and_validated(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let blank = go(
        &app,
        Method::POST,
        "/chat/canned-replies",
        staff(&owner_token, org),
        Some(json!({ "title": "   ", "body": "Body" })),
    )
    .await;
    assert_eq!(blank.status, StatusCode::BAD_REQUEST, "{}", blank.body);
    let extra = go(
        &app,
        Method::POST,
        "/chat/bot-answers",
        staff(&owner_token, org),
        Some(json!({ "question": "Q", "answer": "A", "colour": "red" })),
    )
    .await;
    assert_eq!(extra.status, StatusCode::BAD_REQUEST, "{}", extra.body);

    let created = go(
        &app,
        Method::POST,
        "/chat/canned-replies",
        staff(&owner_token, org),
        Some(json!({ "title": "Parking", "body": "Parking is on the street." })),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let list = go(
        &app,
        Method::GET,
        "/chat/canned-replies",
        staff(&owner_token, org),
        None,
    )
    .await;
    assert_eq!(list.body["data"][0]["title"], "Parking");
    assert_eq!(list.body["data"][0]["position"], 0);
    assert_eq!(list.body["nextCursor"], Value::Null);
}

#[sqlx::test]
async fn the_51st_canned_reply_is_422_too_many_replies(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    for n in 1..=50 {
        let r = go(
            &app,
            Method::POST,
            "/chat/canned-replies",
            staff(&owner_token, org),
            Some(json!({ "title": format!("Reply {n}"), "body": format!("Body {n}") })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{n}: {}", r.body);
    }
    let r = go(
        &app,
        Method::POST,
        "/chat/canned-replies",
        staff(&owner_token, org),
        Some(json!({ "title": "Reply 51", "body": "Body 51" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.body["error"]["details"]["rule"], "too_many_replies");
}

#[sqlx::test]
async fn concurrent_new_conversations_from_one_client_stop_at_the_hourly_cap(pool: PgPool) {
    let keys = TestKeys::new();
    let _ = shop(&pool, &keys).await;
    let app = app(state(pool, &keys, false));
    let mut tasks = Vec::new();
    for _ in 0..15 {
        let app = app.clone();
        tasks.push(tokio::spawn(async move {
            let v = visitor(&cookie(), CLIENT);
            say(&app, &v, "Hi").await
        }));
    }
    let (mut started, mut limited) = (0, 0);
    for task in tasks {
        let r = task.await.unwrap();
        match r.status {
            StatusCode::CREATED => started += 1,
            StatusCode::TOO_MANY_REQUESTS => limited += 1,
            other => panic!("unexpected status {other}: {}", r.body),
        }
    }
    assert_eq!(started, 10, "the per-client cap holds under concurrency");
    assert_eq!(limited, 5);
}

// ---------------------------------------------------------------------------------------------
// GE-25: staff presence, the read clamp and the 30-minute follow-up, over HTTP.
// ---------------------------------------------------------------------------------------------

const FOLLOW_WEB: &str = "https://web.ebaar.test";

fn followup_state(pool: PgPool, keys: &TestKeys) -> AppState {
    let mut app_state = state(pool, keys, false).with_app_env("development");
    app_state.web_url = Some(FOLLOW_WEB.to_owned());
    app_state
}

async fn followup_tick(app_state: &AppState, pool: &PgPool, at: OffsetDateTime) -> u32 {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    VisitorFollowupJob
        .run(
            JobContext {
                state: app_state,
                pool,
                started_at: at,
            },
            deadline,
        )
        .await
        .expect("the follow-up job succeeds")
}

async fn staff_says(app: &Router, token: &str, org: Uuid, conversation: &str, body: &str) -> Resp {
    go(
        app,
        Method::POST,
        &format!("/chat/conversations/{conversation}/messages"),
        staff(token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": body })),
    )
    .await
}

async fn last_seq(pool: &PgPool, conversation: &str) -> i32 {
    sqlx::query_scalar("SELECT last_seq FROM app.chat_conversations WHERE id = $1::uuid")
        .bind(conversation)
        .fetch_one(pool)
        .await
        .expect("conversation exists")
}

async fn read_and_notified(pool: &PgPool, conversation: &str) -> (i32, i32) {
    sqlx::query_as(
        "SELECT visitor_read_seq, visitor_notified_seq
           FROM app.chat_conversations WHERE id = $1::uuid",
    )
    .bind(conversation)
    .fetch_one(pool)
    .await
    .expect("conversation exists")
}

async fn age_message(pool: &PgPool, conversation: &str, seq: i32, minutes: i32) {
    sqlx::query(
        "UPDATE app.chat_messages SET created_at = now() - make_interval(mins => $3)
          WHERE conversation_id = $1::uuid AND seq = $2",
    )
    .bind(conversation)
    .bind(seq)
    .bind(minutes)
    .execute(pool)
    .await
    .expect("age the message");
}

async fn set_contact_email(pool: &PgPool, conversation: &str, email: &str) {
    sqlx::query("UPDATE app.chat_conversations SET contact_email = $2 WHERE id = $1::uuid")
        .bind(conversation)
        .bind(email)
        .execute(pool)
        .await
        .expect("set the contact email");
}

async fn staff_ticket_row(pool: &PgPool, org: Uuid, user: Uuid, age_secs: f64) {
    sqlx::query(
        "INSERT INTO app.chat_tickets (token_hash, org_id, kind, user_id, expires_at, created_at)
         VALUES (encode(sha256(convert_to($1, 'UTF8')), 'hex'), $2, 'staff', $3,
                 now() + interval '60 seconds', now() - make_interval(secs => $4))",
    )
    .bind(cookie())
    .bind(org)
    .bind(user)
    .bind(age_secs)
    .execute(pool)
    .await
    .expect("insert a staff ticket");
}

async fn clear_tickets(pool: &PgPool, org: Uuid) {
    sqlx::query("DELETE FROM app.chat_tickets WHERE org_id = $1")
        .bind(org)
        .execute(pool)
        .await
        .expect("clear the tickets");
}

fn top_level_keys(body: &Value) -> BTreeSet<String> {
    body.as_object()
        .expect("a JSON object")
        .keys()
        .cloned()
        .collect()
}

fn keys_of(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[sqlx::test]
async fn a_visitor_who_read_the_reply_over_http_gets_no_follow_up(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let job_state = followup_state(pool.clone(), &keys);
    let reader = visitor(&cookie(), CLIENT);
    let control = visitor(&cookie(), CLIENT_B);
    let read_conv = conversation_id(&say(&app, &reader, "Is there parking?").await.body);
    let control_conv = conversation_id(&say(&app, &control, "Is there parking?").await.body);

    let mut replies = Vec::new();
    for (conversation, email) in [
        (&read_conv, "reader.visitor@example.com"),
        (&control_conv, "control.visitor@example.com"),
    ] {
        set_contact_email(&pool, conversation, email).await;
        let r = staff_says(&app, &owner_token, org, conversation, "We have parking.").await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        let seq = last_seq(&pool, conversation).await;
        age_message(&pool, conversation, seq, 31).await;
        replies.push(seq);
    }

    // The reader reads the reply, and only that.
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/read",
        reader.clone(),
        Some(json!({ "seq": replies[0] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // Only the control conversation is due.
    let at = OffsetDateTime::now_utc();
    assert_eq!(followup_tick(&job_state, &pool, at).await, 1);
    assert_eq!(read_and_notified(&pool, &read_conv).await.1, 0);
    assert_eq!(
        read_and_notified(&pool, &control_conv).await.1,
        replies[1],
        "the unread reply is followed up"
    );
}

#[sqlx::test]
async fn a_read_past_the_last_message_is_stored_as_the_last_message(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let job_state = followup_state(pool.clone(), &keys);
    let anon = visitor(&cookie(), CLIENT);
    let conversation = conversation_id(&say(&app, &anon, "Is there a lift?").await.body);
    set_contact_email(&pool, &conversation, "lift.visitor@example.com").await;

    let r = staff_says(
        &app,
        &owner_token,
        org,
        &conversation,
        "Yes, there is a lift.",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let first_reply = last_seq(&pool, &conversation).await;
    age_message(&pool, &conversation, first_reply, 40).await;

    // A read of 99 (past the last message) stores the last message, so nothing later is hidden.
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/read",
        anon.clone(),
        Some(json!({ "seq": 99 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        read_and_notified(&pool, &conversation).await,
        (first_reply, 0)
    );
    let at = OffsetDateTime::now_utc();
    assert_eq!(
        followup_tick(&job_state, &pool, at).await,
        0,
        "already read"
    );

    // A later reply, unread and thirty-one minutes old, is still followed up.
    let r = staff_says(
        &app,
        &owner_token,
        org,
        &conversation,
        "Breakfast is included.",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let second_reply = last_seq(&pool, &conversation).await;
    age_message(&pool, &conversation, second_reply, 31).await;
    assert_eq!(followup_tick(&job_state, &pool, at).await, 1);
    assert_eq!(
        read_and_notified(&pool, &conversation).await.1,
        second_reply
    );
}

#[sqlx::test]
async fn a_read_counts_only_on_a_conversation_closed_less_than_a_day_ago(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let recent = visitor(&cookie(), CLIENT);
    let old = visitor(&cookie(), CLIENT_B);
    let recent_conv = conversation_id(&say(&app, &recent, "Hello").await.body);
    let old_conv = conversation_id(&say(&app, &old, "Hello").await.body);
    for id in [&recent_conv, &old_conv] {
        let r = go(
            &app,
            Method::POST,
            &format!("/chat/conversations/{id}/close"),
            staff(&owner_token, org),
            Some(json!({})),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    }
    sqlx::query("UPDATE app.chat_conversations SET closed_at = now() - interval '25 hours' WHERE id = $1::uuid")
        .bind(&old_conv)
        .execute(&pool)
        .await
        .unwrap();

    // Closed an hour ago: the read is stored.
    let seq = last_seq(&pool, &recent_conv).await;
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/read",
        recent.clone(),
        Some(json!({ "seq": 99 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(read_and_notified(&pool, &recent_conv).await.0, seq);

    // Closed twenty-five hours ago: the browser no longer has it, so the read changes nothing.
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/read",
        old.clone(),
        Some(json!({ "seq": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(read_and_notified(&pool, &old_conv).await.0, 0);
}

#[sqlx::test]
async fn staff_online_is_a_boolean_for_active_staff_only_and_nothing_else(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, true));
    let anon = visitor(&cookie(), CLIENT);
    let conversation = conversation_id(&say(&app, &anon, "Is anyone there?").await.body);
    let session_keys = keys_of(&[
        "botAnswers",
        "conversation",
        "greeting",
        "signedIn",
        "socket",
        "staffOnline",
    ]);

    // Nothing has happened yet: nobody is online.
    let s = session(&app, &anon).await;
    assert_eq!(top_level_keys(&s.body), session_keys, "{}", s.body);
    assert_eq!(s.body["staffOnline"], json!(false));
    let p = poll(&app, &anon).await;
    assert_eq!(
        top_level_keys(&p.body),
        keys_of(&["conversation", "staffOnline"])
    );
    assert_eq!(p.body["staffOnline"], json!(false));

    // The owner's ticket, under five minutes old, makes the storefront online.
    let t = go(
        &app,
        Method::POST,
        "/chat/ticket",
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert!(t.status.is_success(), "{}", t.body);
    assert_eq!(session(&app, &anon).await.body["staffOnline"], json!(true));
    assert_eq!(poll(&app, &anon).await.body["staffOnline"], json!(true));

    // Six minutes old: not online any more.
    sqlx::query(
        "UPDATE app.chat_tickets SET created_at = now() - interval '6 minutes' WHERE org_id = $1",
    )
    .bind(org)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(session(&app, &anon).await.body["staffOnline"], json!(false));

    // A cleaner's fresh ticket never counts: cleaners cannot answer chat.
    clear_tickets(&pool, org).await;
    let _ = member(&pool, &keys, org, "sub-cleaner", "cleaner").await;
    staff_ticket_row(&pool, org, user_id(&pool, "sub-cleaner").await, 10.0).await;
    assert_eq!(session(&app, &anon).await.body["staffOnline"], json!(false));

    // Admin, manager and support each count while their ticket is fresh.
    for (sub, role) in [
        ("sub-admin", "admin"),
        ("sub-manager", "manager"),
        ("sub-support", "support"),
    ] {
        clear_tickets(&pool, org).await;
        let _ = member(&pool, &keys, org, sub, role).await;
        staff_ticket_row(&pool, org, user_id(&pool, sub).await, 10.0).await;
        assert_eq!(
            session(&app, &anon).await.body["staffOnline"],
            json!(true),
            "{role}"
        );
    }

    // The support member is removed: the same fresh ticket no longer counts.
    sqlx::query("DELETE FROM app.members WHERE org_id = $1 AND user_id = $2")
        .bind(org)
        .bind(user_id(&pool, "sub-support").await)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(session(&app, &anon).await.body["staffOnline"], json!(false));

    // A staff reply under ten minutes old is online with no ticket at all.
    clear_tickets(&pool, org).await;
    let replier = member(&pool, &keys, org, "sub-replier", "support").await;
    let r = staff_says(&app, &replier, org, &conversation, "Yes, we are here.").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let reply = last_seq(&pool, &conversation).await;
    age_message(&pool, &conversation, reply, 9).await;
    assert_eq!(poll(&app, &anon).await.body["staffOnline"], json!(true));
    age_message(&pool, &conversation, reply, 11).await;
    assert_eq!(poll(&app, &anon).await.body["staffOnline"], json!(false));
}

#[sqlx::test]
async fn visitor_b_never_sees_visitor_a_contact_values_or_staff_detail(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner_token) = shop(&pool, &keys).await;
    let app = app(state(pool.clone(), &keys, false));
    let a = visitor(&cookie(), CLIENT);
    let b = visitor(&cookie(), CLIENT_B);
    let a_conv = conversation_id(&say(&app, &a, "Hello from A").await.body);
    let r = go(
        &app,
        Method::POST,
        "/chat/visitor/contact",
        a.clone(),
        Some(json!({
            "name": "Ada Contact",
            "email": "ada.contact@example.com",
            "phone": "0241234567"
        })),
    )
    .await;
    assert!(r.status.is_success(), "{}", r.body);
    let r = staff_says(
        &app,
        &owner_token,
        org,
        &a_conv,
        "Ama here, looking at your question.",
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);

    let b_conv = conversation_id(&say(&app, &b, "Hello from B").await.body);
    assert_ne!(a_conv, b_conv);
    let session_keys = keys_of(&[
        "botAnswers",
        "conversation",
        "greeting",
        "signedIn",
        "socket",
        "staffOnline",
    ]);
    for response in [session(&app, &b).await, poll(&app, &b).await] {
        let text = response.body.to_string();
        assert!(text.contains("Hello from B"), "{text}");
        assert!(response.body["conversation"]["contact"].is_null(), "{text}");
        for leaked in [
            "Ada",
            "ada.contact@example.com",
            "+233241234567",
            "0241234567",
            "Ama",
            "Hello from A",
            "looking at your question",
        ] {
            assert!(!text.contains(leaked), "{leaked} reached visitor B: {text}");
        }
        assert!(response.body["staffOnline"].is_boolean(), "{text}");
    }
    assert_eq!(top_level_keys(&session(&app, &b).await.body), session_keys);
}

async fn user_id(pool: &PgPool, sub: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = $1")
        .bind(sub)
        .fetch_one(pool)
        .await
        .expect("the user exists")
}
