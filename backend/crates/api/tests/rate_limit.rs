//! The rate limit through the real router: `/v1` refuses a client over its limit, `/health` is never limited,
//! and each client is counted on its own. A request with a verified token is counted against its person instead
//! of its address. These tests need no database: the handlers the requests reach fail after the count is taken.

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
use parbe::auth::{AuthError, BoxFuture, TokenVerifier, VerifiedToken};
use parbe::state::AppState;
use parbe_api::rate_limit::RateLimitConfig;
use parbe_api::{Settings, build_app};
use std::sync::Arc;
use tower::ServiceExt;

fn app(requests: u32) -> Router {
    app_with_verifier(requests, None)
}

fn app_with_verifier(requests: u32, verifier: Option<Arc<dyn TokenVerifier>>) -> Router {
    let mut settings = Settings::from_lookup(|_| None);
    settings.rate_limit = RateLimitConfig {
        requests,
        org_requests: 0,
        window: Duration::from_secs(60),
        trust_proxy: false,
    };
    build_app(AppState::new(None, verifier), &settings)
}

/// Accepts `token-<subject>` and nothing else, so each test chooses who is signed in.
struct Tokens;

impl TokenVerifier for Tokens {
    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<VerifiedToken, AuthError>> {
        let verified = token
            .strip_prefix("token-")
            .map(|subject| VerifiedToken {
                sub: subject.to_owned(),
                email: format!("{subject}@example.test"),
                name: subject.to_owned(),
                email_verified: true,
            })
            .ok_or(AuthError::Rejected);
        Box::pin(async move { verified })
    }
}

fn signed_in(peer: &str, subject: &str) -> Request<Body> {
    let mut request = request("/v1/me", peer);
    request.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer token-{subject}").parse().expect("header"),
    );
    request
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
async fn a_person_keeps_one_allowance_wherever_they_connect_from() {
    let app = app_with_verifier(2, Some(Arc::new(Tokens)));
    for peer in ["198.51.100.10:4000", "198.51.100.10:4001"] {
        let response = app
            .clone()
            .oneshot(signed_in(peer, "alice"))
            .await
            .expect("response");
        // The handler fails without a database; the point is that the request was counted and admitted.
        assert_ne!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    let refused = app
        .oneshot(signed_in("198.51.100.99:4000", "alice"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(refused.headers().contains_key(header::RETRY_AFTER));
}

#[tokio::test]
async fn people_behind_one_address_do_not_share_an_allowance() {
    // A server that calls the API for many people shows one address; each person still has their own limit.
    let app = app_with_verifier(2, Some(Arc::new(Tokens)));
    for subject in ["alice", "alice", "bob", "bob"] {
        let response = app
            .clone()
            .oneshot(signed_in("198.51.100.10:4000", subject))
            .await
            .expect("response");
        assert_ne!(
            response.status(),
            StatusCode::TOO_MANY_REQUESTS,
            "{subject}"
        );
    }

    let refused = app
        .oneshot(signed_in("198.51.100.10:4000", "alice"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_token_that_does_not_verify_is_counted_against_its_address() {
    // Otherwise a flood of invalid tokens would skip the limit entirely.
    let app = app_with_verifier(1, Some(Arc::new(Tokens)));
    let forged = |peer: &str| {
        let mut request = request("/v1/me", peer);
        request.headers_mut().insert(
            header::AUTHORIZATION,
            "Bearer forged".parse().expect("header"),
        );
        request
    };

    let first = app
        .clone()
        .oneshot(forged("198.51.100.10:4000"))
        .await
        .expect("response");
    assert_eq!(first.status(), StatusCode::UNAUTHORIZED);

    let refused = app
        .clone()
        .oneshot(forged("198.51.100.10:4001"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);

    // A verified person from the same address is counted against the person, not that address.
    let signed = app
        .oneshot(signed_in("198.51.100.10:4002", "carol"))
        .await
        .expect("response");
    assert_ne!(signed.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn without_a_verifier_every_token_counts_against_its_address() {
    let app = app_with_verifier(1, None);
    let first = app
        .clone()
        .oneshot(signed_in("198.51.100.10:4000", "alice"))
        .await
        .expect("response");
    assert_eq!(first.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let refused = app
        .oneshot(signed_in("198.51.100.10:4001", "bob"))
        .await
        .expect("response");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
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
