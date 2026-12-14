use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{BlockInput, BlockQuery};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/blocks", get(list).post(create))
        .route("/blocks/{id}", delete(remove))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<BlockQuery>,
) -> Result<Json<Value>, AppError> {
    let data = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(json!({ "data": data, "nextCursor": null })))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<BlockInput>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(view).map_err(|e| AppError::internal(e.to_string()))?),
    ))
}

async fn remove(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    service::delete(state.pool()?, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
