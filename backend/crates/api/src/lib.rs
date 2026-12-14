pub mod error;
pub mod logging;
pub mod request_log;
pub mod settings;

use std::time::Duration;

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderName, Method, Request, StatusCode, header},
    middleware::from_fn,
    routing::get,
};
use serde_json::{Value, json};
use superhost::state::AppState;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowOrigin, CorsLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

pub use settings::Settings;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
pub const HEALTH_DB_TIMEOUT: Duration = Duration::from_secs(1);

pub fn build_app(state: AppState, settings: &Settings) -> Router {
    let commit = settings.commit.clone();
    let app = Router::new()
        .route(
            "/health",
            get(move |state: State<AppState>| health(state, commit.clone())),
        )
        .nest("/v1", superhost::router())
        .nest("/internal", superhost::internal::router())
        .with_state(state);
    with_layers(app, settings)
}

pub fn with_layers(router: Router, settings: &Settings) -> Router {
    let router = router
        .layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(from_fn(error::normalize_errors));
    let router = match cors_layer(settings) {
        Some(cors) => router.layer(cors),
        None => router,
    };
    router
        .layer(CatchPanicLayer::custom(error::panic_response))
        // The span names the method only. The default span records the URI, query string included, at DEBUG, so a
        // DEBUG filter would log export and review tokens; api.md §0.3 promises they are never logged.
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &Request<Body>| tracing::debug_span!("request", method = %request.method()),
        ))
        // Outermost, so the id reaches every response, including panics and timeouts (OP-01).
        .layer(from_fn(request_log::track))
}

fn cors_layer(settings: &Settings) -> Option<CorsLayer> {
    if settings.cors_origins.is_empty() {
        return None;
    }
    let origins: Vec<_> = settings
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    Some(
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::PUT,
                Method::DELETE,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                HeaderName::from_static("x-org-id"),
            ]),
    )
}

async fn health(State(state): State<AppState>, commit: Option<String>) -> Json<Value> {
    let db_ok = match &state.db {
        Some(pool) => tokio::time::timeout(HEALTH_DB_TIMEOUT, superhost::db::ping(pool))
            .await
            .unwrap_or(false),
        None => false,
    };
    Json(json!({
        "status": "ok",
        "service": "superhost-api",
        // The same fail-closed value the notification code uses (`superhost::config::app_env_or_production`).
        "env": state.app_env,
        "version": env!("CARGO_PKG_VERSION"),
        // The deployed commit (`VERCEL_GIT_COMMIT_SHA`), or null when the platform does not set it.
        "commit": commit,
        "db": if db_ok { "ok" } else { "unavailable" },
        // Presence only, plus the key check (`providers.md` §0): never the key or the token.
        "encryption": if state.providers.key().is_some() { "configured" } else { "missing" },
        "encryptionKeyCheck": state.providers.key_check(),
        // `configured`, `too_short` (under 32 characters: every /internal call is refused) or `missing`.
        "internalToken": superhost::internal::token_state(state.internal_token.as_ref()).label(),
        // `api.md` §26: `configured` or `missing` (presence and a length of at least 32), never the value.
        "cron": superhost::internal::token_state(state.cron_secret.as_ref()).configured_or_missing(),
        "webServiceToken":
            superhost::internal::token_state(state.web_service_token.as_ref()).configured_or_missing(),
        // `configured` when CHAT_SOCKET_URL is set, else `polling` (`api.md` §26).
        "chatSocket": if state.chat_socket_url.is_some() { "configured" } else { "polling" },
    }))
}

#[cfg(test)]
mod tests {
    use superhost::crypto::EncryptionKey;

    use super::*;

    #[tokio::test]
    async fn health_reports_key_presence_and_the_key_check_never_the_key() {
        let key = EncryptionKey::from_bytes([0x42; 32]);
        let expected = key.key_check().expect("key check");
        let state = AppState::new(None, None).with_encryption_key(Some(key));

        let Json(body) = health(State(state), None).await;

        assert_eq!(body["encryption"], "configured");
        assert_eq!(body["encryptionKeyCheck"], expected.as_str());
        assert_eq!(body["internalToken"], "missing");
        assert_eq!(expected.len(), 32);
    }

    #[tokio::test]
    async fn health_reports_the_internal_token_by_length_never_by_value() {
        let short = "s3cret-but-only-31-chars-long!!";
        assert_eq!(short.len(), 31);
        let state = AppState::new(None, None).with_internal_token(Some(short));

        let Json(body) = health(State(state), None).await;

        assert_eq!(body["internalToken"], "too_short");
        assert!(!body.to_string().contains(short), "{body}");

        let long = "x".repeat(32);
        let state = AppState::new(None, None).with_internal_token(Some(&long));
        let Json(body) = health(State(state), None).await;
        assert_eq!(body["internalToken"], "configured");
        assert!(!body.to_string().contains(&long), "{body}");

        let Json(body) = health(State(AppState::new(None, None)), None).await;
        assert_eq!(body["internalToken"], "missing");
    }

    #[tokio::test]
    async fn health_reports_a_missing_key_as_missing() {
        let Json(body) = health(State(AppState::new(None, None)), None).await;

        assert_eq!(body["encryption"], "missing");
        assert!(body["encryptionKeyCheck"].is_null());
    }

    #[tokio::test]
    async fn health_reports_the_scheduler_tokens_and_the_socket_by_presence() {
        let Json(body) = health(State(AppState::new(None, None)), None).await;
        assert_eq!(body["cron"], "missing");
        assert_eq!(body["webServiceToken"], "missing");
        assert_eq!(body["chatSocket"], "polling");

        let cron = "c".repeat(32);
        let web = "w".repeat(32);
        let state = AppState::new(None, None)
            .with_cron_secret(Some(&cron))
            .with_web_service_token(Some(&web))
            .with_chat_socket_url(Some("wss://api.ebaarhomes.test/v1/chat/socket"));
        let Json(body) = health(State(state), None).await;
        assert_eq!(body["cron"], "configured");
        assert_eq!(body["webServiceToken"], "configured");
        assert_eq!(body["chatSocket"], "configured");
        assert!(!body.to_string().contains(&cron), "{body}");
        assert!(!body.to_string().contains(&web), "{body}");

        // Set but shorter than 32 characters: `missing`, never `configured` and never the value.
        let short = "s".repeat(31);
        let state = AppState::new(None, None)
            .with_cron_secret(Some(&short))
            .with_web_service_token(Some(&short));
        let Json(body) = health(State(state), None).await;
        assert_eq!(body["cron"], "missing");
        assert_eq!(body["webServiceToken"], "missing");
        assert!(!body.to_string().contains(&short), "{body}");
    }
}
