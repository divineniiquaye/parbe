use superhost_domain::ApiError;

use crate::error::AppError;

#[must_use]
pub fn unavailable() -> AppError {
    ApiError::business_rule(
        "experience_unavailable",
        "One of those experiences is not available for these dates.",
    )
    .into()
}

#[must_use]
pub fn not_dynamic() -> AppError {
    ApiError::business_rule(
        "experience_not_dynamic",
        "This experience has a fixed price and cannot be quoted.",
    )
    .into()
}

#[must_use]
pub fn payment_started() -> AppError {
    ApiError::new(
        409,
        "payment_started",
        "Payment for this booking has already started.",
    )
    .into()
}

#[must_use]
pub fn title_exists() -> AppError {
    ApiError::new(
        409,
        "experience_exists",
        "An experience with that title already exists.",
    )
    .into()
}

pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}
