use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use superhost_domain::ApiError;

use super::dto::IcalSyncResult;
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/public/ical/{file}", get(export))
        .route("/listings/{id}/ical/sync", post(sync))
}

async fn sync(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<IcalSyncResult>, AppError> {
    let http = state
        .ical
        .as_ref()
        .ok_or_else(|| AppError::internal("the iCal client is not configured"))?;
    let result =
        service::sync_now(state.pool()?, http, state.allow_private_hosts, &actor, id).await?;
    Ok(Json(result))
}

async fn export(
    State(state): State<AppState>,
    Path(file): Path<String>,
) -> Result<Response, AppError> {
    let Some(body) = service::export_feed(state.pool()?, &file).await? else {
        return Err(ApiError::not_found().into());
    };
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
        .header(header::CACHE_CONTROL, "public, max-age=300")
        .body(Body::from(body))
        .unwrap_or_else(|_| AppError::internal("invalid export headers").into_response()))
}
