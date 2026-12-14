use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid_body() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(
        "body",
        "must be a JSON object with path, referrer, ip, userAgent, country and gpc",
    );
    ApiError::fields(fields).into()
}

pub fn invalid_range() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(
        "from",
        "must come with to and cover between 1 and 400 days (YYYY-MM-DD)",
    );
    ApiError::fields(fields).into()
}
