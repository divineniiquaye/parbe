use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use uuid::Uuid;

use super::dto::{InvitationInput, InvitationView, MemberPatch, MemberView, OrgPatch, OrgView};
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiJson;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/org", get(get_org).patch(patch_org))
        .route("/org/members", get(list_members))
        .route(
            "/org/members/{member_id}",
            axum::routing::patch(patch_member).delete(delete_member),
        )
        .route(
            "/org/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route(
            "/org/invitations/{invitation_id}",
            delete(revoke_invitation),
        )
}

async fn get_org(State(state): State<AppState>, actor: Actor) -> Result<Json<OrgView>, AppError> {
    Ok(Json(service::get_org(state.pool()?, &actor).await?))
}

async fn patch_org(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(patch): ApiJson<OrgPatch>,
) -> Result<Json<OrgView>, AppError> {
    Ok(Json(
        service::update_org(state.pool()?, &actor, patch).await?,
    ))
}

async fn list_members(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<serde_json::Value>, AppError> {
    let rows = service::list_members(state.pool()?, &actor).await?;
    Ok(Json(
        serde_json::json!({ "data": rows, "nextCursor": null }),
    ))
}

async fn patch_member(
    State(state): State<AppState>,
    actor: Actor,
    Path(member_id): Path<Uuid>,
    ApiJson(patch): ApiJson<MemberPatch>,
) -> Result<Json<MemberView>, AppError> {
    Ok(Json(
        service::update_member_role(state.pool()?, &actor, member_id, patch).await?,
    ))
}

async fn delete_member(
    State(state): State<AppState>,
    actor: Actor,
    Path(member_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    service::remove_member(state.pool()?, &actor, member_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_invitations(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<serde_json::Value>, AppError> {
    let rows = service::list_invitations(state.pool()?, &actor).await?;
    Ok(Json(
        serde_json::json!({ "data": rows, "nextCursor": null }),
    ))
}

async fn create_invitation(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<InvitationInput>,
) -> Result<(StatusCode, Json<InvitationView>), AppError> {
    let view = service::create_invitation(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn revoke_invitation(
    State(state): State<AppState>,
    actor: Actor,
    Path(invitation_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    service::revoke_invitation(state.pool()?, &actor, invitation_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
