// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use superhost::state::AppState;
use superhost_api::{Settings, build_app};
use tower::ServiceExt;

const TOKEN: &str = "internal-token-for-api-tests-0123456789";

async fn call(
    state: AppState,
    method: Method,
    uri: &str,
    auth: Option<String>,
) -> (StatusCode, Value) {
    let app = build_app(state, &Settings::from_lookup(|_| None));
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(value) = auth {
        builder = builder.header(header::AUTHORIZATION, value);
    }
    let body = json!({ "channel": "email", "to": "guest@example.com", "code": "102028", "purpose": "sign-in" });
    let request = builder
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn internal_otp_is_mounted_outside_v1_and_needs_the_token() {
    let state = AppState::new(None, None).with_internal_token(Some(TOKEN));

    let (status, body) = call(state.clone(), Method::POST, "/internal/otp", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");

    let (status, body) = call(
        state.clone(),
        Method::POST,
        "/internal/otp",
        Some(format!("Bearer {TOKEN}")),
    )
    .await;
    assert_ne!(
        status,
        StatusCode::UNAUTHORIZED,
        "the right token gets past the gate"
    );
    assert_eq!(
        body["error"]["code"], "INTERNAL_ERROR",
        "no database here, so the handler fails closed"
    );

    let (status, _) = call(
        state,
        Method::POST,
        "/v1/internal/otp",
        Some(format!("Bearer {TOKEN}")),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the internal route is not under /v1"
    );
}

#[tokio::test]
async fn a_too_short_token_refuses_every_internal_call_even_when_presented() {
    let short = "s".repeat(31);
    let state = AppState::new(None, None).with_internal_token(Some(&short));

    let (status, body) = call(
        state,
        Method::POST,
        "/internal/otp",
        Some(format!("Bearer {short}")),
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
}

#[tokio::test]
async fn health_says_too_short_and_never_echoes_the_token() {
    let short = "h".repeat(31);
    let state = AppState::new(None, None).with_internal_token(Some(&short));
    let app = build_app(state, &Settings::from_lookup(|_| None));

    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let json: Value = serde_json::from_str(&text).unwrap();

    assert_eq!(json["internalToken"], "too_short");
    assert!(!text.contains(&short), "{text}");
}
