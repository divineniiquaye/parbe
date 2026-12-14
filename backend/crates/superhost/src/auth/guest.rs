use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use uuid::Uuid;

use super::extractor::authenticate;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestUser {
    pub user_id: Uuid,
    pub email: String,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub name: String,
}

impl FromRequestParts<AppState> for GuestUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let (user_id, verified) = authenticate(parts, state).await?;
        Ok(Self {
            user_id,
            email: verified.email,
            email_verified: verified.email_verified,
            phone: verified.phone,
            phone_verified: verified.phone_verified,
            name: verified.name,
        })
    }
}
