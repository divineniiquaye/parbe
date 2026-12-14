// The value is compared in constant time, an unset or short token refuses every call, and neither
// the token nor a caller's header is ever logged.

use axum::extract::FromRequestParts;
use axum::http::{HeaderMap, header, request::Parts};
use superhost_domain::ApiError;

use super::guest::GuestUser;
use crate::error::AppError;
// The token classification and the constant-time compare are shared with `/internal` (`api.md` §19,
// §21.2): one length rule, one compare, no second copy to drift.
use crate::internal::{TokenState, constant_time_eq, token_state};
use crate::state::AppState;

pub const HEADER: &str = "x-web-service-token";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebService {
    pub guest: Option<GuestUser>,
}

impl WebService {
    #[must_use]
    pub fn guest(&self) -> Option<&GuestUser> {
        self.guest.as_ref()
    }
}

// A missing or short token refuses every call, so an unconfigured deployment can never be reached
// as the web service.
pub fn authorise(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let refused = || {
        tracing::warn!(
            surface = "web-service",
            "web service call refused: token missing or wrong"
        );
        AppError::from(ApiError::unauthenticated())
    };
    let Some(expected) = state.web_service_token.as_ref() else {
        return Err(refused());
    };
    if token_state(Some(expected)) != TokenState::Configured {
        return Err(refused());
    }
    let presented = headers
        .get(HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(presented) = presented else {
        return Err(refused());
    };
    if constant_time_eq(presented.as_bytes(), expected.expose().as_bytes()) {
        Ok(())
    } else {
        Err(refused())
    }
}

impl FromRequestParts<AppState> for WebService {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        authorise(state, &parts.headers)?;
        let guest = if parts.headers.contains_key(header::AUTHORIZATION) {
            Some(GuestUser::from_request_parts(parts, state).await?)
        } else {
            None
        };
        Ok(Self { guest })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Secret;

    #[test]
    fn the_header_name_is_the_contract_one() {
        assert_eq!(HEADER, "x-web-service-token");
    }

    #[test]
    fn an_unset_or_short_token_refuses_and_a_configured_one_is_required() {
        let state = AppState::new(None, None);
        assert!(authorise(&state, &HeaderMap::new()).is_err());

        // Set but shorter than 32 characters: every call is refused, even with the same value.
        let short = Secret::from_raw("w".repeat(31));
        let state = AppState::new(None, None).with_web_service_token(Some(short.expose()));
        let mut headers = HeaderMap::new();
        headers.insert(HEADER, short.expose().parse().unwrap());
        assert!(authorise(&state, &headers).is_err());

        // A configured token equal to the header is accepted; the value is never trimmed into shape.
        let long = "w".repeat(32);
        let state = AppState::new(None, None).with_web_service_token(Some(&long));
        let mut headers = HeaderMap::new();
        headers.insert(HEADER, long.parse().unwrap());
        assert!(authorise(&state, &headers).is_ok());
        headers.insert(HEADER, "v".repeat(32).parse().unwrap());
        assert!(authorise(&state, &headers).is_err());
    }
}
