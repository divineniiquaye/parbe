use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};

use super::dto::{BookingRequestInput, BookingView, GuestBookingQuery, GuestProfilePatch};
use super::service;
use crate::auth::GuestUser;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery, parse_optional_body};
use crate::features::notifications;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/guest/me", patch(patch_me))
        .route("/guest/bookings", get(list).post(create))
        .route("/guest/bookings/{booking_ref}", get(get_one))
        .route("/guest/bookings/{booking_ref}/cancel", post(cancel))
}

async fn patch_me(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiJson(input): ApiJson<GuestProfilePatch>,
) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(
        service::patch_name(state.pool()?, &guest, &input.name).await?,
    ))
}

async fn list(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiQuery(query): ApiQuery<GuestBookingQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let page = service::list(state.pool()?, &guest, query).await?;
    Ok(Json(
        serde_json::to_value(page).map_err(|error| AppError::internal(error.to_string()))?,
    ))
}

async fn create(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiJson(input): ApiJson<BookingRequestInput>,
) -> Result<(StatusCode, Json<BookingView>), AppError> {
    let ctx = notifications::service::Context::from_state(&state)?;
    let (created, view) = service::create(state.pool()?, &ctx, &guest, input).await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(view)))
}

async fn get_one(
    State(state): State<AppState>,
    guest: GuestUser,
    Path(booking_ref): Path<String>,
) -> Result<Json<BookingView>, AppError> {
    Ok(Json(
        service::get(state.pool()?, &guest, &booking_ref).await?,
    ))
}

async fn cancel(
    State(state): State<AppState>,
    guest: GuestUser,
    Path(booking_ref): Path<String>,
    body: Bytes,
) -> Result<Json<BookingView>, AppError> {
    // `{}` only: an unknown field is a 400 like every other endpoint (api.md §0).
    let _: Empty = parse_optional_body(&body)?;
    let ctx = notifications::service::Context::from_state(&state)?;
    Ok(Json(
        service::cancel(state.pool()?, &ctx, &guest, &booking_ref).await?,
    ))
}

#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
