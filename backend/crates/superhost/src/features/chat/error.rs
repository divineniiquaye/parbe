use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use superhost_domain::{ApiError, FieldErrors};

use super::texts;
use crate::error::AppError;

#[derive(Debug)]
pub struct ChatError(pub AppError);

impl From<AppError> for ChatError {
    fn from(err: AppError) -> Self {
        Self(err)
    }
}

impl IntoResponse for ChatError {
    fn into_response(self) -> Response {
        let retry = match &self.0 {
            AppError::Api(err) => err
                .details
                .as_ref()
                .and_then(|details| details.get("retryAfterSeconds"))
                .and_then(Value::as_i64),
            AppError::Internal(_) => None,
        };
        let mut response = self.0.into_response();
        if let Some(seconds) = retry
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
        response
    }
}

pub fn invalid(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    ApiError::fields(fields).into()
}

pub fn rate_limited(retry_after_seconds: f64, message: &str) -> AppError {
    let seconds = retry_after_seconds.ceil().max(1.0) as i64;
    ApiError::new(429, "RATE_LIMITED", message)
        .with_details(json!({ "retryAfterSeconds": seconds }))
        .into()
}

pub fn busy(retry_after_seconds: f64) -> AppError {
    rate_limited(retry_after_seconds, texts::BUSY)
}

pub fn visitor_too_fast(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "You are sending messages quickly. Wait a moment and try again.",
    )
}

pub fn visitor_too_many(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "You have sent many messages this hour. Try again later, or use the contact page.",
    )
}

pub fn client_too_many(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "You have started several conversations this hour. Try again later, or use the contact page.",
    )
}

pub fn contact_too_many(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "You have asked to talk to a person several times this hour. Try again later.",
    )
}

pub fn staff_too_fast(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "You are replying quickly. Wait a moment and try again.",
    )
}

pub fn tickets_too_many(retry_after_seconds: f64) -> AppError {
    rate_limited(
        retry_after_seconds,
        "Too many connection requests. Try again shortly.",
    )
}

pub fn conversation_closed() -> AppError {
    ApiError::business_rule(
        "conversation_closed",
        "This conversation is closed. Reopen it to reply.",
    )
    .into()
}

pub fn invalid_transition() -> AppError {
    ApiError::business_rule(
        "invalid_transition",
        "That change does not apply to this conversation.",
    )
    .into()
}

pub fn too_many_answers() -> AppError {
    ApiError::business_rule(
        "too_many_answers",
        "Only 20 quick questions can be active at once.",
    )
    .into()
}

pub fn too_many_replies() -> AppError {
    ApiError::business_rule("too_many_replies", "There is a limit of 50 canned replies.").into()
}

pub fn storefront_not_configured() -> AppError {
    ApiError::business_rule(
        "storefront_not_configured",
        "The website is not ready to receive messages yet.",
    )
    .into()
}

pub fn reopen_conflict() -> AppError {
    ApiError::conflict("The visitor already has an open conversation.").into()
}

pub fn socket_unavailable() -> AppError {
    ApiError::new(
        503,
        "SOCKET_UNAVAILABLE",
        "Live updates are not available. Poll for new messages.",
    )
    .into()
}

pub fn not_found() -> AppError {
    ApiError::not_found().into()
}
