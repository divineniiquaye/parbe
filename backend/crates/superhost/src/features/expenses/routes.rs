use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use superhost_domain::pagination::Page;
use uuid::Uuid;

use super::dto::{
    ExpenseCreate, ExpensePatch, ExpenseQuery, ExpenseTotals, ExpenseView, RangeQuery,
};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/expenses", get(list).post(create))
        .route("/expenses/summary", get(summary))
        .route(
            "/expenses/{id}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ExpenseQuery>,
) -> Result<Json<Page<ExpenseView>>, AppError> {
    Ok(Json(service::list(state.pool()?, &actor, query).await?))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<ExpenseCreate>,
) -> Result<(StatusCode, Json<ExpenseView>), AppError> {
    let view = service::create(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn summary(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<ExpenseTotals>, AppError> {
    Ok(Json(service::summary(state.pool()?, &actor, query).await?))
}

async fn get_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ExpenseView>, AppError> {
    Ok(Json(service::get(state.pool()?, &actor, id).await?))
}

async fn patch_one(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ExpensePatch>,
) -> Result<Json<ExpenseView>, AppError> {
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
