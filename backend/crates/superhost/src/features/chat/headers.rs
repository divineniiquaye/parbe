// The website's server sends `X-Web-Service-Token` (checked first, in constant time, before any
// body is read), the browser's `eb_chat` cookie as `X-Chat-Visitor`, the salted client hash as
// `X-Chat-Client`, and optionally the guest JWT.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::error;
use crate::auth::{GuestUser, WebService};
use crate::error::AppError;
use crate::state::AppState;

pub const VISITOR_HEADER: &str = "x-chat-visitor";
pub const CLIENT_HEADER: &str = "x-chat-client";

#[derive(Clone)]
pub struct Visitor {
    pub guest: Option<GuestUser>,
    pub cookie: String,
    pub client_hash: String,
}

impl std::fmt::Debug for Visitor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visitor")
            .field("signed_in", &self.guest.is_some())
            .field("cookie", &"<redacted>")
            .field("client_hash", &"<redacted>")
            .finish()
    }
}

impl FromRequestParts<AppState> for Visitor {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // The token comes first: an unauthorised caller learns nothing about the other headers.
        let web = WebService::from_request_parts(parts, state).await?;
        let cookie = visitor_cookie(parts)?;
        let client_hash = client_hash(parts)?;
        Ok(Self {
            guest: web.guest,
            cookie,
            client_hash,
        })
    }
}

fn header_text(parts: &Parts, name: &str) -> Option<String> {
    parts
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_owned())
}

fn visitor_cookie(parts: &Parts) -> Result<String, AppError> {
    let raw = header_text(parts, VISITOR_HEADER).unwrap_or_default();
    let shaped = raw.len() == 43
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if shaped {
        Ok(raw)
    } else {
        Err(error::invalid(
            VISITOR_HEADER,
            "required 43-character visitor cookie",
        ))
    }
}

fn client_hash(parts: &Parts) -> Result<String, AppError> {
    let raw = header_text(parts, CLIENT_HEADER).unwrap_or_default();
    let shaped = raw.len() == 32
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if shaped {
        Ok(raw)
    } else {
        Err(error::invalid(
            CLIENT_HEADER,
            "required 32-character lowercase hex client hash",
        ))
    }
}
