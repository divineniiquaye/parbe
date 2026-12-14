//! Request ids and the access log (OP-01; `api.md` §0).
//!
//! Every response carries `X-Request-Id`. A caller's id is kept when it is a UUID version 4; any other value is
//! replaced by a generated id. An error envelope also names the id in `error.details.requestId`.
//!
//! One log line per request records the id, method, route template, status, latency and organization, and nothing
//! else. Headers, cookies, query strings and the raw path are never logged, so a token or a secret in them cannot
//! reach the log. The route template comes from the matched route (`/v1/reservations/{id}`), not from the URL.

use std::time::Instant;

use axum::{
    body::{Body, HttpBody},
    extract::{MatchedPath, Request},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use superhost::request_context::{RequestContext, RequestId};
use superhost_domain::ApiError;

pub const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// The largest error body that is rewritten. An error envelope is a few hundred bytes.
const MAX_ERROR_BODY: usize = 64 * 1024;

pub async fn track(mut request: Request, next: Next) -> Response {
    let id = incoming_id(request.headers()).unwrap_or_else(RequestId::generate);
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let context = RequestContext::new(id);
    request.extensions_mut().insert(context.clone());
    let started = Instant::now();

    let mut response = with_request_id_in_error(next.run(request).await, id).await;
    if let Ok(value) = HeaderValue::from_str(&id.to_string()) {
        response.headers_mut().insert(REQUEST_ID, value);
    }

    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let org = context.org().map(|org| org.to_string());
    tracing::info!(
        requestId = %id,
        method = %method,
        route = %route,
        status = response.status().as_u16(),
        latencyMs = latency_ms,
        orgId = org.as_deref(),
        "request"
    );
    response
}

/// A caller's id when it is a UUID version 4, otherwise `None`.
pub fn incoming_id(headers: &HeaderMap) -> Option<RequestId> {
    headers
        .get(&REQUEST_ID)?
        .to_str()
        .ok()
        .and_then(RequestId::from_header)
}

async fn with_request_id_in_error(response: Response, id: RequestId) -> Response {
    let status = response.status();
    if !(status.is_client_error() || status.is_server_error()) || !is_json(&response) {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    // Only a body of known, small size is rewritten. A larger one passes through with its status intact rather
    // than being replaced by a 500.
    if body
        .size_hint()
        .upper()
        .is_none_or(|upper| upper > MAX_ERROR_BODY as u64)
    {
        return Response::from_parts(parts, body);
    }
    // The size check above makes this unreachable in practice. If the body still fails to read, the response becomes
    // a 500 on purpose: a half-read error body is never sent.
    let Ok(bytes) = axum::body::to_bytes(body, MAX_ERROR_BODY).await else {
        return internal_error(id);
    };
    let rewritten = stamp(&bytes, id).unwrap_or_else(|| bytes.to_vec());
    // The body changed length, so the old Content-Length no longer describes it.
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(rewritten))
}

fn internal_error(id: RequestId) -> Response {
    let envelope = with_request_id(ApiError::internal().envelope(), id)
        .unwrap_or_else(|| ApiError::internal().envelope());
    (StatusCode::INTERNAL_SERVER_ERROR, axum::Json(envelope)).into_response()
}

fn stamp(bytes: &[u8], id: RequestId) -> Option<Vec<u8>> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    serde_json::to_vec(&with_request_id(value, id)?).ok()
}

/// Adds `requestId` to `error.details`. Every producer builds `details` as a JSON object (`ApiError::with_details`),
/// so an envelope whose details are not an object is not expected; it is passed through without `requestId` rather
/// than rewritten.
fn with_request_id(mut value: Value, id: RequestId) -> Option<Value> {
    let error = value.get_mut("error")?.as_object_mut()?;
    let details = error.entry("details").or_insert_with(|| json!({}));
    details
        .as_object_mut()?
        .insert("requestId".into(), json!(id.to_string()));
    Some(value)
}

fn is_json(response: &Response) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_oversized_error_body_keeps_its_status_and_passes_through() {
        let body = serde_json::to_vec(&json!({
            "error": {
                "code": "VALIDATION_ERROR",
                "message": "The request is invalid.",
                "details": "a".repeat(MAX_ERROR_BODY),
            }
        }))
        .unwrap();
        let response = Response::builder()
            .status(StatusCode::UNPROCESSABLE_ENTITY)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.clone()))
            .unwrap();

        let out = with_request_id_in_error(response, RequestId::generate()).await;

        assert_eq!(out.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = axum::body::to_bytes(out.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&bytes[..], &body[..]);
    }
}
