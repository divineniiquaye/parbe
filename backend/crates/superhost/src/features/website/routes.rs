use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::get;
use uuid::Uuid;

use super::dto::{WebsiteInput, WebsiteView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiJson;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/properties/{id}/website", get(read).put(write))
}

async fn read(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<WebsiteView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn write(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<WebsiteInput>,
) -> Result<Json<WebsiteView>, AppError> {
    Ok(Json(service::put(state.pool()?, &actor, id, input).await?))
}
