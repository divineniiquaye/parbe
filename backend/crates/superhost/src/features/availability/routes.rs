use axum::Json;
use axum::Router;
use axum::extract::{RawQuery, State};
use axum::routing::get;

use super::dto::{AvailabilityQuery, AvailabilityView, TimelineQuery, TimelineView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiQuery;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/availability", get(availability))
        .route("/availability/timeline", get(timeline))
}

async fn availability(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<AvailabilityQuery>,
) -> Result<Json<AvailabilityView>, AppError> {
    Ok(Json(
        service::availability(state.pool()?, &actor, query).await?,
    ))
}

async fn timeline(
    State(state): State<AppState>,
    actor: Actor,
    RawQuery(raw): RawQuery,
) -> Result<Json<TimelineView>, AppError> {
    let query = TimelineQuery::parse(raw.as_deref());
    Ok(Json(service::timeline(state.pool()?, &actor, query).await?))
}
