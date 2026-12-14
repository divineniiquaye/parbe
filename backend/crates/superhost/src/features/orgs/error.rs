use superhost_domain::ApiError;

use crate::error::AppError;

pub fn last_owner() -> AppError {
    ApiError::business_rule(
        "last_owner",
        "An organization must keep at least one owner.",
    )
    .into()
}

pub fn already_member() -> AppError {
    ApiError::conflict("This person is already a member of the organization.").into()
}

pub fn invitation_pending() -> AppError {
    ApiError::conflict("A pending invitation already exists for this email.").into()
}
