use std::time::Duration;

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use parbe_domain::ApiError;

#[derive(Debug)]
pub enum AppError {
    Api(ApiError),
    Internal(String),
    /// Refused by a rate limit. The response carries `Retry-After`, so the caller can wait exactly as long as needed.
    RateLimited {
        retry_after: Duration,
    },
}

impl AppError {
    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal(detail.into())
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api(err) => write!(f, "{err}"),
            Self::Internal(detail) => write!(f, "internal error: {detail}"),
            Self::RateLimited { retry_after } => {
                write!(f, "rate limited; retry in {}s", retry_after.as_secs())
            }
        }
    }
}

impl std::error::Error for AppError {}

impl From<ApiError> for AppError {
    fn from(err: ApiError) -> Self {
        Self::Api(err)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::RowNotFound = err {
            return Self::Api(ApiError::not_found());
        }
        if let Some(db) = err.as_database_error() {
            match db.code().as_deref() {
                // unique_violation
                Some("23505") => {
                    return Self::Api(ApiError::conflict("This record already exists."));
                }
                // foreign_key_violation, not_null_violation, check_violation
                Some("23503" | "23502" | "23514") => {
                    return Self::Api(ApiError::validation("The data does not satisfy a rule."));
                }
                _ => {}
            }
        }
        Self::Internal(format!("database error: {err}"))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Api(err) => envelope_response(&err),
            Self::Internal(detail) => {
                tracing::error!(%detail, "request failed with an internal error");
                envelope_response(&ApiError::internal())
            }
            Self::RateLimited { retry_after } => rate_limited_response(retry_after),
        }
    }
}

pub fn envelope_response(err: &ApiError) -> Response {
    let status = StatusCode::from_u16(err.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, axum::Json(err.envelope())).into_response()
}

/// The `RATE_LIMITED` envelope with a `Retry-After` header.
pub fn rate_limited_response(retry_after: Duration) -> Response {
    let mut response = envelope_response(&ApiError::rate_limited());
    let seconds = retry_after_seconds(retry_after);
    if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// Whole seconds for `Retry-After`, rounded up so a client that waits that long is not refused again, and at least 1.
fn retry_after_seconds(retry_after: Duration) -> u64 {
    let whole = retry_after.as_secs();
    let rounded = if retry_after.subsec_nanos() > 0 {
        whole.saturating_add(1)
    } else {
        whole
    };
    rounded.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_seconds_round_up_and_are_at_least_one() {
        assert_eq!(retry_after_seconds(Duration::ZERO), 1);
        assert_eq!(retry_after_seconds(Duration::from_millis(1)), 1);
        assert_eq!(retry_after_seconds(Duration::from_millis(1_500)), 2);
        assert_eq!(retry_after_seconds(Duration::from_secs(45)), 45);
        assert_eq!(retry_after_seconds(Duration::from_millis(44_001)), 45);
    }

    #[test]
    fn a_rate_limited_error_is_429_with_the_envelope_and_retry_after() {
        let response = AppError::RateLimited {
            retry_after: Duration::from_millis(44_001),
        }
        .into_response();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response
                .headers()
                .get(header::RETRY_AFTER)
                .map(HeaderValue::as_bytes),
            Some(b"45".as_slice())
        );
    }
}
