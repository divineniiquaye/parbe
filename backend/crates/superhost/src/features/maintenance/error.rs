use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn cost_pair_required() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(
        "costMinor",
        "costMinor and costCurrency must be given together",
    );
    fields.add(
        "costCurrency",
        "costMinor and costCurrency must be given together",
    );
    ApiError::fields(fields).into()
}

pub fn invalid_cleaning_task() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(
        "cleaningTaskId",
        "must be a cleaning task in this organization",
    );
    ApiError::fields(fields).into()
}

pub fn invalid_assignee() -> AppError {
    ApiError::business_rule(
        "invalid_assignee",
        "The assignee must be a member of this organization.",
    )
    .into()
}
