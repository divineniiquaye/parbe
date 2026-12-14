use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{ChecklistInput, ChecklistItemView, ListQuery, PropertyInput, PropertyView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/properties", get(list).post(create))
        .route(
            "/properties/{id}",
            get(get_one).patch(patch_one).delete(archive),
        )
        .route(
            "/properties/{id}/checklist",
            get(get_checklist).put(put_checklist),
        )
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let data = service::list(
        state.pool()?,
        &actor,
        query.include_archived.unwrap_or(false),
    )
    .await?;
    Ok(Json(json!({ "data": data, "nextCursor": null })))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<PropertyInput>,
) -> Result<(StatusCode, Json<PropertyView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<PropertyView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<PropertyInput>,
) -> Result<Json<PropertyView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn archive(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    service::archive(state.pool()?, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_checklist(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let items = service::get_checklist(state.pool()?, &actor, id).await?;
    Ok(Json(json!({ "data": items })))
}

async fn put_checklist(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ChecklistInput>,
) -> Result<Json<Value>, AppError> {
    let items: Vec<ChecklistItemView> =
        service::replace_checklist(state.pool()?, &actor, id, input).await?;
    Ok(Json(json!({ "data": items })))
}
