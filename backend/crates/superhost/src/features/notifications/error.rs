use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use superhost_domain::ApiError;

use crate::enums::NotificationChannel;
use crate::error::AppError;

#[must_use]
pub fn rate_limited(retry_after_seconds: i64, message: &str) -> AppError {
    ApiError::new(429, "RATE_LIMITED", message)
        .with_details(json!({ "retryAfterSeconds": retry_after_seconds }))
        .into()
}

#[must_use]
pub fn provider_not_configured(channel: NotificationChannel) -> AppError {
    ApiError::new(
        503,
        "PROVIDER_NOT_CONFIGURED",
        "This sign-in method is not available right now. Try the other one.",
    )
    .with_details(json!({ "channel": channel_label(channel) }))
    .into()
}

#[must_use]
pub fn delivery_failed() -> AppError {
    ApiError::upstream("The message could not be delivered. Try again.").into()
}

#[must_use]
pub fn channel_label(channel: NotificationChannel) -> &'static str {
    match channel {
        NotificationChannel::Email => "email",
        NotificationChannel::Sms => "sms",
        NotificationChannel::Push => "push",
    }
}

#[must_use]
pub fn respond(err: AppError) -> Response {
    let retry_after = match &err {
        AppError::Api(api) => api
            .details
            .as_ref()
            .and_then(|details: &Value| details.get("retryAfterSeconds"))
            .and_then(Value::as_i64),
        AppError::Internal(_) => None,
    };
    let mut response = err.into_response();
    if let Some(seconds) = retry_after
        && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
    {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::*;

    #[tokio::test]
    async fn a_rate_limit_answers_429_with_retry_after_and_the_envelope() {
        let response = respond(rate_limited(30, "Wait a moment."));

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()[header::RETRY_AFTER], "30");
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "RATE_LIMITED");
        assert_eq!(body["error"]["details"]["retryAfterSeconds"], 30);
    }

    #[test]
    fn channel_labels_are_the_wire_values() {
        assert_eq!(channel_label(NotificationChannel::Email), "email");
        assert_eq!(channel_label(NotificationChannel::Sms), "sms");
    }
}
