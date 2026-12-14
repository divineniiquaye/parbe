use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{FromRequest, Path, Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::json;
use superhost_domain::{ApiError, FieldErrors, Page};
use uuid::Uuid;

use super::dto::{
    self, EmptyBody, HideInput, LookupInput, MAX_PUBLIC_BODY, PublicLookup, ReservationReviewView,
    ReviewQuery, ReviewReceived, ReviewRequestInput, ReviewView, SubmitInput, SummaryView,
};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::state::AppState;

const CACHE_NONE: &str = "no-store";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/reviews", get(list))
        .route("/reviews/summary", get(summary))
        .route("/reviews/{id}/hide", post(hide))
        .route("/reviews/{id}/unhide", post(unhide))
        .route("/reservations/{id}/review", get(reservation_review))
        .route("/reservations/{id}/review-requests", post(create_request))
        .route("/public/reviews/lookup", post(public_lookup))
        .route("/public/reviews/submit", post(public_submit))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ReviewQuery>,
) -> Result<Json<Page<ReviewView>>, AppError> {
    Ok(Json(service::list(state.pool()?, &actor, query).await?))
}

async fn summary(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<serde_json::Value>, AppError> {
    let data: Vec<SummaryView> = service::summary(state.pool()?, &actor).await?;
    Ok(Json(json!({ "data": data })))
}

async fn hide(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<HideInput>,
) -> Result<Json<ReviewView>, AppError> {
    Ok(Json(service::hide(state.pool()?, &actor, id, input).await?))
}

async fn unhide(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(_empty): ApiJson<EmptyBody>,
) -> Result<Json<ReviewView>, AppError> {
    Ok(Json(service::unhide(state.pool()?, &actor, id).await?))
}

async fn reservation_review(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<ReservationReviewView>, AppError> {
    Ok(Json(
        service::reservation_review(state.pool()?, &actor, id).await?,
    ))
}

async fn create_request(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<ReviewRequestInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let view = service::create_request(&state, &actor, id, input).await?;
    Ok((StatusCode::CREATED, Json(json!({ "request": view }))))
}

async fn public_lookup(
    State(state): State<AppState>,
    ReviewBody(body): ReviewBody,
) -> Result<Response, AppError> {
    let input: LookupInput = dto::parse_lookup(&body)?;
    let lookup: PublicLookup = service::lookup(state.pool()?, input).await?;
    Ok(([(header::CACHE_CONTROL, CACHE_NONE)], Json(lookup)).into_response())
}

async fn public_submit(
    State(state): State<AppState>,
    ReviewBody(body): ReviewBody,
) -> Result<Response, AppError> {
    let input: SubmitInput = dto::parse_submit(&body)?;
    let ctx = crate::features::notifications::service::Context::from_state(&state)?;
    service::submit(&ctx, input).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, CACHE_NONE)],
        Json(ReviewReceived { received: true }),
    )
        .into_response())
}

struct ReviewBody(Bytes);

impl FromRequest<AppState> for ReviewBody {
    type Rejection = AppError;

    async fn from_request(request: Request, _state: &AppState) -> Result<Self, Self::Rejection> {
        let bytes = axum::body::to_bytes(request.into_body(), MAX_PUBLIC_BODY)
            .await
            .map_err(|_| body_rejected("must be at most 8 KiB"))?;
        Ok(Self(bytes))
    }
}

fn body_rejected(reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("body", reason);
    AppError::from(ApiError::fields(fields))
}
