// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use superhost::state::AppState;
use superhost_api::{Settings, build_app};
use tower::ServiceExt;

#[tokio::test]
async fn health_returns_ok_json_without_a_database() {
    let app = build_app(AppState::new(None, None), &Settings::from_lookup(|_| None));
    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response.headers()[header::CONTENT_TYPE].to_str().unwrap();
    assert!(content_type.starts_with("application/json"));

    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["service"], "superhost-api");
    assert_eq!(json["db"], "unavailable");
}
