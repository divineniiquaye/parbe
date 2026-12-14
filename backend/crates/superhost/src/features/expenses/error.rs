use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    ApiError::fields(fields).into()
}

pub fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub fn billing_period_required() -> AppError {
    ApiError::business_rule("billing_period_required", "A bill needs a billing period.").into()
}

pub fn changed_concurrently() -> AppError {
    ApiError::conflict("The expense changed while you were editing it. Reload it and try again.")
        .into()
}

pub fn ticket_property_mismatch() -> AppError {
    ApiError::business_rule(
        "ticket_property_mismatch",
        "The maintenance ticket belongs to another property.",
    )
    .into()
}
