use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    ApiError::fields(fields).into()
}
