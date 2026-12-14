use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{InvitationStatus, MemberRole};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OrgRow {
    pub id: Uuid,
    pub name: String,
    pub is_personal: bool,
    pub default_currency: String,
    pub timezone: String,
    pub created_at: OffsetDateTime,
}

pub async fn org(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Option<OrgRow>> {
    sqlx::query_as(
        "SELECT id, name, is_personal, default_currency, timezone, created_at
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
    default_currency: Option<&str>,
    timezone: Option<&str>,
) -> sqlx::Result<OrgRow> {
    sqlx::query_as(
        "UPDATE app.organizations
            SET name = COALESCE($2, name),
                default_currency = COALESCE($3, default_currency),
                timezone = COALESCE($4, timezone)
          WHERE id = $1
      RETURNING id, name, is_personal, default_currency, timezone, created_at",
    )
    .bind(org_id)
    .bind(name)
    .bind(default_currency)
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

pub async fn members(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    role: Option<MemberRole>,
) -> sqlx::Result<Vec<MemberRow>> {
    sqlx::query_as(
        "SELECT m.id, m.user_id, u.email, u.name, m.role, m.created_at
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND ($2::app.member_role IS NULL OR m.role = $2)
          ORDER BY lower(u.email), m.id",
    )
    .bind(org_id)
    .bind(role)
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

pub async fn member_of_user(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<MemberRow>> {
    sqlx::query_as(
        "SELECT m.id, m.user_id, u.email, u.name, m.role, m.created_at
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND m.user_id = $2",
    )
    .bind(org_id)
    .bind(user_id)
    .fetch_optional(ex)
    .await
}

pub async fn insert_member(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    role: MemberRole,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, $3)
         ON CONFLICT (org_id, user_id) DO NOTHING
         RETURNING id",
    )
    .bind(org_id)
    .bind(user_id)
    .bind(role)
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
        .await
        .map(|_| ())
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
        .await
        .map(|_| ())
}

pub async fn lock_owner_ids(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1 AND role = 'owner' FOR UPDATE")
        .bind(org_id)
        .fetch_all(ex)
        .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct KnownUser {
    pub id: Uuid,
    pub email_verified: bool,
    pub phone_verified: bool,
}

pub async fn user_by_email(
    ex: impl PgExecutor<'_>,
    email: &str,
) -> sqlx::Result<Option<KnownUser>> {
    sqlx::query_as("SELECT id, email_verified, phone_verified FROM app.users WHERE email = $1")
        .bind(email)
        .fetch_optional(ex)
        .await
}

pub async fn user_by_phone(
    ex: impl PgExecutor<'_>,
    phone: &str,
) -> sqlx::Result<Option<KnownUser>> {
    sqlx::query_as("SELECT id, email_verified, phone_verified FROM app.users WHERE phone = $1")
        .bind(phone)
        .fetch_optional(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InvitationRow {
    pub id: Uuid,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: MemberRole,
    pub status: InvitationStatus,
    pub invited_by_user_id: Uuid,
    pub invited_by_name: String,
    pub created_at: OffsetDateTime,
}

pub async fn pending_invitations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<InvitationRow>> {
    sqlx::query_as(
        "SELECT i.id, i.email, i.phone, i.role, i.status, i.invited_by AS invited_by_user_id,
                u.name AS invited_by_name, i.created_at
           FROM app.invitations i
           JOIN app.users u ON u.id = i.invited_by
          WHERE i.org_id = $1 AND i.status = 'pending'
          ORDER BY i.created_at, i.id",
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
        "SELECT i.id, i.email, i.phone, i.role, i.status, i.invited_by AS invited_by_user_id,
                u.name AS invited_by_name, i.created_at
           FROM app.invitations i
           JOIN app.users u ON u.id = i.invited_by
          WHERE i.org_id = $1 AND i.id = $2",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_optional(ex)
    .await
}

pub async fn pending_invitation_exists(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: Option<&str>,
    phone: Option<&str>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM app.invitations
              WHERE org_id = $1 AND status = 'pending'
                AND (($2::text IS NOT NULL AND email = $2)
                     OR ($3::text IS NOT NULL AND phone = $3)))",
    )
    .bind(org_id)
    .bind(email)
    .bind(phone)
    .fetch_one(ex)
    .await
}

pub async fn insert_invitation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: Option<&str>,
    phone: Option<&str>,
    role: MemberRole,
    invited_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.invitations (org_id, email, phone, role, invited_by)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(org_id)
    .bind(email)
    .bind(phone)
    .bind(role)
    .bind(invited_by)
    .fetch_one(ex)
    .await
}

pub async fn revoke_invitation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    invitation_id: Uuid,
) -> sqlx::Result<Option<(Option<String>, Option<String>)>> {
    sqlx::query_as(
        "UPDATE app.invitations SET status = 'revoked'
          WHERE org_id = $1 AND id = $2 AND status = 'pending'
      RETURNING email, phone",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_optional(ex)
    .await
}

pub async fn pending_invitations_for_contact(
    ex: impl PgExecutor<'_>,
    email: &str,
    email_verified: bool,
    phone: Option<&str>,
    phone_verified: bool,
) -> sqlx::Result<Vec<(Uuid, Uuid, MemberRole)>> {
    sqlx::query_as(
        "SELECT i.id, i.org_id, i.role
           FROM app.invitations i
           JOIN app.organizations o ON o.id = i.org_id
          WHERE i.status = 'pending' AND o.is_storefront AND NOT o.is_personal
            AND (($1::boolean AND i.email = $2)
                 OR ($3::boolean AND i.phone = $4))
          ORDER BY i.created_at, i.id
            FOR UPDATE OF i",
    )
    .bind(email_verified)
    .bind(email)
    .bind(phone_verified)
    .bind(phone)
    .fetch_all(ex)
    .await
}

pub async fn mark_invitation_accepted(
    ex: impl PgExecutor<'_>,
    invitation_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE app.invitations SET status = 'accepted', accepted_at = now() WHERE id = $1")
        .bind(invitation_id)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn storefront_org_id(ex: impl PgExecutor<'_>) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM app.organizations WHERE is_storefront")
        .fetch_optional(ex)
        .await
}

pub async fn invitation_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    invitation_id: Uuid,
) -> sqlx::Result<Option<InvitationRow>> {
    sqlx::query_as(
        "SELECT i.id, i.email, i.phone, i.role, i.status, i.invited_by AS invited_by_user_id,
                u.name AS invited_by_name, i.created_at
           FROM app.invitations i
           JOIN app.users u ON u.id = i.invited_by
          WHERE i.org_id = $1 AND i.id = $2
            FOR UPDATE OF i",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct ResendWindow {
    pub in_hour: i64,
    pub wait: Option<f64>,
}

pub async fn resends_in_last_hour(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    invitation_id: Uuid,
) -> sqlx::Result<ResendWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_hour,
                EXTRACT(EPOCH FROM ((array_agg(created_at ORDER BY created_at DESC))[3]
                                    + interval '1 hour' - now()))::float8 AS wait
           FROM app.audit_log
          WHERE org_id = $1
            AND entity_type = 'invitation' AND entity_id = $2
            AND action = 'invitation.resend'
            AND created_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .bind(invitation_id)
    .fetch_one(ex)
    .await
}
