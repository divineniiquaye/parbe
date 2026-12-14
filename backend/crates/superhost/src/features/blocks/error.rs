use superhost_domain::ApiError;

use crate::error::AppError;

pub fn ical_managed() -> AppError {
    ApiError::business_rule(
        "ical_managed",
        "Imported blocks are removed by the next channel sync.",
    )
    .into()
}
