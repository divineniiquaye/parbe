use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, patch};
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{UploadInput, UploadPatch, UploadQuery, UploadView};
use super::error::invalid;
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/uploads", get(list).post(create))
        .route("/uploads/{id}", patch(patch_upload).delete(remove))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<UploadQuery>,
) -> Result<Json<Value>, AppError> {
    let (Some(entity), Some(id)) = (query.entity_type, query.entity_id) else {
        return Err(invalid(
            "entityType",
            "entityType and entityId are both required",
        ));
    };
    let data = service::list(state.pool()?, &actor, entity, id).await?;
    Ok(Json(json!({ "data": data, "nextCursor": null })))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<UploadInput>,
) -> Result<(axum::http::StatusCode, Json<UploadView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((axum::http::StatusCode::CREATED, Json(view)))
}

async fn patch_upload(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(patch): ApiJson<UploadPatch>,
) -> Result<Json<UploadView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, patch).await?,
    ))
}

async fn remove(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let (id, url) = service::delete(state.pool()?, &actor, id).await?;
    Ok(Json(json!({ "id": id, "url": url })))
}
