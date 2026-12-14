use superhost_domain::ApiError;

use crate::error::AppError;

pub fn review_not_open() -> AppError {
    ApiError::business_rule(
        "review_not_open",
        "A review can be requested once the guest has checked in.",
    )
    .into()
}

pub fn already_reviewed() -> AppError {
    ApiError::business_rule(
        "already_reviewed",
        "This stay already has a review, so no review can be requested for it.",
    )
    .into()
}

pub fn no_contact() -> AppError {
    ApiError::business_rule(
        "no_contact",
        "This guest has no verified email or Ghana phone number to send the link to.",
    )
    .into()
}

pub fn review_link_used() -> AppError {
    ApiError::business_rule(
        "review_link_used",
        "This review link has already been used.",
    )
    .into()
}

pub fn review_link_expired() -> AppError {
    ApiError::business_rule(
        "review_link_expired",
        "This review link has expired. Ask us for a new one.",
    )
    .into()
}

pub fn invalid_transition() -> AppError {
    ApiError::business_rule(
        "invalid_transition",
        "That moderation change is not allowed from the current status.",
    )
    .into()
}

pub fn rate_limited(retry_after_seconds: f64) -> AppError {
    let retry = retry_after_seconds.ceil().max(1.0) as i64;
    ApiError::new(
        429,
        "RATE_LIMITED",
        "This stay has had several review requests today. Try again later.",
    )
    .with_details(serde_json::json!({ "retryAfterSeconds": retry }))
    .into()
}

pub fn not_found() -> AppError {
    ApiError::not_found().into()
}
