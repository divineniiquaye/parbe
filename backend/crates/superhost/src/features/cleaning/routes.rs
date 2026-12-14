use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use serde_json::Value;
use uuid::Uuid;

use super::dto::{CleaningTaskView, ItemPatch, StatusInput, TaskCreate, TaskPatch, TaskQuery};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/cleaning-tasks", get(list).post(create))
        .route("/cleaning-tasks/{id}", get(get_one).patch(patch_one))
        .route("/cleaning-tasks/{id}/status", post(set_status))
        .route("/cleaning-tasks/{id}/items/{item_id}", patch(set_item))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<TaskQuery>,
) -> Result<Json<Value>, AppError> {
    let page = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(
        serde_json::to_value(page).map_err(|e| AppError::internal(e.to_string()))?,
    ))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<TaskCreate>,
) -> Result<(StatusCode, Json<CleaningTaskView>), AppError> {
    let view = service::create_adhoc(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<CleaningTaskView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<TaskPatch>,
) -> Result<Json<CleaningTaskView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn set_status(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<StatusInput>,
) -> Result<Json<CleaningTaskView>, AppError> {
    Ok(Json(
        service::set_status(state.pool()?, &actor, id, input).await?,
    ))
}

async fn set_item(
    State(state): State<AppState>,
    actor: Actor,
    Path((id, item_id)): Path<(Uuid, Uuid)>,
    ApiJson(input): ApiJson<ItemPatch>,
) -> Result<Json<CleaningTaskView>, AppError> {
    Ok(Json(
        service::set_item(state.pool()?, &actor, id, item_id, input.done).await?,
    ))
}
