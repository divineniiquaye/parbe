// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use serde_json::Value;
use superhost::request_context::RequestId;
use superhost::state::AppState;
use superhost_api::{Settings, build_app};
use tower::ServiceExt;

const CALLER_ID: &str = "3f0e7c52-9a1b-4c8e-8f2a-6b7d9e1c4a50";
const SECRET_BEARER: &str = "SECRET-BEARER-TOKEN-7731";
const SECRET_COOKIE: &str = "SECRET-SESSION-COOKIE-9042";
const SECRET_QUERY: &str = "SECRET-EXPORT-TOKEN-5518";

fn app() -> Router {
    build_app(AppState::new(None, None), &Settings::from_lookup(|_| None))
}

async fn send(request: Request<Body>) -> Response {
    app().oneshot(request).await.unwrap()
}

fn header_text(response: &Response, name: &str) -> String {
    response.headers()[name].to_str().unwrap().to_owned()
}

#[tokio::test]
async fn every_response_carries_a_uuid_v4_request_id() {
    let response = send(Request::get("/health").body(Body::empty()).unwrap()).await;

    let id = header_text(&response, "x-request-id");
    assert!(RequestId::from_header(&id).is_some(), "not a UUID v4: {id}");
}

#[tokio::test]
async fn a_caller_uuid_v4_is_kept_and_any_other_value_is_replaced() {
    let kept = send(
        Request::get("/health")
            .header("x-request-id", CALLER_ID)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(header_text(&kept, "x-request-id"), CALLER_ID);

    for junk in ["abc123", "c232ab00-9414-11ec-b3c8-9e6bdeced846"] {
        let replaced = send(
            Request::get("/health")
                .header("x-request-id", junk)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let id = header_text(&replaced, "x-request-id");
        assert_ne!(id, junk, "a non-v4 caller id must not be echoed");
        assert!(RequestId::from_header(&id).is_some(), "{id}");
    }
}

#[tokio::test]
async fn an_error_envelope_names_the_request_id_in_details() {
    let response = send(
        Request::get("/v1/properties")
            .header("x-request-id", CALLER_ID)
            .body(Body::empty())
            .unwrap(),
    )
    .await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(header_text(&response, "x-request-id"), CALLER_ID);
    let content_type = header_text(&response, "content-type");
    assert!(
        content_type.starts_with("application/json"),
        "{content_type}"
    );

    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "UNAUTHENTICATED");
    assert_eq!(json["error"]["details"]["requestId"], CALLER_ID);
}

#[tokio::test]
async fn a_success_body_is_not_rewritten() {
    let response = send(Request::get("/health").body(Body::empty()).unwrap()).await;
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert!(json.get("error").is_none());
    assert!(!json.to_string().contains("requestId"), "{json}");
}

#[tokio::test]
async fn health_reports_the_version_and_a_null_commit_when_the_platform_sets_none() {
    let response = send(Request::get("/health").body(Body::empty()).unwrap()).await;
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    assert!(json["commit"].is_null(), "{json}");
}

#[tokio::test]
async fn health_reports_the_commit_the_platform_sets() {
    let commit = "0f8db485106d8d066d4e98aa31f0e6a90bb063b5";
    let settings = Settings::from_lookup(|k| (k == "VERCEL_GIT_COMMIT_SHA").then(|| commit.into()));
    let app = build_app(AppState::new(None, None), &settings);

    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["commit"], commit);
}

/// A writer the test can read back: the JSON log lines of one request.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// The access-log events of the given capture, as parsed JSON `fields` objects.
fn access_log_events(capture: &Capture) -> Vec<Value> {
    capture
        .text()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|event| event["fields"]["message"] == "request")
        .map(|event| event["fields"].clone())
        .collect()
}

#[tokio::test]
async fn the_access_log_has_one_line_with_the_route_template_and_no_secrets() {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer({
            let capture = capture.clone();
            move || capture.clone()
        })
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let request = Request::get(format!("/health?export={SECRET_QUERY}"))
        .header("x-request-id", CALLER_ID)
        .header(header::AUTHORIZATION, format!("Bearer {SECRET_BEARER}"))
        .header(header::COOKIE, format!("session={SECRET_COOKIE}"))
        .body(Body::empty())
        .unwrap();
    let response = send(request).await;
    assert_eq!(response.status(), StatusCode::OK);

    let events = access_log_events(&capture);
    assert_eq!(
        events.len(),
        1,
        "one access line per request: {}",
        capture.text()
    );
    let event = &events[0];
    assert_eq!(event["requestId"], CALLER_ID);
    assert_eq!(event["method"], "GET");
    assert_eq!(event["route"], "/health");
    assert_eq!(event["status"], 200);
    assert!(event["latencyMs"].is_u64(), "{event}");
    assert!(
        event.get("orgId").is_none(),
        "no org without a membership: {event}"
    );

    let text = capture.text();
    for secret in [
        SECRET_BEARER,
        SECRET_COOKIE,
        SECRET_QUERY,
        "export=",
        "session=",
    ] {
        assert!(
            !text.contains(secret),
            "the log must not contain {secret}: {text}"
        );
    }
}

#[tokio::test]
async fn an_unmatched_route_is_logged_without_its_raw_path() {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer({
            let capture = capture.clone();
            move || capture.clone()
        })
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let response = send(
        Request::get(format!("/v1/guest/export/{SECRET_QUERY}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(response.status().is_client_error());

    let events = access_log_events(&capture);
    assert_eq!(events.len(), 1, "{}", capture.text());
    assert_eq!(events[0]["route"], "unmatched");
    assert!(!capture.text().contains(SECRET_QUERY), "{}", capture.text());
}

/// Starts a JSON log capture at `level` for this thread. Keep the guard alive for the whole test.
fn capture_logs(level: tracing::Level) -> (Capture, tracing::subscriber::DefaultGuard) {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(level)
        .with_writer({
            let capture = capture.clone();
            move || capture.clone()
        })
        .finish();
    (capture, tracing::subscriber::set_default(subscriber))
}

#[tokio::test]
async fn a_debug_log_never_carries_the_query_string() {
    // The TraceLayer span used to record the full URI; at DEBUG that put export tokens in the log.
    let (capture, _guard) = capture_logs(tracing::Level::DEBUG);

    let response = send(
        Request::get(format!("/health?export={SECRET_QUERY}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    assert!(!capture.text().contains(SECRET_QUERY), "{}", capture.text());
}

#[tokio::test]
async fn a_nested_route_is_logged_by_its_template_not_its_raw_id() {
    let (capture, _guard) = capture_logs(tracing::Level::INFO);
    const RESERVATION: &str = "9c2b6e1a-4f7d-4e8a-9b3c-5d2f1a0e7c89";

    let response = send(
        Request::get(format!("/v1/reservations/{RESERVATION}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let events = access_log_events(&capture);
    assert_eq!(events.len(), 1, "{}", capture.text());
    assert_eq!(events[0]["route"], "/v1/reservations/{id}");
    assert!(!capture.text().contains(RESERVATION), "{}", capture.text());
}
