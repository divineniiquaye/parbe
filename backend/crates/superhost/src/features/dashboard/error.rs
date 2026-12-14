use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid_date() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("date", "must be a date YYYY-MM-DD");
    ApiError::fields(fields).into()
}
