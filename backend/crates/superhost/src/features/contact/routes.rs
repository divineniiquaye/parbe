use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use superhost_domain::pagination::Page;
use uuid::Uuid;

use super::dto::{ContactInput, ContactPatch, ContactQuery, ContactReceived, ContactView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/public/contact", post(public_create))
        .route("/contact-messages", get(list))
        .route("/contact-messages/{id}", patch(update))
}

async fn public_create(
    State(state): State<AppState>,
    ApiJson(input): ApiJson<ContactInput>,
) -> Result<(StatusCode, Json<ContactReceived>), AppError> {
    let received = service::submit(state.pool()?, input).await?;
    Ok((StatusCode::CREATED, Json(received)))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ContactQuery>,
) -> Result<Json<Page<ContactView>>, AppError> {
    Ok(Json(service::list(state.pool()?, &actor, query).await?))
}

async fn update(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(patch): ApiJson<ContactPatch>,
) -> Result<Json<ContactView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, patch).await?,
    ))
}
