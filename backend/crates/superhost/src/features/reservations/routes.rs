use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{
    DeclineInput, ReservationInput, ReservationPatch, ReservationQuery, ReservationView,
};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::features::notifications;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/reservations", get(list).post(create))
        .route("/reservations/{id}", get(get_one).patch(patch_one))
        .route("/reservations/{id}/check-in", post(check_in))
        .route("/reservations/{id}/check-out", post(check_out))
        .route("/reservations/{id}/cancel", post(cancel))
        .route("/reservations/{id}/confirm", post(confirm))
        .route("/reservations/{id}/decline", post(decline))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ReservationQuery>,
) -> Result<Json<Value>, AppError> {
    let page = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(
        serde_json::to_value(page).map_err(|e| AppError::internal(e.to_string()))?,
    ))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<ReservationInput>,
) -> Result<(StatusCode, Json<ReservationView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ReservationPatch>,
) -> Result<Json<ReservationView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn check_in(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationView>, AppError> {
    Ok(Json(service::check_in(state.pool()?, &actor, id).await?))
}

async fn check_out(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    let out = service::check_out(state.pool()?, &actor, id).await?;
    Ok(Json(
        json!({ "reservation": out.reservation, "cleaningTask": out.cleaning_task }),
    ))
}

async fn cancel(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationView>, AppError> {
    let ctx = notifications::service::Context::from_state(&state)?;
    Ok(Json(
        service::cancel(state.pool()?, &ctx, &actor, id).await?,
    ))
}

async fn confirm(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationView>, AppError> {
    let ctx = notifications::service::Context::from_state(&state)?;
    Ok(Json(
        service::confirm(state.pool()?, &ctx, &actor, id).await?,
    ))
}

async fn decline(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<DeclineInput>,
) -> Result<Json<ReservationView>, AppError> {
    let ctx = notifications::service::Context::from_state(&state)?;
    Ok(Json(
        service::decline(state.pool()?, &ctx, &actor, id, input).await?,
    ))
}
