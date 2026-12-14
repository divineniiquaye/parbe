use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use uuid::Uuid;

use super::dto::{
    PaymentReceived, PaymentStart, PaymentVerifyInput, ReservationPayments, WebhookAck,
};
use super::service;
use crate::auth::{Actor, GuestUser};
use crate::error::AppError;
use crate::extract::ApiJson;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/guest/bookings/{reference}/pay", post(start))
        .route("/guest/bookings/{reference}/pay/verify", post(verify))
        .route("/public/webhooks/paystack", post(webhook))
        .route("/reservations/{id}/payments", get(reservation_payments))
}

async fn reservation_payments(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationPayments>, AppError> {
    let payments = service::reservation_payments(state.pool()?, &actor, id).await?;
    Ok(Json(payments))
}

async fn start(
    State(state): State<AppState>,
    guest: GuestUser,
    Path(reference): Path<String>,
) -> Result<Json<PaymentStart>, AppError> {
    let start = service::start(
        state.pool()?,
        &state.providers,
        &state.provider_endpoints,
        state.web_url.as_deref(),
        &guest,
        &reference,
    )
    .await?;
    Ok(Json(start))
}

async fn verify(
    State(state): State<AppState>,
    guest: GuestUser,
    Path(reference): Path<String>,
    ApiJson(input): ApiJson<PaymentVerifyInput>,
) -> Result<Json<PaymentReceived>, AppError> {
    let ctx = crate::features::notifications::service::Context::from_state(&state)?;
    let received = service::verify(&ctx, &guest, &reference, input).await?;
    Ok(Json(received))
}

async fn webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<WebhookAck>, AppError> {
    let signature = headers
        .get("x-paystack-signature")
        .and_then(|value| value.to_str().ok());
    let ctx = crate::features::notifications::service::Context::from_state(&state)?;
    let ack = service::webhook(&ctx, &body, signature).await?;
    Ok(Json(ack))
}
