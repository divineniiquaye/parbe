use superhost_domain::ApiError;

use crate::error::AppError;

pub fn has_reservations() -> AppError {
    ApiError::business_rule(
        "listing_has_reservations",
        "This listing has reservations. Pause it instead of deleting it.",
    )
    .into()
}
