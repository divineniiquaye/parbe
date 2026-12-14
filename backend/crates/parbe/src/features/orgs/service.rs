use parbe_domain::ApiError;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::dto::{InvitationInput, InvitationView, MemberPatch, MemberView, OrgPatch, OrgView};
use super::{error, repo};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{InvitationStatus, MemberRole};
use crate::error::AppError;

const OWNER_ONLY: &[MemberRole] = &[MemberRole::Owner];
const OWNER_OR_ADMIN: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn get_org(db: &PgPool, actor: &Actor) -> Result<OrgView, AppError> {
    let row = repo::org(db, actor.org_id).await?.ok_or_else(not_found)?;
    Ok(org_view(row, actor.role))
}

pub async fn update_org(db: &PgPool, actor: &Actor, patch: OrgPatch) -> Result<OrgView, AppError> {
    require_role(actor, OWNER_ONLY)?;
    patch.validate()?;

    let mut tx = db.begin().await?;
    let before = repo::org(&mut *tx, actor.org_id)
        .await?
        .ok_or_else(not_found)?;
    let after = repo::update_org(
        &mut *tx,
        actor.org_id,
        patch.name.as_deref().map(str::trim),
        patch.default_currency.as_deref(),
        patch.timezone.as_deref(),
    )
    .await?;
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "org.update",
            entity_type: "organization",
            entity_id: Some(actor.org_id),
            before: Some(org_snapshot(&before)),
            after: Some(org_snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(org_view(after, actor.role))
}

pub async fn list_members(db: &PgPool, actor: &Actor) -> Result<Vec<MemberView>, AppError> {
    require_role(actor, OWNER_OR_ADMIN)?;
    let rows = repo::members(db, actor.org_id).await?;
    Ok(rows.into_iter().map(member_view).collect())
}

pub async fn update_member_role(
    db: &PgPool,
    actor: &Actor,
    member_id: Uuid,
    patch: MemberPatch,
) -> Result<MemberView, AppError> {
    require_role(actor, OWNER_OR_ADMIN)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let current = repo::member(&mut *tx, org, member_id)
        .await?
        .ok_or_else(not_found)?;
    // An admin manages members only: owners and admins are changed by an owner.
    if actor.role == MemberRole::Admin
        && (matches!(current.role, MemberRole::Owner | MemberRole::Admin)
            || matches!(patch.role, MemberRole::Owner | MemberRole::Admin))
    {
        return Err(ApiError::forbidden().into());
    }
    if current.role == MemberRole::Owner && patch.role != MemberRole::Owner {
        ensure_not_last_owner(&mut tx, org).await?;
    }
    if current.role != patch.role {
        repo::set_member_role(&mut *tx, org, member_id, patch.role).await?;
        audit::write(
            &mut tx,
            org,
            Some(actor.user_id),
            Change {
                action: "member.update_role",
                entity_type: "member",
                entity_id: Some(member_id),
                before: Some(json!({ "role": current.role })),
                after: Some(json!({ "role": patch.role })),
            },
        )
        .await?;
    }
    let updated = repo::member(&mut *tx, org, member_id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(member_view(updated))
}

pub async fn remove_member(db: &PgPool, actor: &Actor, member_id: Uuid) -> Result<(), AppError> {
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let current = repo::member(&mut *tx, org, member_id)
        .await?
        .ok_or_else(not_found)?;

    // Anyone may leave the org; removing someone else needs an owner or an admin.
    let is_self = current.user_id == actor.user_id;
    if !is_self {
        require_role(actor, OWNER_OR_ADMIN)?;
        if actor.role == MemberRole::Admin
            && matches!(current.role, MemberRole::Owner | MemberRole::Admin)
        {
            return Err(ApiError::forbidden().into());
        }
    }
    if current.role == MemberRole::Owner {
        ensure_not_last_owner(&mut tx, org).await?;
    }

    repo::delete_member(&mut *tx, org, member_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "member.remove",
            entity_type: "member",
            entity_id: Some(member_id),
            before: Some(
                json!({ "userId": current.user_id, "email": current.email, "role": current.role }),
            ),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_invitations(db: &PgPool, actor: &Actor) -> Result<Vec<InvitationView>, AppError> {
    require_role(actor, OWNER_OR_ADMIN)?;
    let rows = repo::pending_invitations(db, actor.org_id).await?;
    Ok(rows.into_iter().map(invitation_view).collect())
}

// Records the invitation. No email is sent: the invitee joins the org when they sign in with this address and a
// verified email (see `accept_pending_invitations`). Sending the invitation is an extension point.
pub async fn create_invitation(
    db: &PgPool,
    actor: &Actor,
    input: InvitationInput,
) -> Result<InvitationView, AppError> {
    require_role(actor, OWNER_OR_ADMIN)?;
    // An admin invites members only; owners and admins are granted by an owner.
    if actor.role == MemberRole::Admin && input.role != MemberRole::Member {
        return Err(ApiError::forbidden().into());
    }
    let email = input.email()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    if repo::member_exists_by_email(&mut *tx, org, &email).await? {
        return Err(error::already_member());
    }
    if repo::pending_exists(&mut *tx, org, &email).await? {
        return Err(error::invitation_pending());
    }
    let id = repo::insert_invitation(&mut *tx, org, &email, input.role, actor.user_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "invitation.create",
            entity_type: "invitation",
            entity_id: Some(id),
            before: None,
            after: Some(json!({ "email": email, "role": input.role })),
        },
    )
    .await?;
    let row = repo::invitation(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(invitation_view(row))
}

pub async fn revoke_invitation(
    db: &PgPool,
    actor: &Actor,
    invitation_id: Uuid,
) -> Result<(), AppError> {
    require_role(actor, OWNER_OR_ADMIN)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let email = repo::revoke_invitation(&mut *tx, org, invitation_id)
        .await?
        .ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "invitation.revoke",
            entity_type: "invitation",
            entity_id: Some(invitation_id),
            before: Some(json!({ "email": email, "status": "pending" })),
            after: Some(json!({ "status": InvitationStatus::Revoked })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

// Called at sign-in by the identity feature, inside its transaction, for a user whose email is verified.
pub async fn accept_pending_invitations(
    conn: &mut PgConnection,
    user_id: Uuid,
    email: &str,
) -> Result<(), AppError> {
    let pending = repo::pending_for_email(&mut *conn, email).await?;
    for invitation in pending {
        repo::insert_member(&mut *conn, invitation.org_id, user_id, invitation.role).await?;
        repo::mark_accepted(&mut *conn, invitation.id).await?;
        audit::write(
            conn,
            invitation.org_id,
            Some(user_id),
            Change {
                action: "invitation.accept",
                entity_type: "invitation",
                entity_id: Some(invitation.id),
                before: Some(json!({ "status": "pending" })),
                after: Some(
                    json!({ "status": InvitationStatus::Accepted, "role": invitation.role }),
                ),
            },
        )
        .await?;
    }
    Ok(())
}

async fn ensure_not_last_owner(conn: &mut PgConnection, org_id: Uuid) -> Result<(), AppError> {
    let owners = repo::lock_owner_ids(&mut *conn, org_id).await?;
    if owners.len() <= 1 {
        return Err(error::last_owner());
    }
    Ok(())
}

fn org_snapshot(row: &repo::OrgRow) -> Value {
    json!({
        "name": row.name,
        "defaultCurrency": row.default_currency,
        "timezone": row.timezone,
    })
}

fn org_view(row: repo::OrgRow, my_role: MemberRole) -> OrgView {
    OrgView {
        id: row.id,
        name: row.name,
        default_currency: row.default_currency,
        timezone: row.timezone,
        created_at: row.created_at,
        my_role,
    }
}

fn member_view(row: repo::MemberRow) -> MemberView {
    MemberView {
        id: row.id,
        user_id: row.user_id,
        email: row.email,
        name: row.name,
        role: row.role,
        created_at: row.created_at,
    }
}

fn invitation_view(row: repo::InvitationRow) -> InvitationView {
    InvitationView {
        id: row.id,
        email: row.email,
        role: row.role,
        status: row.status,
        invited_by_name: row.invited_by_name,
        created_at: row.created_at,
    }
}
