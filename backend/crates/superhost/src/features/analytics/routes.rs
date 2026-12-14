use axum::Json;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::routing::{get, post};

use super::dto::{
    FinanceReport, OperationsReport, PageView, PaymentsReport, PropertiesReport, RangeQuery,
    TrafficReport,
};
use super::error;
use super::service;
use crate::auth::{Actor, WebService};
use crate::error::AppError;
use crate::extract::ApiQuery;
use crate::state::AppState;

pub const MAX_BODY_BYTES: usize = 2048;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/web/analytics/page-views", post(page_view))
        .route("/analytics/traffic", get(traffic))
        .route("/analytics/properties", get(properties))
        .route("/analytics/payments", get(payments))
        .route("/analytics/operations", get(operations))
        .route("/analytics/finance", get(finance))
}

async fn page_view(
    State(state): State<AppState>,
    _web: WebService,
    request: Request,
) -> Result<StatusCode, AppError> {
    let bytes = axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES)
        .await
        .map_err(|_| error::invalid_body())?;
    let payload: PageView = serde_json::from_slice(&bytes).map_err(|_| error::invalid_body())?;
    service::ingest(&state, payload).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn traffic(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<TrafficReport>, AppError> {
    Ok(Json(service::traffic(state.pool()?, &actor, &query).await?))
}

async fn properties(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<PropertiesReport>, AppError> {
    Ok(Json(
        service::properties(state.pool()?, &actor, &query).await?,
    ))
}

async fn payments(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<PaymentsReport>, AppError> {
    Ok(Json(
        service::payments(state.pool()?, &actor, &query).await?,
    ))
}

async fn operations(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<OperationsReport>, AppError> {
    Ok(Json(
        service::operations(state.pool()?, &actor, &query).await?,
    ))
}

async fn finance(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<RangeQuery>,
) -> Result<Json<FinanceReport>, AppError> {
    Ok(Json(service::finance(state.pool()?, &actor, &query).await?))
}
