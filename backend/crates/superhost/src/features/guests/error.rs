use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub const BOOKING_RESTRICTED_MESSAGE: &str =
    "We cannot take a booking request from this account right now. Please contact us.";

pub const PAYMENT_RESTRICTED_MESSAGE: &str = "Please contact us about this booking.";

#[must_use]
pub fn staff_member() -> AppError {
    ApiError::business_rule(
        "staff_member",
        "This person is a member of the team and cannot be restricted.",
    )
    .into()
}

#[must_use]
pub fn already_restricted() -> AppError {
    ApiError::conflict("This guest already has an active restriction. Lift it first.").into()
}

#[must_use]
pub fn restriction_already_lifted() -> AppError {
    ApiError::business_rule(
        "invalid_transition",
        "This restriction has already been lifted.",
    )
    .into()
}

#[must_use]
pub fn malformed_key() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("id", "must be a guest key such as u_<uuid> or e_<32 hex>");
    ApiError::fields(fields).into()
}

#[must_use]
pub fn malformed_restriction_id() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("restrictionId", "must be a uuid");
    ApiError::fields(fields).into()
}

#[must_use]
pub fn booking_restricted() -> AppError {
    ApiError::business_rule("guest_restricted", BOOKING_RESTRICTED_MESSAGE).into()
}

#[must_use]
pub fn payment_restricted() -> AppError {
    ApiError::business_rule("guest_restricted", PAYMENT_RESTRICTED_MESSAGE).into()
}
