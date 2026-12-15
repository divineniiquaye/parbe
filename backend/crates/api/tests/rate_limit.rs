//! The rate limit through the real router: `/v1` refuses a client over its limit, `/health` is never limited,
//! and each client is counted on its own.

// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::time::Duration;

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use parbe::state::AppState;
use parbe_api::rate_limit::RateLimitConfig;
use parbe_api::{Settings, build_app};
use tower::ServiceExt;

fn app(requests: u32) -> Router {
    let mut settings = Settings::from_lookup(|_| None);
    settings.rate_limit = RateLimitConfig {
        requests,
        window: Duration::from_secs(60),
        trust_proxy: false,
    };
    build_app(AppState::new(None, None), &settings)
}

fn request(path: &str, peer: &str) -> Request<Body> {
    let mut request = Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request");
    let addr: SocketAddr = peer.parse().expect("socket address");
    request.extensions_mut().insert(ConnectInfo(addr));
    request
}

#[tokio::test]
async fn a_client_over_the_limit_gets_429_with_the_envelope_and_retry_after() {
    let app = app(2);

    // Without a token the route answers 401; those requests still count toward the limit.
    for _ in 0..2 {
        let response = app
            .clone()
            .oneshot(request("/v1/me", "198.51.100.10:4000"))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    let refused = app
        .oneshot(request("/v1/me", "198.51.100.10:4000"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(refused.headers().contains_key(header::RETRY_AFTER));

    let body = axum::body::to_bytes(refused.into_body(), 4096)
        .await
        .expect("body");
    let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(json["error"]["code"], "RATE_LIMITED");
}

#[tokio::test]
async fn another_client_keeps_its_own_allowance() {
    let app = app(1);
    let first = app
        .clone()
        .oneshot(request("/v1/me", "198.51.100.10:4000"))
        .await
        .expect("response");
    assert_eq!(first.status(), StatusCode::UNAUTHORIZED);

    let refused = app
        .clone()
        .oneshot(request("/v1/me", "198.51.100.10:4001"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);

    let other = app
        .oneshot(request("/v1/me", "198.51.100.11:4000"))
        .await
        .expect("response");
    assert_eq!(other.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn health_is_never_limited() {
    let app = app(1);
    for _ in 0..5 {
        let response = app
            .clone()
            .oneshot(request("/health", "198.51.100.10:4000"))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
    }
}

#[tokio::test]
async fn zero_requests_turns_the_limit_off() {
    let app = app(0);
    for _ in 0..5 {
        let response = app
            .clone()
            .oneshot(request("/v1/me", "198.51.100.10:4000"))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
