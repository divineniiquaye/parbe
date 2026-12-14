use superhost_domain::{ApiError, FieldErrors};

use crate::error::AppError;

pub fn invalid_transition() -> AppError {
    ApiError::business_rule(
        "invalid_transition",
        "That status change is not allowed from the current status.",
    )
    .into()
}

pub fn checklist_incomplete() -> AppError {
    ApiError::business_rule(
        "checklist_incomplete",
        "Finish every checklist item before marking the clean done.",
    )
    .into()
}

pub fn invalid_assignee() -> AppError {
    ApiError::business_rule(
        "invalid_assignee",
        "Only cleaners, managers and owners can be assigned to a clean.",
    )
    .into()
}

pub fn issue_note_required() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("issueNote", "describe the problem to report an issue");
    ApiError::fields(fields).into()
}
