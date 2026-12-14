use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use serde_json::Value;
use uuid::Uuid;

use super::dto::{
    CommentInput, CommentView, TicketCreate, TicketDetail, TicketPatch, TicketQuery, TicketView,
};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/maintenance-tickets", get(list).post(create))
        .route("/maintenance-tickets/{id}", get(get_one).patch(patch_one))
        .route("/maintenance-tickets/{id}/comments", post(comment))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<TicketQuery>,
) -> Result<Json<Value>, AppError> {
    let page = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(
        serde_json::to_value(page).map_err(|e| AppError::internal(e.to_string()))?,
    ))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<TicketCreate>,
) -> Result<(StatusCode, Json<TicketView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<TicketDetail>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<TicketPatch>,
) -> Result<Json<TicketView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn comment(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<CommentInput>,
) -> Result<(StatusCode, Json<CommentView>), AppError> {
    let view = service::comment(state.pool()?, &actor, id, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}
