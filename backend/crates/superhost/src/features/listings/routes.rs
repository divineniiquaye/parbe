use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{ListingInput, ListingPatch, ListingView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/listings", get(list).post(create))
        .route(
            "/listings/{id}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
        .route("/listings/{id}/ical/rotate-token", post(rotate_token))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListQuery {
    property_id: Option<Uuid>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Value>, AppError> {
    let data = service::list(state.pool()?, &actor, query.property_id).await?;
    Ok(Json(json!({ "data": data, "nextCursor": null })))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<ListingInput>,
) -> Result<(StatusCode, Json<ListingView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ListingView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ListingPatch>,
) -> Result<Json<ListingView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn delete_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    service::delete(state.pool()?, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn rotate_token(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ListingView>, AppError> {
    Ok(Json(
        service::rotate_token(state.pool()?, &actor, id).await?,
    ))
}
