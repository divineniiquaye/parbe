use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid(fields: FieldErrors) -> AppError {
    ApiError::fields(fields).into()
}

pub fn archived() -> AppError {
    ApiError::business_rule(
        "property_archived",
        "This property is archived and cannot take new bookings or tasks.",
    )
    .into()
}
