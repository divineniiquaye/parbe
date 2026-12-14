use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch};
use serde_json::{Value, json};
use uuid::Uuid;

use super::dto::{ExperienceInput, ExperiencePatch, ExperienceView, QuoteInput};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiJson;
use crate::features::reservations::dto::ReservationView;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/experiences", get(list).post(create))
        .route("/experiences/{id}", patch(update))
        .route("/public/experiences", get(public_list))
        // The add-on route of one stay (`api.md` §31.4); the experiences feature owns the rules.
        .route(
            "/reservations/{id}/experiences/{addon_id}",
            patch(quote_or_decline),
        )
}

async fn list(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, AppError> {
    let data = service::list(state.pool()?, &actor).await?;
    Ok(Json(json!({ "data": data })))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<ExperienceInput>,
) -> Result<(StatusCode, Json<ExperienceView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn update(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ExperiencePatch>,
) -> Result<Json<ExperienceView>, AppError> {
    Ok(Json(
        service::update(state.pool()?, &actor, id, input).await?,
    ))
}

async fn public_list(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let data = service::public_list(state.pool()?).await?;
    Ok(Json(json!({ "data": data })))
}

async fn quote_or_decline(
    State(state): State<AppState>,
    actor: Actor,
    Path((id, addon_id)): Path<(Uuid, Uuid)>,
    ApiJson(input): ApiJson<QuoteInput>,
) -> Result<Json<ReservationView>, AppError> {
    let ctx = crate::features::notifications::service::Context::from_state(&state)?;
    let view = service::resolve(&ctx, &actor, id, addon_id, input).await?;
    Ok(Json(view))
}
