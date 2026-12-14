use std::any::Any;

use axum::{
    body::Body,
    extract::Request,
    http::{StatusCode, header},
    middleware::Next,
    response::Response,
};
use superhost::error::envelope_response;
use superhost_domain::{ApiError, error::code};

pub async fn normalize_errors(request: Request, next: Next) -> Response {
    let response = next.run(request).await;
    let status = response.status();
    if !(status.is_client_error() || status.is_server_error()) || is_json(&response) {
        return response;
    }
    let (code, message) = match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            (code::VALIDATION_ERROR, "The request is invalid.")
        }
        StatusCode::UNAUTHORIZED => (code::UNAUTHENTICATED, "Sign in to continue."),
        StatusCode::FORBIDDEN => (code::FORBIDDEN, "Your role cannot do this."),
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => (code::NOT_FOUND, "Not found."),
        _ => (code::INTERNAL_ERROR, "Something went wrong."),
    };
    envelope_response(&ApiError::new(status.as_u16(), code, message))
}

pub fn panic_response(_panic: Box<dyn Any + Send + 'static>) -> Response {
    tracing::error!("request handler panicked");
    envelope_response(&ApiError::internal())
}

fn is_json(response: &Response<Body>) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"))
}
