// Every route checks a bearer token in constant time before it reads the body, and each route has
// exactly one token: `/internal/otp` takes `INTERNAL_SERVICE_TOKEN`, `GET /internal/cron/tick`
// takes only `CRON_SECRET` (`api.md` §21.2).

use axum::extract::State;
use axum::http::{HeaderMap, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use superhost_domain::ApiError;

use crate::config::Secret;
use crate::error::AppError;
use crate::features::notifications;
use crate::jobs;
use crate::jobs::tick::TickReport;
use crate::state::AppState;

pub const MIN_TOKEN_CHARS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenState {
    Configured,
    TooShort,
    Missing,
}

impl TokenState {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Configured => "configured",
            Self::TooShort => "too_short",
            Self::Missing => "missing",
        }
    }

    #[must_use]
    pub fn configured_or_missing(self) -> &'static str {
        match self {
            Self::Configured => "configured",
            Self::Missing | Self::TooShort => "missing",
        }
    }
}

#[must_use]
pub fn token_state(token: Option<&Secret>) -> TokenState {
    match token {
        None => TokenState::Missing,
        Some(secret) if secret.expose().chars().count() < MIN_TOKEN_CHARS => TokenState::TooShort,
        Some(_) => TokenState::Configured,
    }
}

// A missing or short token refuses everything, so an unconfigured deployment can never be reached
// through `/internal`.
// The body is never read.
pub fn authorise(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    authorise_with(
        headers,
        state.internal_token.as_ref(),
        "internal call refused: token missing or wrong",
    )
}

pub fn authorise_cron(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    authorise_with(
        headers,
        state.cron_secret.as_ref(),
        "scheduler tick refused: secret missing or wrong",
    )
}

fn authorise_with(
    headers: &HeaderMap,
    expected: Option<&Secret>,
    message: &'static str,
) -> Result<(), AppError> {
    let refused = || {
        tracing::warn!(surface = "internal", message, "call refused");
        AppError::from(ApiError::unauthenticated())
    };
    let Some(expected) = expected else {
        return Err(refused());
    };
    if token_state(Some(expected)) != TokenState::Configured {
        return Err(refused());
    }
    let presented = bearer(headers).ok_or_else(refused)?;
    if constant_time_eq(presented.as_bytes(), expected.expose().as_bytes()) {
        Ok(())
    } else {
        Err(refused())
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

#[must_use]
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut difference = u8::from(a.len() != b.len());
    for index in 0..a.len().max(b.len()) {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        difference |= left ^ right;
    }
    difference == 0
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/otp", post(notifications::routes::otp))
        .route("/cron/tick", get(cron_tick))
}

async fn cron_tick(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<TickReport>, AppError> {
    authorise_cron(&state, &headers)?;
    let jobs = jobs::registry::jobs();
    let report = jobs::tick::run(&state, &jobs, jobs::tick::BUDGET).await?;
    Ok(Json(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_missing_short_or_configured_by_length() {
        let long = Secret::from_raw("a".repeat(MIN_TOKEN_CHARS));
        let short = Secret::from_raw("a".repeat(MIN_TOKEN_CHARS - 1));

        assert_eq!(token_state(None), TokenState::Missing);
        assert_eq!(token_state(Some(&short)), TokenState::TooShort);
        assert_eq!(token_state(Some(&long)), TokenState::Configured);
        assert_eq!(TokenState::TooShort.label(), "too_short");
    }

    #[test]
    fn comparison_is_exact_and_length_aware() {
        assert!(constant_time_eq(b"same-token", b"same-token"));
        assert!(!constant_time_eq(b"same-token", b"same-tokeN"));
        assert!(!constant_time_eq(b"same-token", b"same-token!"));
        assert!(!constant_time_eq(b"", b"x"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn bearer_needs_the_scheme_and_a_non_empty_token() {
        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, "bearer abc".parse().unwrap());
        assert_eq!(bearer(&headers), Some("abc"));
        headers.insert(header::AUTHORIZATION, "Basic abc".parse().unwrap());
        assert_eq!(bearer(&headers), None);
        headers.insert(header::AUTHORIZATION, "Bearer   ".parse().unwrap());
        assert_eq!(bearer(&headers), None);
    }

    #[test]
    fn the_scheduler_and_web_tokens_report_configured_or_missing_only() {
        assert_eq!(TokenState::Configured.configured_or_missing(), "configured");
        assert_eq!(TokenState::TooShort.configured_or_missing(), "missing");
        assert_eq!(TokenState::Missing.configured_or_missing(), "missing");
        assert_eq!(TokenState::TooShort.label(), "too_short");
    }

    #[test]
    fn the_cron_secret_and_the_internal_token_are_not_interchangeable() {
        let internal = "i".repeat(MIN_TOKEN_CHARS);
        let cron = "c".repeat(MIN_TOKEN_CHARS);
        let state = AppState::new(None, None)
            .with_internal_token(Some(&internal))
            .with_cron_secret(Some(&cron));
        let mut headers = HeaderMap::new();

        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {internal}").parse().unwrap(),
        );
        assert!(authorise(&state, &headers).is_ok());
        assert!(
            authorise_cron(&state, &headers).is_err(),
            "INTERNAL_SERVICE_TOKEN is not a cron secret"
        );

        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {cron}").parse().unwrap(),
        );
        assert!(authorise_cron(&state, &headers).is_ok());
        assert!(
            authorise(&state, &headers).is_err(),
            "CRON_SECRET is not an internal token"
        );
    }
}
