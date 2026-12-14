use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use superhost_domain::ApiError;

#[derive(Debug)]
pub enum AppError {
    Api(ApiError),
    Internal(String),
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
                // exclusion_violation: an overlap that slipped past the service check.
                Some("23P01") => return Self::Api(ApiError::calendar_conflict(json!([]))),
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
        }
    }
}

pub fn envelope_response(err: &ApiError) -> Response {
    let status = StatusCode::from_u16(err.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, axum::Json(err.envelope())).into_response()
}
