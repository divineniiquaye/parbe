pub mod error;
pub mod logging;
pub mod rate_limit;
pub mod request_log;
pub mod settings;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderName, Method, Request, StatusCode, header},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use parbe::rate_limit::Limiter;
use parbe::state::AppState;
use rate_limit::{Gate, enforce};
use serde_json::{Value, json};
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
    let state = state.with_org_limit(&settings.rate_limit);
    // The limits cover the API routes only. `/health` stays open so the platform can probe the instance.
    let gate = Gate {
        limiter: Arc::new(Limiter::new(settings.rate_limit.clone())),
        state: state.clone(),
    };
    let api = parbe::router().layer(from_fn_with_state(gate, enforce));
    let app = Router::new()
        .route(
            "/health",
            get(move |state: State<AppState>| health(state, commit.clone())),
        )
        .nest("/v1", api)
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
        // DEBUG filter would log secrets carried in the query; the span never records it.
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &Request<Body>| tracing::debug_span!("request", method = %request.method()),
        ))
        // Outermost, so the id reaches every response, including panics and timeouts.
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
        Some(pool) => tokio::time::timeout(HEALTH_DB_TIMEOUT, parbe::db::ping(pool))
            .await
            .unwrap_or(false),
        None => false,
    };
    Json(json!({
        "status": "ok",
        "service": "parbe-api",
        "env": state.app_env,
        "version": env!("CARGO_PKG_VERSION"),
        // The deployed commit (`VERCEL_GIT_COMMIT_SHA`), or null when the platform does not set it.
        "commit": commit,
        "db": if db_ok { "ok" } else { "unavailable" },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_reports_the_database_as_unavailable_without_one() {
        let Json(body) = health(State(AppState::new(None, None)), None).await;

        assert_eq!(body["status"], "ok");
        assert_eq!(body["db"], "unavailable");
        assert!(body["commit"].is_null());
    }
}
