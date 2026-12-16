use std::time::Instant;

use axum::extract::FromRequestParts;
use axum::http::{HeaderMap, header, request::Parts};
use parbe_domain::ApiError;
use parbe_domain::FieldErrors;
use uuid::Uuid;

use super::repo;
use super::verifier::{AuthError, VerifiedToken};
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::rate_limit::Decision;
use crate::request_context::RequestContext;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub auth_user_id: String,
    pub email: String,
    pub name: String,
    pub email_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub user_id: Uuid,
    pub org_id: Uuid,
    pub role: MemberRole,
}

/// The subject of a bearer token that verifies, or `None` when there is no token or it does not verify.
///
/// Makes no database call, so the rate limit can use it before any handler runs. The caller must still treat the
/// subject as unproven for authorization: `Actor` and `AuthUser` verify the token again and check membership.
pub async fn verified_subject(state: &AppState, headers: &HeaderMap) -> Option<String> {
    let token = bearer_token(headers)?;
    let verifier = state.verifier().ok()?;
    verifier
        .verify(token)
        .await
        .ok()
        .map(|verified| verified.sub)
}

pub(super) async fn authenticate(
    parts: &Parts,
    state: &AppState,
) -> Result<(Uuid, VerifiedToken), AppError> {
    let token = bearer_token(&parts.headers).ok_or_else(ApiError::unauthenticated)?;
    let verifier = state.verifier()?;
    let verified = match verifier.verify(token).await {
        Ok(verified) => verified,
        Err(AuthError::Rejected) => return Err(ApiError::unauthenticated().into()),
        Err(AuthError::KeysUnavailable(detail)) => {
            tracing::error!(%detail, "cannot verify token: signing keys unavailable");
            return Err(ApiError::unauthenticated().into());
        }
    };
    let user_id = repo::upsert_user(
        state.pool()?,
        repo::UserMirror {
            auth_user_id: &verified.sub,
            email: &verified.email,
            name: &verified.name,
            email_verified: verified.email_verified,
        },
    )
    .await?;
    Ok((user_id, verified))
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let (user_id, verified) = authenticate(parts, state).await?;
        Ok(Self {
            user_id,
            auth_user_id: verified.sub,
            email: verified.email,
            name: verified.name,
            email_verified: verified.email_verified,
        })
    }
}

impl FromRequestParts<AppState> for Actor {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        let org_id = org_id_header(parts)?;
        let role = repo::membership_role(state.pool()?, org_id, user.user_id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        // Logged only now that the caller is a member so the access log never names a foreign org.
        if let Some(context) = parts.extensions.get::<RequestContext>() {
            context.record_org(org_id);
        }
        // Counted only now that the caller is a member: an org id sent by a stranger must not spend that org's limit.
        let limited = state
            .org_limiter
            .as_ref()
            .map(|limiter| limiter.check(&org_id.to_string(), Instant::now()));
        if let Some(Decision::Limited { retry_after }) = limited {
            return Err(AppError::RateLimited { retry_after });
        }
        Ok(Self {
            user_id: user.user_id,
            org_id,
            role,
        })
    }
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

fn org_id_header(parts: &Parts) -> Result<Uuid, AppError> {
    let invalid = || {
        let mut fields = FieldErrors::new();
        fields.add("X-Org-Id", "required uuid of the active organization");
        AppError::from(ApiError::fields(fields))
    };
    let raw = parts
        .headers
        .get("x-org-id")
        .ok_or_else(invalid)?
        .to_str()
        .map_err(|_| invalid())?;
    Uuid::parse_str(raw.trim()).map_err(|_| invalid())
}
