// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use superhost::state::AppState;
use superhost_api::{Settings, build_app, with_layers};
use tower::ServiceExt;

async fn read_json(response: axum::response::Response) -> serde_json::Value {
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    serde_json::from_slice(&body).expect("body is JSON")
}

#[tokio::test]
async fn unknown_route_returns_404_envelope() {
    let app = build_app(AppState::new(None, None), &Settings::from_lookup(|_| None));
    let response = app
        .oneshot(
            Request::get("/v1/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let json = read_json(response).await;
    assert_eq!(json["error"]["code"], "NOT_FOUND");
    assert!(json["error"]["message"].is_string());
}

#[tokio::test]
async fn panic_returns_generic_500_envelope_without_payload() {
    async fn boom() -> &'static str {
        panic!("secret internal detail that must not leak");
    }
    let settings = Settings::from_lookup(|_| None);
    let app = with_layers(Router::new().route("/boom", get(boom)), &settings);
    let response = app
        .oneshot(Request::get("/boom").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("application/json")
    );
    let request_id = response.headers()[superhost_api::request_log::REQUEST_ID]
        .to_str()
        .unwrap()
        .to_owned();
    let json = read_json(response).await;
    assert_eq!(json["error"]["code"], "INTERNAL_ERROR");
    assert_eq!(json["error"]["message"], "Something went wrong.");
    // Every error envelope names its request id in details (api.md §0.3); nothing else
    // from the panic may appear in the body.
    assert_eq!(
        json["error"]["details"],
        serde_json::json!({ "requestId": request_id })
    );
    assert!(!json.to_string().contains("secret internal detail"));
}
