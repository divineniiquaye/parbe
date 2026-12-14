use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::routing::{get, post};

use super::dto::{GuestMeView, MeView, OnboardingInput, OnboardingView};
use super::service;
use crate::auth::{AuthUser, GuestUser};
use crate::error::AppError;
use crate::extract::parse_optional_body;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(get_me))
        .route("/onboarding", post(post_onboarding))
        .route("/guest/me", get(get_guest_me))
}

async fn get_me(State(state): State<AppState>, user: AuthUser) -> Result<Json<MeView>, AppError> {
    let view = service::me(state.pool()?, &user).await?;
    Ok(Json(view))
}

async fn post_onboarding(
    State(state): State<AppState>,
    user: AuthUser,
    body: Bytes,
) -> Result<Json<OnboardingView>, AppError> {
    // Parsed only to refuse bad JSON and unknown fields; onboarding takes nothing from it.
    let _: OnboardingInput = parse_optional_body(&body)?;
    let view = service::onboard(state.pool()?, &user).await?;
    Ok(Json(view))
}

async fn get_guest_me(
    State(state): State<AppState>,
    guest: GuestUser,
) -> Result<Json<GuestMeView>, AppError> {
    let view = service::guest_me(state.pool()?, &guest).await?;
    Ok(Json(view))
}
