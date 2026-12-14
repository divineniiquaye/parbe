// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::*;
use serde_json::{Value, json};
use sqlx::ConnectOptions;
use sqlx::PgPool;
use superhost::features::chat::socket::{ChatHub, ChatLimits};
use superhost::state::AppState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tower::ServiceExt;
use tower_http::timeout::TimeoutLayer;
use uuid::Uuid;

const WEB: &str = "web-service-token-for-chat-socket-01";
const ORIGIN: &str = "http://localhost:3000";
const ORIGIN_ADMIN: &str = "http://localhost:3001";
const SOCKET_URL: &str = "ws://127.0.0.1:8080/v1/chat/socket";
const CLIENT: &str = "0123456789abcdef0123456789abcdef";
const CLIENT_B: &str = "fedcba9876543210fedcba9876543210";
const WS_KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";
const WS_ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";
const LONG_IDLE: Duration = Duration::from_secs(60);

// ---------------------------------------------------------------------------------------------
// HTTP harness
// ---------------------------------------------------------------------------------------------

type Headers = Vec<(&'static str, String)>;

struct Resp {
    status: StatusCode,
    body: Value,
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
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    Resp { status, body }
}

struct Harness {
    state: AppState,
    http: Router,
    addr: SocketAddr,
    server: JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn unpooled_url(pool: &PgPool) -> String {
    pool.connect_options().to_url_lossy().to_string()
}

fn state_for(pool: &PgPool, keys: &TestKeys, limits: ChatLimits, idle: Duration) -> AppState {
    state_with_db(pool.clone(), keys)
        .with_web_service_token(Some(WEB))
        .with_chat_socket_url(Some(SOCKET_URL))
        .with_chat_allowed_origins(vec![ORIGIN.to_owned(), ORIGIN_ADMIN.to_owned()])
        .with_chat_limits(limits)
        .with_chat_fanout(Some(&unpooled_url(pool)), idle)
}

async fn serve(state: AppState, layer_timeout: Option<Duration>) -> Harness {
    let http = superhost::router().with_state(state.clone());
    let router = match layer_timeout {
        Some(duration) => http.clone().layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            duration,
        )),
        None => http.clone(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Harness {
        state,
        http,
        addr,
        server,
    }
}

async fn harness(
    pool: &PgPool,
    keys: &TestKeys,
    limits: ChatLimits,
    idle: Duration,
    layer_timeout: Option<Duration>,
) -> Harness {
    serve(state_for(pool, keys, limits, idle), layer_timeout).await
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

fn cookie() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

async fn shop(pool: &PgPool, keys: &TestKeys) -> (Uuid, String) {
    let owner = insert_user(pool, "sub-owner", "owner@ebaar.test", "Ama Owner").await;
    let org = insert_org(pool, owner, "Ebaar Homes").await;
    (
        org,
        token_for(keys, "sub-owner", "owner@ebaar.test", "Ama Owner"),
    )
}

async fn visitor_ticket(h: &Harness, headers: Headers) -> String {
    let response = go(&h.http, Method::POST, "/chat/visitor/ticket", headers, None).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["ticket"].as_str().unwrap().to_owned()
}

async fn staff_ticket(h: &Harness, token: &str, org: Uuid) -> String {
    let response = go(
        &h.http,
        Method::POST,
        "/chat/ticket",
        staff(token, org),
        None,
    )
    .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["ticket"].as_str().unwrap().to_owned()
}

async fn fresh_ticket(h: &Harness, guest: Option<&str>) -> (String, String) {
    let cookie = cookie();
    let headers = match guest {
        Some(token) => signed(visitor(&cookie, CLIENT), token),
        None => visitor(&cookie, CLIENT),
    };
    let ticket = visitor_ticket(h, headers).await;
    (cookie, ticket)
}

async fn say(h: &Harness, headers: Headers, text: &str) -> Value {
    let response = go(
        &h.http,
        Method::POST,
        "/chat/visitor/messages",
        headers,
        Some(json!({ "clientId": Uuid::new_v4(), "body": text })),
    )
    .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    response.body
}

fn conversation_id(body: &Value) -> Uuid {
    Uuid::parse_str(body["conversation"]["id"].as_str().unwrap()).unwrap()
}

fn last_seq(body: &Value) -> i64 {
    body["conversation"]["lastSeq"].as_i64().unwrap()
}

// ---------------------------------------------------------------------------------------------
// The raw WebSocket client (`development-plan.md` §14.7)
// ---------------------------------------------------------------------------------------------

enum ServerFrame {
    Text(String),
    Binary,
    Ping(Vec<u8>),
    Pong,
    Close(Option<u16>),
}

enum Upgrade {
    Accepted(WsClient),
    Refused { status: u16, headers: String },
}

struct WsClient {
    stream: TcpStream,
    buffered: Vec<u8>,
    auto_pong: bool,
}

impl WsClient {
    async fn connect(addr: SocketAddr, origin: Option<&str>) -> Upgrade {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let mut request = format!(
            "GET /chat/socket HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: {WS_KEY}\r\n\
             Sec-WebSocket-Version: 13\r\n"
        );
        if let Some(origin) = origin {
            request.push_str(&format!("Origin: {origin}\r\n"));
        }
        request.push_str("\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();

        let mut raw = Vec::new();
        let mut chunk = [0u8; 1024];
        let head_len = loop {
            let read = stream.read(&mut chunk).await.unwrap();
            assert!(read > 0, "the server closed during the upgrade");
            raw.extend_from_slice(&chunk[..read]);
            if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                break position + 4;
            }
        };
        let head = String::from_utf8_lossy(&raw[..head_len]).to_string();
        let status: u16 = head
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        if status != 101 {
            return Upgrade::Refused {
                status,
                headers: head,
            };
        }
        assert!(
            head.to_ascii_lowercase()
                .contains(&format!("sec-websocket-accept: {WS_ACCEPT}").to_ascii_lowercase()),
            "the server must accept the fixed key: {head}"
        );
        Upgrade::Accepted(Self {
            stream,
            buffered: raw[head_len..].to_vec(),
            auto_pong: true,
        })
    }

    async fn connect_ok(addr: SocketAddr, origin: Option<&str>) -> Self {
        match Self::connect(addr, origin).await {
            Upgrade::Accepted(client) => client,
            Upgrade::Refused { status, headers } => {
                panic!("the upgrade was refused with {status}: {headers}")
            }
        }
    }

    async fn take(&mut self, n: usize) -> Option<Vec<u8>> {
        while self.buffered.len() < n {
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk).await {
                Ok(0) | Err(_) => return None,
                Ok(read) => self.buffered.extend_from_slice(&chunk[..read]),
            }
        }
        Some(self.buffered.drain(..n).collect())
    }

    async fn read_frame(&mut self) -> Option<ServerFrame> {
        let header = self.take(2).await?;
        let opcode = header[0] & 0x0f;
        let masked = header[1] & 0x80 != 0;
        let mut length = u64::from(header[1] & 0x7f);
        assert!(!masked, "a server frame is never masked");
        if length == 126 {
            let extended = self.take(2).await?;
            length = u64::from(u16::from_be_bytes([extended[0], extended[1]]));
        } else if length == 127 {
            let extended = self.take(8).await?;
            length = u64::from_be_bytes(extended.try_into().unwrap());
        }
        let payload = self.take(usize::try_from(length).unwrap()).await?;
        Some(match opcode {
            0x1 => ServerFrame::Text(String::from_utf8(payload).unwrap()),
            0x2 => ServerFrame::Binary,
            0x9 => ServerFrame::Ping(payload),
            0xa => ServerFrame::Pong,
            0x8 => {
                let code =
                    (payload.len() >= 2).then(|| u16::from_be_bytes([payload[0], payload[1]]));
                ServerFrame::Close(code)
            }
            other => panic!("unexpected opcode {other}"),
        })
    }

    async fn write_frame(&mut self, opcode: u8, payload: &[u8]) {
        let mask = [0x37u8, 0xfa, 0x21, 0x3d];
        let mut frame = vec![0x80 | opcode];
        let length = payload.len();
        if length < 126 {
            frame.push(0x80 | u8::try_from(length).unwrap());
        } else if let Ok(short) = u16::try_from(length) {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&short.to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&u64::try_from(length).unwrap().to_be_bytes());
        }
        frame.extend_from_slice(&mask);
        frame.extend(
            payload
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ mask[index % 4]),
        );
        self.stream.write_all(&frame).await.unwrap();
    }

    async fn send_text(&mut self, text: &str) {
        self.write_frame(0x1, text.as_bytes()).await;
    }

    async fn send_json(&mut self, value: &Value) {
        self.send_text(&value.to_string()).await;
    }

    async fn send_binary(&mut self, payload: &[u8]) {
        self.write_frame(0x2, payload).await;
    }

    async fn send_auth(&mut self, ticket: &str) {
        self.send_json(&json!({ "type": "auth", "ticket": ticket }))
            .await;
    }

    async fn send_close(&mut self, code: u16) {
        let mut payload = code.to_be_bytes().to_vec();
        payload.extend_from_slice(b"bye");
        self.write_frame(0x8, &payload).await;
    }

    async fn recv_text(&mut self, timeout: Duration) -> Option<String> {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, self.read_frame()).await {
                Err(_) | Ok(None) => return None,
                Ok(Some(ServerFrame::Text(text))) => return Some(text),
                Ok(Some(ServerFrame::Ping(payload))) => {
                    if self.auto_pong {
                        self.write_frame(0xa, &payload).await;
                    }
                }
                Ok(Some(ServerFrame::Close(_))) => return None,
                Ok(Some(_)) => {}
            }
        }
    }

    async fn recv_json(&mut self, timeout: Duration) -> Option<Value> {
        self.recv_text(timeout)
            .await
            .map(|text| serde_json::from_str(&text).expect("server frame is JSON"))
    }

    async fn recv_json_until(
        &mut self,
        timeout: Duration,
        mut matches: impl FnMut(&Value) -> bool,
    ) -> Value {
        loop {
            let frame = self
                .recv_json(timeout)
                .await
                .expect("a matching server frame");
            if matches(&frame) {
                return frame;
            }
        }
    }

    async fn auth(&mut self, ticket: &str) -> Value {
        self.send_auth(ticket).await;
        let ready = self
            .recv_json(Duration::from_secs(5))
            .await
            .expect("a ready frame after auth");
        assert_eq!(ready["type"], "ready", "{ready}");
        ready
    }

    async fn expect_close(&mut self, code: u16, timeout: Duration) -> Vec<String> {
        let deadline = tokio::time::Instant::now() + timeout;
        let mut texts = Vec::new();
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, self.read_frame()).await {
                Err(_) => panic!("no close frame within {timeout:?}; texts so far {texts:?}"),
                Ok(None) => {
                    panic!("the connection closed without a close frame; texts {texts:?}")
                }
                Ok(Some(ServerFrame::Text(text))) => texts.push(text),
                Ok(Some(ServerFrame::Ping(payload))) => {
                    if self.auto_pong {
                        self.write_frame(0xa, &payload).await;
                    }
                }
                Ok(Some(ServerFrame::Close(actual))) => {
                    assert_eq!(actual, Some(code), "close code; texts {texts:?}");
                    return texts;
                }
                Ok(Some(_)) => {}
            }
        }
    }

    async fn expect_no_text(&mut self, duration: Duration) {
        let deadline = tokio::time::Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, self.read_frame()).await {
                Err(_) | Ok(None) => return,
                Ok(Some(ServerFrame::Text(text))) => panic!("unexpected text frame: {text}"),
                Ok(Some(ServerFrame::Ping(payload))) => {
                    if self.auto_pong {
                        self.write_frame(0xa, &payload).await;
                    }
                }
                Ok(Some(ServerFrame::Close(code))) => {
                    panic!("unexpected close {code:?} while waiting for silence")
                }
                Ok(Some(_)) => {}
            }
        }
    }
}

fn default_limits() -> ChatLimits {
    ChatLimits {
        heartbeat: Duration::from_secs(25),
        lifetime: Duration::from_secs(270),
        ..ChatLimits::default()
    }
}

// ---------------------------------------------------------------------------------------------
// Negative cases
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_origin_allow_list_is_checked_before_the_upgrade(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;

    match WsClient::connect(h.addr, None).await {
        Upgrade::Refused { status, headers } => {
            assert_eq!(status, 403, "a missing Origin is refused");
            assert!(
                !headers
                    .to_ascii_lowercase()
                    .contains("sec-websocket-accept"),
                "a refused upgrade must not accept: {headers}"
            );
        }
        Upgrade::Accepted(_) => panic!("a missing Origin was upgraded"),
    }
    match WsClient::connect(h.addr, Some("http://evil.test")).await {
        Upgrade::Refused { status, .. } => assert_eq!(status, 403),
        Upgrade::Accepted(_) => panic!("an unlisted Origin was upgraded"),
    }
    // The listed origin upgrades with no query string and no ticket.
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    let _ = client.expect_close(4408, Duration::from_secs(7)).await;
}

#[sqlx::test]
async fn no_auth_frame_within_five_seconds_closes_4408(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    let started = std::time::Instant::now();
    let texts = client.expect_close(4408, Duration::from_secs(8)).await;
    assert!(texts.is_empty(), "{texts:?}");
    assert!(
        started.elapsed() >= Duration::from_secs(4),
        "the timeout is five seconds, not shorter"
    );
}

#[sqlx::test]
async fn a_bad_used_or_expired_ticket_closes_4401(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    // Unknown token.
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.send_auth(&"A".repeat(43)).await;
    client.expect_close(4401, Duration::from_secs(5)).await;

    // A valid ticket works once.
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut first = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    first.auth(&ticket).await;
    let mut second = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    second.send_auth(&ticket).await;
    second.expect_close(4401, Duration::from_secs(5)).await;

    // Expired: the same token, but the row's expiry is in the past.
    let (_cookie, expired) = fresh_ticket(&h, None).await;
    sqlx::query(
        "UPDATE app.chat_tickets SET expires_at = now() - interval '1 second'
          WHERE token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex')",
    )
    .bind(&expired)
    .execute(&pool)
    .await
    .unwrap();
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.send_auth(&expired).await;
    client.expect_close(4401, Duration::from_secs(5)).await;
}

#[sqlx::test]
async fn a_staff_ticket_of_a_removed_member_closes_4403(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let (org, _owner_token) = shop(&pool, &keys).await;
    let manager = insert_user(&pool, "sub-manager", "manager@ebaar.test", "Kofi Manager").await;
    add_member(&pool, org, manager, "manager").await;
    let manager_token = token_for(&keys, "sub-manager", "manager@ebaar.test", "Kofi Manager");
    let ticket = staff_ticket(&h, &manager_token, org).await;

    sqlx::query("DELETE FROM app.members WHERE org_id = $1 AND user_id = $2")
        .bind(org)
        .bind(manager)
        .execute(&pool)
        .await
        .unwrap();

    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.send_auth(&ticket).await;
    client.expect_close(4403, Duration::from_secs(5)).await;
}

#[sqlx::test]
async fn bad_frames_and_a_second_auth_close_4400(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    // A binary frame, a >4096-byte frame, an unknown type, a message write attempt and a second auth.
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client.send_binary(b"nope").await;
    let texts = client.expect_close(4400, Duration::from_secs(5)).await;
    assert!(
        texts.iter().any(|text| text.contains("bad_frame")),
        "{texts:?}"
    );

    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client.send_text(&"x".repeat(4_097)).await;
    client.expect_close(4400, Duration::from_secs(5)).await;

    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client.send_json(&json!({ "type": "nope" })).await;
    client.expect_close(4400, Duration::from_secs(5)).await;

    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client
        .send_json(&json!({
            "type": "message",
            "conversationId": Uuid::new_v4(),
            "message": { "body": "there is no write path over the socket" }
        }))
        .await;
    client.expect_close(4400, Duration::from_secs(5)).await;

    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client
        .send_json(&json!({ "type": "auth", "ticket": ticket }))
        .await;
    client.expect_close(4400, Duration::from_secs(5)).await;
}

#[sqlx::test]
async fn more_than_twenty_frames_in_ten_seconds_closes_4429(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;

    for _ in 0..21 {
        client.send_json(&json!({ "type": "ping" })).await;
    }
    let texts = client.expect_close(4429, Duration::from_secs(5)).await;
    assert!(
        texts.iter().any(|text| text.contains("rate_limited")),
        "{texts:?}"
    );
}

#[sqlx::test]
async fn a_visitor_never_receives_another_visitors_message(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    let cookie_a = cookie();
    let headers_a = visitor(&cookie_a, CLIENT);
    let ticket_a = visitor_ticket(&h, headers_a.clone()).await;
    let first = say(&h, headers_a.clone(), "A first message").await;
    let conversation_a = conversation_id(&first);

    let cookie_b = cookie();
    let headers_b = visitor(&cookie_b, CLIENT_B);
    let ticket_b = visitor_ticket(&h, headers_b.clone()).await;
    let first_b = say(&h, headers_b.clone(), "B first message").await;
    let _conversation_b = conversation_id(&first_b);

    let mut socket_a = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    socket_a.auth(&ticket_a).await;
    socket_a
        .send_json(&json!({ "type": "resume", "afterSeq": last_seq(&first) }))
        .await;
    let mut socket_b = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    socket_b.auth(&ticket_b).await;
    socket_b
        .send_json(&json!({ "type": "resume", "afterSeq": last_seq(&first_b) }))
        .await;

    let second = say(&h, headers_a, "Only A's browser may see this").await;
    assert_eq!(conversation_id(&second), conversation_a);
    let frame = socket_a
        .recv_json(Duration::from_secs(5))
        .await
        .expect("A receives its own new message");
    assert_eq!(frame["type"], "message", "{frame}");
    assert_eq!(frame["conversationId"], conversation_a.to_string());
    assert_eq!(frame["message"]["body"], "Only A's browser may see this");

    socket_b.expect_no_text(Duration::from_millis(600)).await;
}

#[sqlx::test]
async fn a_guest_linked_conversation_needs_that_guests_ticket(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    let guest_a = token_for(&keys, "sub-guest-a", "guest-a@ebaar.test", "Ama Guest");
    let guest_b = token_for(&keys, "sub-guest-b", "guest-b@ebaar.test", "Kofi Guest");
    let browser = cookie();
    let conversation = say(
        &h,
        signed(visitor(&browser, CLIENT), &guest_a),
        "Ama's private question",
    )
    .await;
    let conversation = conversation_id(&conversation);

    // No JWT: the anonymous ticket sees no conversation linked to a guest.
    let anonymous_ticket = visitor_ticket(&h, visitor(&browser, CLIENT)).await;
    let mut anonymous = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    anonymous.auth(&anonymous_ticket).await;
    anonymous
        .send_json(&json!({ "type": "resume", "afterSeq": 0 }))
        .await;

    // Guest B's JWT on guest A's browser: a different person, never A's conversation.
    let guest_b_ticket = visitor_ticket(&h, signed(visitor(&browser, CLIENT), &guest_b)).await;
    let mut other_guest = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    other_guest.auth(&guest_b_ticket).await;
    other_guest
        .send_json(&json!({ "type": "resume", "afterSeq": 0 }))
        .await;

    // The right guest's ticket is the only one that resumes the conversation.
    let guest_a_ticket = visitor_ticket(&h, signed(visitor(&browser, CLIENT), &guest_a)).await;
    let mut owner = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    owner.auth(&guest_a_ticket).await;
    owner
        .send_json(&json!({ "type": "resume", "afterSeq": 0 }))
        .await;
    let resumed = owner
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "message" && frame["message"]["body"] == "Ama's private question"
        })
        .await;
    assert_eq!(resumed["type"], "message", "{resumed}");
    assert_eq!(resumed["conversationId"], conversation.to_string());

    let reply = say(
        &h,
        signed(visitor(&browser, CLIENT), &guest_a),
        "Ama's second question",
    )
    .await;
    assert_eq!(conversation_id(&reply), conversation);
    let live = owner
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "message" && frame["message"]["body"] == "Ama's second question"
        })
        .await;
    assert_eq!(live["message"]["body"], "Ama's second question");

    anonymous.expect_no_text(Duration::from_millis(600)).await;
    other_guest.expect_no_text(Duration::from_millis(600)).await;
}

#[sqlx::test]
async fn a_staff_watch_of_another_orgs_conversation_is_not_found(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let (org, owner_token) = shop(&pool, &keys).await;
    let other_owner = insert_user(&pool, "sub-other", "other@ebaar.test", "Other Owner").await;
    let other = insert_other_org(&pool, other_owner, "Other Org").await;
    let other_visitor: Uuid = sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash)
         VALUES ($1, encode(sha256(convert_to($2, 'UTF8')), 'hex')) RETURNING id",
    )
    .bind(other)
    .bind("other-visitor-cookie")
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_conversation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, client_hash)
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(other)
    .bind(other_visitor)
    .bind(CLIENT)
    .fetch_one(&pool)
    .await
    .unwrap();

    let ticket = staff_ticket(&h, &owner_token, org).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    let ready = client.auth(&ticket).await;
    assert_eq!(ready["role"], "staff");
    client
        .send_json(&json!({
            "type": "watch",
            "conversationId": other_conversation,
            "afterSeq": 0
        }))
        .await;
    let error = client
        .recv_json(Duration::from_secs(5))
        .await
        .expect("an error frame");
    assert_eq!(error["type"], "error", "{error}");
    assert_eq!(error["code"], "not_found", "{error}");
    // The socket stays open for another watch.
    client.send_json(&json!({ "type": "ping" })).await;
    let pong = client
        .recv_json(Duration::from_secs(5))
        .await
        .expect("a pong");
    assert_eq!(pong["type"], "pong");
}

// ---------------------------------------------------------------------------------------------
// Protocol
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ready_resume_and_conversation_frames_follow_the_contract(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    let browser = cookie();
    let headers = visitor(&browser, CLIENT);
    let ticket = visitor_ticket(&h, headers.clone()).await;
    let first = say(&h, headers.clone(), "First question").await;
    let second = say(&h, headers, "Second question").await;
    let conversation = conversation_id(&first);
    assert_eq!(conversation_id(&second), conversation);

    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    let ready = client.auth(&ticket).await;
    assert_eq!(ready["role"], "visitor");
    assert_eq!(ready["heartbeatSeconds"], 25);
    assert_eq!(ready["maxLifetimeSeconds"], 270);

    // Resume with the first response's last seq: only the second message is missed.
    let after = last_seq(&first);
    client
        .send_json(&json!({ "type": "resume", "afterSeq": after }))
        .await;
    let resumed = client
        .recv_json(Duration::from_secs(5))
        .await
        .expect("the missed message");
    assert_eq!(resumed["type"], "message");
    assert_eq!(resumed["conversationId"], conversation.to_string());
    assert_eq!(resumed["message"]["seq"], after + 1);
    assert_eq!(resumed["message"]["body"], "Second question");

    // ping → pong.
    client.send_json(&json!({ "type": "ping" })).await;
    let pong = client
        .recv_json(Duration::from_secs(5))
        .await
        .expect("a pong");
    assert_eq!(pong["type"], "pong");

    // A conversation change arrives as a conversation frame without a `messages` key.
    let read = go(
        &h.http,
        Method::POST,
        "/chat/visitor/read",
        visitor(&browser, CLIENT),
        Some(json!({ "seq": after + 1 })),
    )
    .await;
    assert_eq!(read.status, StatusCode::NO_CONTENT, "{}", read.body);
    let frame = client
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "conversation"
        })
        .await;
    assert_eq!(frame["type"], "conversation", "{frame}");
    assert_eq!(frame["conversation"]["id"], conversation.to_string());
    assert_eq!(frame["conversation"]["status"], "open");
    assert_eq!(frame["conversation"]["lastSeq"], after + 1);
    assert!(
        frame["conversation"].get("messages").is_none(),
        "a visitor conversation frame carries no messages: {frame}"
    );
}

#[sqlx::test]
async fn a_staff_watch_delivers_messages_and_any_inbox_change(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let (org, owner_token) = shop(&pool, &keys).await;

    let browser = cookie();
    let headers = visitor(&browser, CLIENT);
    let sent = say(&h, headers.clone(), "A visitor question").await;
    let conversation = conversation_id(&sent);

    let ticket = staff_ticket(&h, &owner_token, org).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    let ready = client.auth(&ticket).await;
    assert_eq!(ready["role"], "staff");
    client
        .send_json(&json!({
            "type": "watch",
            "conversationId": conversation,
            "afterSeq": last_seq(&sent)
        }))
        .await;

    let reply = go(
        &h.http,
        Method::POST,
        &format!("/chat/conversations/{conversation}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "A staff answer" })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let message = client
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "message" && frame["message"]["body"] == "A staff answer"
        })
        .await;
    assert_eq!(message["type"], "message", "{message}");
    let summary = client
        .recv_json_until(Duration::from_secs(5), |frame| frame["type"] == "summary")
        .await;
    assert!(summary["waiting"].is_i64());

    // A new message in another conversation reaches the inbox as a summary (it is not watched).
    let other_browser = cookie();
    let other_headers = visitor(&other_browser, CLIENT_B);
    let other = say(&h, other_headers.clone(), "Another visitor").await;
    let other_conversation = conversation_id(&other);
    assert_ne!(other_conversation, conversation);
    let summary = client
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "summary" && frame["waiting"].as_i64() == Some(1)
        })
        .await;
    assert_eq!(summary["open"], 2);

    // A closed conversation arrives as a conversation frame plus a summary.
    let closed = go(
        &h.http,
        Method::POST,
        &format!("/chat/conversations/{conversation}/close"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.body);
    let changed = client
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "conversation"
        })
        .await;
    assert_eq!(changed["conversation"]["id"], conversation.to_string());
    assert_eq!(changed["conversation"]["status"], "closed");
    let summary = client
        .recv_json_until(Duration::from_secs(5), |frame| frame["type"] == "summary")
        .await;
    assert_eq!(summary["open"], 1);

    // unwatch stops message delivery; the summary keeps coming. Reopen writes a conversation
    // event, so reopen first and then send the reply without a watch.
    client.send_json(&json!({ "type": "unwatch" })).await;
    let reopened = go(
        &h.http,
        Method::POST,
        &format!("/chat/conversations/{conversation}/reopen"),
        staff(&owner_token, org),
        Some(json!({})),
    )
    .await;
    assert_eq!(reopened.status, StatusCode::OK, "{}", reopened.body);
    let _reopened_frame = client
        .recv_json_until(Duration::from_secs(5), |frame| {
            frame["type"] == "conversation"
        })
        .await;
    let _summary = client
        .recv_json_until(Duration::from_secs(5), |frame| frame["type"] == "summary")
        .await;
    let reply = go(
        &h.http,
        Method::POST,
        &format!("/chat/conversations/{conversation}/messages"),
        staff(&owner_token, org),
        Some(json!({ "clientId": Uuid::new_v4(), "body": "After unwatch" })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let summary = client
        .recv_json_until(Duration::from_secs(5), |frame| frame["type"] == "summary")
        .await;
    assert_eq!(summary["type"], "summary", "{summary}");
    client.expect_no_text(Duration::from_millis(400)).await;
}

#[sqlx::test]
async fn the_lifetime_closes_with_4000(pool: PgPool) {
    let keys = TestKeys::new();
    let limits = ChatLimits {
        lifetime: Duration::from_millis(300),
        ..default_limits()
    };
    let h = harness(&pool, &keys, limits, LONG_IDLE, None).await;
    shop(&pool, &keys).await;
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client.expect_close(4000, Duration::from_secs(3)).await;
}

#[sqlx::test]
async fn the_server_pings_and_closes_4000_without_a_pong(pool: PgPool) {
    let keys = TestKeys::new();
    let limits = ChatLimits {
        heartbeat: Duration::from_millis(80),
        pong_timeout: Duration::from_millis(200),
        lifetime: Duration::from_secs(10),
        ..default_limits()
    };
    let h = harness(&pool, &keys, limits, LONG_IDLE, None).await;
    shop(&pool, &keys).await;

    // A client that answers pings stays open past the pong timeout.
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut answered = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    answered.auth(&ticket).await;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(600);
    let mut answered_pings = 0;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(100), answered.read_frame()).await {
            Err(_) => {}
            Ok(None) => panic!("the answered socket closed"),
            Ok(Some(ServerFrame::Ping(payload))) => {
                answered_pings += 1;
                answered.write_frame(0xa, &payload).await;
            }
            Ok(Some(ServerFrame::Close(code))) => {
                panic!("the answered socket closed with {code:?}")
            }
            Ok(Some(_)) => {}
        }
    }
    assert!(answered_pings > 0, "the server never pinged");
    answered.send_json(&json!({ "type": "ping" })).await;
    let pong = answered
        .recv_json(Duration::from_secs(2))
        .await
        .expect("the answered socket is still open");
    assert_eq!(pong["type"], "pong");

    // A client that never answers is closed with 4000, after at least one Ping.
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut silent = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    silent.auto_pong = false;
    silent.auth(&ticket).await;
    let started = std::time::Instant::now();
    silent.expect_close(4000, Duration::from_secs(3)).await;
    assert!(started.elapsed() >= Duration::from_millis(150));
}

#[sqlx::test]
async fn the_timeout_layer_does_not_cut_an_open_socket(pool: PgPool) {
    let keys = TestKeys::new();
    // The socket lives 20 s (a shortened lifetime) and is held past the 15 s request timeout.
    let limits = ChatLimits {
        lifetime: Duration::from_secs(20),
        ..default_limits()
    };
    // The 15 s `TimeoutLayer` wraps the whole router exactly as `api::with_layers` composes it. The
    // superhost test crate cannot import `superhost-api` without a new dev-dependency (forbidden),
    // so the same layer, duration and position are applied here.
    let h = harness(
        &pool,
        &keys,
        limits,
        LONG_IDLE,
        Some(Duration::from_secs(15)),
    )
    .await;
    shop(&pool, &keys).await;
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    tokio::time::sleep(Duration::from_secs(16)).await;
    client.send_json(&json!({ "type": "ping" })).await;
    let pong = client
        .recv_json(Duration::from_secs(3))
        .await
        .expect("the socket is still open past the request timeout");
    assert_eq!(pong["type"], "pong");
}

// ---------------------------------------------------------------------------------------------
// Caps, fan-out and lifecycle
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_fourth_visitor_socket_closes_the_oldest(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    shop(&pool, &keys).await;
    let browser = cookie();
    let headers = visitor(&browser, CLIENT);

    let mut sockets = Vec::new();
    for _ in 0..3 {
        let ticket = visitor_ticket(&h, headers.clone()).await;
        let mut socket = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
        socket.auth(&ticket).await;
        sockets.push(socket);
    }
    let ticket = visitor_ticket(&h, headers).await;
    let mut fourth = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    fourth.auth(&ticket).await;
    sockets[0].expect_close(4000, Duration::from_secs(5)).await;
    fourth.send_json(&json!({ "type": "ping" })).await;
    let pong = fourth
        .recv_json(Duration::from_secs(5))
        .await
        .expect("the newest socket stays open");
    assert_eq!(pong["type"], "pong");
}

#[sqlx::test]
async fn the_sixth_staff_socket_closes_the_oldest(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let (org, owner_token) = shop(&pool, &keys).await;

    let mut sockets = Vec::new();
    for _ in 0..5 {
        let ticket = staff_ticket(&h, &owner_token, org).await;
        let mut socket = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
        socket.auth(&ticket).await;
        sockets.push(socket);
    }
    let ticket = staff_ticket(&h, &owner_token, org).await;
    let mut sixth = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    sixth.auth(&ticket).await;
    sockets[0].expect_close(4000, Duration::from_secs(5)).await;
    sixth.send_json(&json!({ "type": "ping" })).await;
    let pong = sixth
        .recv_json(Duration::from_secs(5))
        .await
        .expect("the newest socket stays open");
    assert_eq!(pong["type"], "pong");
}

#[sqlx::test]
async fn the_instance_refuses_an_upgrade_at_its_socket_cap(pool: PgPool) {
    let keys = TestKeys::new();
    let limits = ChatLimits {
        instance_sockets: 1,
        ..default_limits()
    };
    let h = harness(&pool, &keys, limits, LONG_IDLE, None).await;
    shop(&pool, &keys).await;
    let (_cookie, ticket) = fresh_ticket(&h, None).await;
    let mut first = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    first.auth(&ticket).await;
    assert_eq!(h.state.chat.socket_count(), 1);

    let (_cookie, refused_ticket) = fresh_ticket(&h, None).await;
    match WsClient::connect(h.addr, Some(ORIGIN)).await {
        Upgrade::Refused { status, .. } => assert_eq!(status, 503),
        Upgrade::Accepted(_) => panic!("the instance cap was ignored"),
    }
    // The refused upgrade never consumed the ticket: the first socket is still the only one.
    first.send_json(&json!({ "type": "ping" })).await;
    assert_eq!(
        first.recv_json(Duration::from_secs(2)).await.unwrap()["type"],
        "pong"
    );
    // The token was not used by the refused upgrade (the ticket is only read after the upgrade).
    let unused: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.chat_tickets
          WHERE token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex')
            AND used_at IS NULL",
    )
    .bind(&refused_ticket)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unused, 1, "a refused upgrade consumes no ticket");
}

#[sqlx::test]
async fn one_listener_starts_with_the_first_socket_and_stops_after_the_last(pool: PgPool) {
    let keys = TestKeys::new();
    let h = harness(
        &pool,
        &keys,
        default_limits(),
        Duration::from_millis(300),
        None,
    )
    .await;
    shop(&pool, &keys).await;
    assert!(
        !h.state.chat.listener_running(),
        "no listener before a socket"
    );

    let browser = cookie();
    let headers = visitor(&browser, CLIENT);
    let first_ticket = visitor_ticket(&h, headers.clone()).await;
    let mut first = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    first.auth(&first_ticket).await;
    assert!(
        h.state.chat.listener_running(),
        "the first authenticated socket starts the listener"
    );

    let second_ticket = visitor_ticket(&h, headers).await;
    let mut second = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    second.auth(&second_ticket).await;
    assert_eq!(h.state.chat.socket_count(), 2);
    assert!(
        h.state.chat.listener_running(),
        "two sockets still share one listener"
    );

    first.send_close(1000).await;
    second.send_close(1000).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while h.state.chat.listener_running() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the listener did not stop after the idle grace period"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[sqlx::test]
async fn a_lagging_receiver_is_closed_with_4000(pool: PgPool) {
    let keys = TestKeys::new();
    let mut state = state_for(&pool, &keys, default_limits(), LONG_IDLE);
    // A one-event buffer: 100 notifications while one event is being handled overflow it.
    state.chat = Arc::new(ChatHub::with_capacity(
        Some(unpooled_url(&pool)),
        LONG_IDLE,
        1,
    ));
    let h = serve(state, None).await;
    let (org, owner_token) = shop(&pool, &keys).await;

    let ticket = staff_ticket(&h, &owner_token, org).await;
    let mut client = WsClient::connect_ok(h.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;

    let conversation = Uuid::new_v4();
    for seq in 1..=100 {
        let payload = json!({ "o": org, "c": conversation, "s": seq, "k": "message" }).to_string();
        sqlx::query("SELECT pg_notify('chat_events', $1)")
            .bind(payload)
            .execute(&pool)
            .await
            .unwrap();
    }
    client.expect_close(4000, Duration::from_secs(5)).await;
}

#[sqlx::test]
async fn two_instances_on_one_database_deliver_a_message_written_through_the_other(pool: PgPool) {
    let keys = TestKeys::new();
    // Two AppStates, each with its own hub and listener: two API instances.
    let one = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let two = harness(&pool, &keys, default_limits(), LONG_IDLE, None).await;
    let (_org, _owner_token) = shop(&pool, &keys).await;

    let browser = cookie();
    let headers = visitor(&browser, CLIENT);
    let ticket = visitor_ticket(&one, headers.clone()).await;
    let first = say(&one, headers.clone(), "Written on instance one").await;
    let conversation = conversation_id(&first);
    let after = last_seq(&first);

    // The socket lives on instance two; the writes go through instance one.
    let mut client = WsClient::connect_ok(two.addr, Some(ORIGIN)).await;
    client.auth(&ticket).await;
    client
        .send_json(&json!({ "type": "resume", "afterSeq": after }))
        .await;

    let second = say(&one, headers, "Delivered across instances").await;
    assert_eq!(conversation_id(&second), conversation);
    let frame = client
        .recv_json(Duration::from_secs(5))
        .await
        .expect("the other instance's listener fans the message out");
    assert_eq!(frame["type"], "message", "{frame}");
    assert_eq!(frame["message"]["body"], "Delivered across instances");
    assert_eq!(frame["conversationId"], conversation.to_string());
}
