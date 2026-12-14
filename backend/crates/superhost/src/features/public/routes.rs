use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::json;

use super::dto::{
    PublicAvailability, PublicProperty, PublicReviewQuery, Quote, StayQuery, WindowQuery,
};
use super::service;
use crate::error::AppError;
use crate::extract::ApiQuery;
use crate::state::AppState;

const CACHE_LIST: &str = "public, max-age=60";
const CACHE_AVAILABILITY: &str = "private, max-age=30";
const CACHE_QUOTE: &str = "no-store";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/public/capabilities", get(capabilities))
        .route("/public/properties", get(list))
        .route("/public/properties/{slug}", get(property))
        .route("/public/properties/{slug}/reviews", get(reviews))
        .route("/public/properties/{slug}/availability", get(availability))
        .route("/public/properties/{slug}/quote", get(quote))
}

async fn capabilities(State(state): State<AppState>) -> Result<Response, AppError> {
    let capabilities = service::capabilities(&state).await?;
    Ok((
        [(header::CACHE_CONTROL, "public, max-age=30")],
        Json(capabilities),
    )
        .into_response())
}

async fn list(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<StayQuery>,
) -> Result<Response, AppError> {
    let data = service::properties(&state, query).await?;
    Ok((
        [(header::CACHE_CONTROL, CACHE_LIST)],
        Json(json!({ "data": data, "nextCursor": null })),
    )
        .into_response())
}

async fn property(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let property = service::property(&state, &slug).await?;
    Ok((
        [(header::CACHE_CONTROL, CACHE_LIST)],
        Json::<PublicProperty>(property),
    )
        .into_response())
}

async fn reviews(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    ApiQuery(query): ApiQuery<PublicReviewQuery>,
) -> Result<Response, AppError> {
    let page = service::reviews(&state, &slug, query).await?;
    Ok(([(header::CACHE_CONTROL, CACHE_LIST)], Json(page)).into_response())
}

async fn availability(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    ApiQuery(query): ApiQuery<WindowQuery>,
) -> Result<Response, AppError> {
    let availability = service::availability(&state, &slug, query).await?;
    Ok((
        [(header::CACHE_CONTROL, CACHE_AVAILABILITY)],
        Json::<PublicAvailability>(availability),
    )
        .into_response())
}

async fn quote(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    ApiQuery(query): ApiQuery<StayQuery>,
) -> Result<Response, AppError> {
    let quote = service::quote(&state, &slug, query).await?;
    Ok(([(header::CACHE_CONTROL, CACHE_QUOTE)], Json::<Quote>(quote)).into_response())
}
