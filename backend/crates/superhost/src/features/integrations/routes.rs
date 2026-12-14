use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

use super::dto::{ProviderSettingView, TestResult};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/integrations", get(list))
        .route(
            "/integrations/{provider}",
            axum::routing::put(upsert).delete(remove),
        )
        .route("/integrations/{provider}/test", post(test))
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, AppError> {
    let data = service::list(state.pool()?, &state.providers, &actor).await?;
    Ok(Json(json!({ "data": data })))
}

async fn upsert(
    State(state): State<AppState>,
    actor: Actor,
    Path(provider): Path<String>,
    body: Bytes,
) -> Result<Json<ProviderSettingView>, AppError> {
    let view = service::upsert(state.pool()?, &state.providers, &actor, &provider, &body).await?;
    Ok(Json(view))
}

async fn remove(
    State(state): State<AppState>,
    actor: Actor,
    Path(provider): Path<String>,
) -> Result<StatusCode, AppError> {
    service::disable(state.pool()?, &state.providers, &actor, &provider).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn test(
    State(state): State<AppState>,
    actor: Actor,
    Path(provider): Path<String>,
    body: Bytes,
) -> Result<Response, AppError> {
    let outcome = service::test(&state, &actor, &provider, &body).await;
    match outcome {
        Ok(result) => Ok(Json::<TestResult>(result).into_response()),
        Err(AppError::Api(err)) => {
            let retry_after = err
                .details
                .as_ref()
                .and_then(|details| details.get("retryAfterSeconds"))
                .and_then(Value::as_i64);
            let mut response = AppError::Api(err).into_response();
            if let Some(seconds) = retry_after
                && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
            {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
            Ok(response)
        }
        Err(other) => Err(other),
    }
}
