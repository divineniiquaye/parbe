use serde_json::json;
use superhost_domain::ApiError;

use crate::crypto::CryptoError;
use crate::error::AppError;

pub const RATE_LIMITED: &str = "RATE_LIMITED";

#[must_use]
pub fn secret_required() -> AppError {
    ApiError::business_rule(
        "secret_required",
        "Enter the API key before enabling or testing this provider.",
    )
    .into()
}

#[must_use]
pub fn config_required() -> AppError {
    ApiError::business_rule(
        "config_required",
        "Save the sender details before sending a test.",
    )
    .into()
}

#[must_use]
pub fn secret_unreadable() -> AppError {
    ApiError::business_rule(
        "secret_unreadable",
        "The stored API key cannot be read. Enter it again.",
    )
    .into()
}

#[must_use]
pub fn no_push_subscription() -> AppError {
    ApiError::business_rule(
        "no_push_subscription",
        "Turn on push in the admin app on this device first, then send the test again.",
    )
    .into()
}

#[must_use]
pub fn rate_limited(retry_after_seconds: i64) -> AppError {
    ApiError::new(
        429,
        RATE_LIMITED,
        "Too many tests in the last hour. Try again later.",
    )
    .with_details(json!({ "retryAfterSeconds": retry_after_seconds }))
    .into()
}

#[must_use]
pub fn key_missing() -> AppError {
    AppError::internal("APP_ENCRYPTION_KEY is not configured")
}

#[must_use]
pub fn crypto(error: CryptoError) -> AppError {
    AppError::internal(format!("provider secret: {error}"))
}

#[must_use]
pub fn unknown_provider() -> AppError {
    ApiError::not_found().into()
}
