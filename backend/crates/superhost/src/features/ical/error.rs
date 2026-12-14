use superhost_domain::ApiError;

use super::fetch::FetchError;
use super::parse::NotACalendar;
use crate::error::AppError;

pub fn not_configured() -> AppError {
    ApiError::business_rule(
        "ical_not_configured",
        "Add an iCal import URL before syncing.",
    )
    .into()
}

pub fn fetch_failed(err: &FetchError) -> AppError {
    ApiError::upstream(format!("The calendar could not be synced: {err}.")).into()
}

pub fn unusable_feed(err: &NotACalendar) -> AppError {
    ApiError::upstream(format!("The calendar could not be synced: {err}.")).into()
}
