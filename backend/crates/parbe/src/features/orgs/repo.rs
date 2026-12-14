use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{InvitationStatus, MemberRole};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OrgRow {
    pub id: Uuid,
    pub name: String,
    pub default_currency: String,
    pub timezone: String,
    pub created_at: OffsetDateTime,
}

pub async fn org(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Option<OrgRow>> {
    sqlx::query_as(
        "SELECT id, name, default_currency::text AS default_currency, timezone, created_at
           FROM app.organizations WHERE id = $1",
    )
    .bind(org_id)
    .fetch_optional(ex)
    .await
}

pub async fn update_org(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    name: Option<&str>,
    currency: Option<&str>,
    timezone: Option<&str>,
) -> sqlx::Result<OrgRow> {
    sqlx::query_as(
        "UPDATE app.organizations
            SET name = COALESCE($2, name),
                default_currency = COALESCE($3::text::char(3), default_currency),
                timezone = COALESCE($4, timezone)
          WHERE id = $1
      RETURNING id, name, default_currency::text AS default_currency, timezone, created_at",
    )
    .bind(org_id)
    .bind(name)
    .bind(currency)
    .bind(timezone)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MemberRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub name: String,
    pub role: MemberRole,
    pub created_at: OffsetDateTime,
}

pub async fn members(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<MemberRow>> {
    sqlx::query_as(
        "SELECT m.id, m.user_id, u.email, u.name, m.role, m.created_at
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1
          ORDER BY m.created_at, m.id",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn member(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    member_id: Uuid,
) -> sqlx::Result<Option<MemberRow>> {
    sqlx::query_as(
        "SELECT m.id, m.user_id, u.email, u.name, m.role, m.created_at
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND m.id = $2",
    )
    .bind(org_id)
    .bind(member_id)
    .fetch_optional(ex)
    .await
}

pub async fn set_member_role(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    member_id: Uuid,
    role: MemberRole,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE app.members SET role = $3 WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(member_id)
        .bind(role)
        .execute(ex)
        .await?;
    Ok(())
}

pub async fn delete_member(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    member_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app.members WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(member_id)
        .execute(ex)
        .await?;
    Ok(())
}

// Locks the owner rows of the org, so two owners demoted at once cannot leave none.
pub async fn lock_owner_ids(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM app.members
          WHERE org_id = $1 AND role = 'owner'
          ORDER BY id
          FOR UPDATE",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn member_exists_by_email(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM app.members m
             JOIN app.users u ON u.id = m.user_id
             WHERE m.org_id = $1 AND u.email = $2)",
    )
    .bind(org_id)
    .bind(email)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InvitationRow {
    pub id: Uuid,
    pub email: String,
    pub role: MemberRole,
    pub status: InvitationStatus,
    pub invited_by_name: String,
    pub created_at: OffsetDateTime,
}

pub async fn pending_invitations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<InvitationRow>> {
    sqlx::query_as(
        "SELECT i.id, i.email, i.role, i.status, u.name AS invited_by_name, i.created_at
           FROM app.invitations i
           JOIN app.users u ON u.id = i.invited_by
          WHERE i.org_id = $1 AND i.status = 'pending'
          ORDER BY i.created_at DESC, i.id",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn invitation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    invitation_id: Uuid,
) -> sqlx::Result<Option<InvitationRow>> {
    sqlx::query_as(
        "SELECT i.id, i.email, i.role, i.status, u.name AS invited_by_name, i.created_at
           FROM app.invitations i
           JOIN app.users u ON u.id = i.invited_by
          WHERE i.org_id = $1 AND i.id = $2",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_optional(ex)
    .await
}

pub async fn pending_exists(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM app.invitations
              WHERE org_id = $1 AND email = $2 AND status = 'pending')",
    )
    .bind(org_id)
    .bind(email)
    .fetch_one(ex)
    .await
}

pub async fn insert_invitation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: &str,
    role: MemberRole,
    invited_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(org_id)
    .bind(email)
    .bind(role)
    .bind(invited_by)
    .fetch_one(ex)
    .await
}

// Returns the address of the revoked invitation, or None when it is not pending in this org.
pub async fn revoke_invitation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    invitation_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "UPDATE app.invitations
            SET status = 'revoked'
          WHERE org_id = $1 AND id = $2 AND status = 'pending'
      RETURNING email",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct PendingForEmail {
    pub id: Uuid,
    pub org_id: Uuid,
    pub role: MemberRole,
}

pub async fn pending_for_email(
    ex: impl PgExecutor<'_>,
    email: &str,
) -> sqlx::Result<Vec<PendingForEmail>> {
    sqlx::query_as(
        "SELECT id, org_id, role FROM app.invitations
          WHERE status = 'pending' AND email = $1
          ORDER BY created_at, id
          FOR UPDATE",
    )
    .bind(email)
    .fetch_all(ex)
    .await
}

pub async fn mark_accepted(ex: impl PgExecutor<'_>, invitation_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.invitations
            SET status = 'accepted', accepted_at = now()
          WHERE id = $1",
    )
    .bind(invitation_id)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn insert_member(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    role: MemberRole,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.members (org_id, user_id, role)
         VALUES ($1, $2, $3)
         ON CONFLICT (org_id, user_id) DO NOTHING",
    )
    .bind(org_id)
    .bind(user_id)
    .bind(role)
    .execute(ex)
    .await?;
    Ok(())
}
