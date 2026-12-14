use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::routing::get;

use super::dto::{DashboardQuery, DashboardView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiQuery;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/dashboard", get(dashboard))
}

async fn dashboard(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<DashboardQuery>,
) -> Result<Json<DashboardView>, AppError> {
    Ok(Json(
        service::dashboard(state.pool()?, &actor, query.date.as_deref()).await?,
    ))
}
