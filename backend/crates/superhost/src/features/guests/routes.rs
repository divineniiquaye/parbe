use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};

use super::dto::{
    GuestDetail, GuestQuery, LiftInput, RestrictionCreated, RestrictionInput, RestrictionView,
};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/guests", get(list))
        .route("/guests/{id}", get(get_one))
        .route("/guests/{id}/restrictions", post(restrict))
        .route(
            "/guests/{id}/restrictions/{restriction_id}/lift",
            post(lift),
        )
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<GuestQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let page = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(
        serde_json::to_value(page).map_err(|error| AppError::internal(error.to_string()))?,
    ))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Json<GuestDetail>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, &id).await?))
}

async fn restrict(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
    ApiJson(input): ApiJson<RestrictionInput>,
) -> Result<(StatusCode, Json<RestrictionCreated>), AppError> {
    let created = service::restrict(state.pool()?, &actor, &id, input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn lift(
    State(state): State<AppState>,
    actor: Actor,
    Path((id, restriction_id)): Path<(String, String)>,
    ApiJson(input): ApiJson<LiftInput>,
) -> Result<Json<RestrictionView>, AppError> {
    Ok(Json(
        service::lift(state.pool()?, &actor, &id, &restriction_id, input).await?,
    ))
}
