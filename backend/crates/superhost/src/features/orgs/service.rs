use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_domain::ApiError;
use uuid::Uuid;

use super::dto::{
    EmailStatus, InvitationContact, InvitationInput, InvitationView, InviteResult, MemberPatch,
    MemberView, OrgPatch, OrgView, ResendResult, UserRef,
};
use super::{error, repo};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{InvitationStatus, MemberRole};
use crate::error::AppError;
use crate::features::notifications::{self, service::Context};
use crate::features::{cleaning, maintenance};

const OWNER_ONLY: &[MemberRole] = &[MemberRole::Owner];
const OWNER_OR_ADMIN: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin];
const RESENDS_PER_HOUR: i64 = 3;
const OWNER_OR_MANAGER: &[MemberRole] =
    &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn get_org(db: &PgPool, actor: &Actor) -> Result<OrgView, AppError> {
    let row = repo::org(db, actor.org_id).await?.ok_or_else(not_found)?;
    Ok(org_view(row, actor.role))
}

pub async fn default_currency(db: &PgPool, org_id: Uuid) -> Result<String, AppError> {
    let row = repo::org(db, org_id).await?.ok_or_else(not_found)?;
    Ok(row.default_currency)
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

pub async fn list_members(
    db: &PgPool,
    actor: &Actor,
    role: Option<MemberRole>,
) -> Result<Vec<MemberView>, AppError> {
    require_role(actor, OWNER_OR_MANAGER)?;
    let rows = repo::members(db, actor.org_id, role).await?;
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
    cleaning::service::unassign_user(&mut tx, org, current.user_id).await?;
    maintenance::service::unassign_user(&mut tx, org, current.user_id).await?;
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
    require_role(actor, OWNER_OR_MANAGER)?;
    let rows = repo::pending_invitations(db, actor.org_id).await?;
    Ok(rows.into_iter().map(invitation_view).collect())
}

pub async fn storefront_org_id(db: &PgPool) -> Result<Option<Uuid>, AppError> {
    Ok(repo::storefront_org_id(db).await?)
}

pub async fn create_invitation(
    db: &PgPool,
    ctx: &Context<'_>,
    actor: &Actor,
    input: InvitationInput,
) -> Result<InviteResult, AppError> {
    require_role(actor, OWNER_OR_MANAGER)?;
    let contact = input.normalized_contact()?;
    if matches!(input.role, MemberRole::Owner | MemberRole::Admin) {
        require_role(actor, OWNER_ONLY)?;
    }
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let known = match &contact {
        InvitationContact::Email(email) => repo::user_by_email(&mut *tx, email).await?,
        InvitationContact::Phone(phone) => repo::user_by_phone(&mut *tx, phone).await?,
    };
    if let Some(user) = known
        && repo::member_of_user(&mut *tx, org, user.id)
            .await?
            .is_some()
    {
        return Err(error::already_member());
    }
    let verified = match &contact {
        InvitationContact::Email(_) => known.is_some_and(|user| user.email_verified),
        InvitationContact::Phone(_) => known.is_some_and(|user| user.phone_verified),
    };
    let contact_json = contact_json(&contact, input.role);
    let result = match known.filter(|_| verified).map(|user| user.id) {
        Some(user_id) => {
            let member_id = repo::insert_member(&mut *tx, org, user_id, input.role)
                .await?
                .ok_or_else(error::already_member)?;
            audit::write(
                &mut tx,
                org,
                Some(actor.user_id),
                Change {
                    action: "member.add",
                    entity_type: "member",
                    entity_id: Some(member_id),
                    before: None,
                    after: Some(contact_json),
                },
            )
            .await?;
            let member = repo::member(&mut *tx, org, member_id)
                .await?
                .ok_or_else(not_found)?;
            InviteResult::MemberAdded {
                member: member_view(member),
            }
        }
        None => {
            if repo::pending_invitation_exists(
                &mut *tx,
                org,
                contact.as_email(),
                contact.as_phone(),
            )
            .await?
            {
                return Err(error::invitation_pending());
            }
            let invitation_id = repo::insert_invitation(
                &mut *tx,
                org,
                contact.as_email(),
                contact.as_phone(),
                input.role,
                actor.user_id,
            )
            .await?;
            audit::write(
                &mut tx,
                org,
                Some(actor.user_id),
                Change {
                    action: "invitation.create",
                    entity_type: "invitation",
                    entity_id: Some(invitation_id),
                    before: None,
                    after: Some(contact_json),
                },
            )
            .await?;
            let row = repo::invitation(&mut *tx, org, invitation_id)
                .await?
                .ok_or_else(not_found)?;
            InviteResult::Invited {
                invitation: invitation_view(row),
                email_status: None,
                sms_status: None,
            }
        }
    };
    tx.commit().await?;

    let InviteResult::Invited { invitation, .. } = result else {
        return Ok(result);
    };
    let status = if let Some(email) = invitation.email.as_deref() {
        send_invitation_email(db, ctx, org, email, invitation.role).await
    } else if let Some(phone) = invitation.phone.as_deref() {
        send_invitation_sms(db, ctx, org, phone, invitation.role, invitation.id).await
    } else {
        EmailStatus::Failed
    };
    if invitation.email.is_some() {
        Ok(InviteResult::Invited {
            invitation,
            email_status: Some(status),
            sms_status: None,
        })
    } else {
        Ok(InviteResult::Invited {
            invitation,
            email_status: None,
            sms_status: Some(status),
        })
    }
}

pub async fn resend_invitation(
    db: &PgPool,
    ctx: &Context<'_>,
    actor: &Actor,
    invitation_id: Uuid,
) -> Result<ResendResult, AppError> {
    require_role(actor, OWNER_OR_MANAGER)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let invitation = repo::invitation_for_update(&mut *tx, org, invitation_id)
        .await?
        .ok_or_else(not_found)?;
    if invitation.status != InvitationStatus::Pending {
        return Err(ApiError::business_rule(
            "invitation_not_pending",
            "Only a pending invitation can be sent again.",
        )
        .into());
    }
    let window = repo::resends_in_last_hour(&mut *tx, org, invitation_id).await?;
    if window.in_hour >= RESENDS_PER_HOUR {
        let seconds = notifications::otp::retry_seconds(window.wait.unwrap_or(3600.0));
        return Err(notifications::error::rate_limited(
            seconds,
            "This invitation was sent three times this hour. Try again later.",
        ));
    }
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "invitation.resend",
            entity_type: "invitation",
            entity_id: Some(invitation_id),
            before: None,
            after: Some(json!({
                "email": invitation.email,
                "phone": invitation.phone,
                "role": invitation.role,
            })),
        },
    )
    .await?;
    tx.commit().await?;

    if let Some(email) = invitation.email.as_deref() {
        let status = send_invitation_email(db, ctx, org, email, invitation.role).await;
        return Ok(ResendResult {
            email_status: Some(status),
            sms_status: None,
        });
    }
    let status = match invitation.phone.as_deref() {
        Some(phone) => {
            send_invitation_sms(db, ctx, org, phone, invitation.role, invitation_id).await
        }
        None => EmailStatus::Failed,
    };
    Ok(ResendResult {
        email_status: None,
        sms_status: Some(status),
    })
}

async fn send_invitation_sms(
    db: &PgPool,
    ctx: &Context<'_>,
    org: Uuid,
    to: &str,
    role: MemberRole,
    invitation_id: Uuid,
) -> EmailStatus {
    let org_name = match repo::org(db, org).await {
        Ok(Some(row)) => row.name,
        Ok(None) | Err(_) => {
            tracing::error!("could not read the org name for an invitation SMS");
            return EmailStatus::Failed;
        }
    };
    let status = notifications::service::send_staff_invitation_sms(
        ctx,
        org,
        &org_name,
        to,
        role,
        invitation_id,
    )
    .await;
    EmailStatus::from_notification(status)
}

async fn send_invitation_email(
    db: &PgPool,
    ctx: &Context<'_>,
    org: Uuid,
    to: &str,
    role: MemberRole,
) -> EmailStatus {
    let org_name = match repo::org(db, org).await {
        Ok(Some(row)) => row.name,
        Ok(None) | Err(_) => {
            tracing::error!("could not read the org name for an invitation email");
            return EmailStatus::Failed;
        }
    };
    let status = notifications::service::send_staff_invitation(ctx, org, &org_name, to, role).await;
    EmailStatus::from_notification(status)
}

pub async fn revoke_invitation(
    db: &PgPool,
    actor: &Actor,
    invitation_id: Uuid,
) -> Result<(), AppError> {
    require_role(actor, OWNER_OR_MANAGER)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let (email, phone) = repo::revoke_invitation(&mut *tx, org, invitation_id)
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
            before: Some(json!({ "email": email, "phone": phone, "status": "pending" })),
            after: Some(json!({ "status": "revoked" })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn accept_pending_invitations(
    conn: &mut PgConnection,
    user_id: Uuid,
    email: &str,
    email_verified: bool,
    phone: Option<&str>,
    phone_verified: bool,
) -> Result<Vec<Uuid>, AppError> {
    let pending = repo::pending_invitations_for_contact(
        &mut *conn,
        email,
        email_verified,
        phone,
        phone_verified,
    )
    .await?;
    let mut joined = Vec::with_capacity(pending.len());
    for (invitation_id, org_id, role) in pending {
        repo::insert_member(&mut *conn, org_id, user_id, role).await?;
        repo::mark_invitation_accepted(&mut *conn, invitation_id).await?;
        audit::write(
            conn,
            org_id,
            Some(user_id),
            Change {
                action: "invitation.accept",
                entity_type: "invitation",
                entity_id: Some(invitation_id),
                before: Some(json!({ "status": "pending" })),
                after: Some(json!({ "status": "accepted" })),
            },
        )
        .await?;
        joined.push(org_id);
    }
    Ok(joined)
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
        is_personal: row.is_personal,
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

fn contact_json(contact: &InvitationContact, role: MemberRole) -> Value {
    match contact {
        InvitationContact::Email(email) => json!({ "email": email, "role": role }),
        InvitationContact::Phone(phone) => json!({ "phone": phone, "role": role }),
    }
}

fn invitation_view(row: repo::InvitationRow) -> InvitationView {
    InvitationView {
        id: row.id,
        email: row.email,
        phone: row.phone,
        role: row.role,
        status: row.status,
        invited_by: UserRef {
            user_id: row.invited_by_user_id,
            name: row.invited_by_name,
        },
        created_at: row.created_at,
    }
}
