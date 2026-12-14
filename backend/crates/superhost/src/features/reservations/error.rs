use superhost_domain::ApiError;

use crate::error::AppError;

pub fn invalid_transition() -> AppError {
    ApiError::business_rule(
        "invalid_transition",
        "That status change is not allowed from the current status.",
    )
    .into()
}

pub fn ical_managed() -> AppError {
    ApiError::business_rule(
        "ical_managed",
        "Imported reservations are managed by their channel. Only notes can be edited.",
    )
    .into()
}

pub fn website_managed() -> AppError {
    ApiError::business_rule(
        "website_managed",
        "A website request keeps the dates and guest count the guest sent. Only notes, the guest name and the phone can change.",
    )
    .into()
}

pub fn hold_expired() -> AppError {
    ApiError::business_rule(
        "hold_expired",
        "The hold on this request has expired. The guest can send a new request.",
    )
    .into()
}

pub fn too_many_guests() -> AppError {
    ApiError::business_rule(
        "too_many_guests",
        "The guest count is more than the property sleeps.",
    )
    .into()
}

pub fn contact_us_to_cancel() -> AppError {
    ApiError::business_rule(
        "contact_us_to_cancel",
        "This booking is confirmed. Contact us to change or cancel it.",
    )
    .into()
}

pub fn payment_required() -> AppError {
    ApiError::business_rule(
        "payment_required",
        "This booking has not been paid. The guest can pay from their booking page.",
    )
    .into()
}
