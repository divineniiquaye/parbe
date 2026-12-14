use superhost_domain::ApiError;

use crate::error::AppError;

#[must_use]
pub fn not_due() -> AppError {
    ApiError::business_rule(
        "payment_not_due",
        "This booking is not waiting for an online payment.",
    )
    .into()
}

#[must_use]
pub fn already_paid() -> AppError {
    ApiError::business_rule("already_paid", "This booking is already paid.").into()
}

#[must_use]
pub fn experiences_pending() -> AppError {
    ApiError::business_rule(
        "experiences_pending",
        "We are confirming the price of your experiences.",
    )
    .into()
}

#[must_use]
pub fn email_required() -> AppError {
    ApiError::business_rule(
        "email_required",
        "Add an email address to your account before paying.",
    )
    .into()
}

#[must_use]
pub fn provider_not_configured() -> AppError {
    ApiError::new(
        503,
        "PROVIDER_NOT_CONFIGURED",
        "Online payment is not available right now. Contact us and we will help.",
    )
    .into()
}

#[must_use]
pub fn payment_pending() -> AppError {
    ApiError::business_rule(
        "payment_pending",
        "Paystack has not finished this payment. Check again in a moment.",
    )
    .into()
}

#[must_use]
pub fn payment_failed() -> AppError {
    ApiError::business_rule(
        "payment_failed",
        "Paystack did not accept this payment. Try again or use another card.",
    )
    .into()
}

#[must_use]
pub fn payment_mismatch() -> AppError {
    ApiError::business_rule(
        "payment_mismatch",
        "That payment does not match this booking. Contact us before trying again.",
    )
    .into()
}

#[must_use]
pub fn provider_refused() -> AppError {
    ApiError::upstream("Paystack could not be reached. Try again in a moment.").into()
}

#[must_use]
pub fn webhook_unauthorised() -> AppError {
    ApiError::new(
        401,
        "UNAUTHENTICATED",
        "The webhook signature is not valid.",
    )
    .into()
}
