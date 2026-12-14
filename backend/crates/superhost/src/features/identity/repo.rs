use sqlx::PgExecutor;
use uuid::Uuid;

use crate::enums::MemberRole;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MembershipRow {
    pub org_id: Uuid,
    pub org_name: String,
    pub role: MemberRole,
    pub is_personal: bool,
}

pub async fn storefront_memberships(
    ex: impl PgExecutor<'_>,
    user_id: Uuid,
) -> sqlx::Result<Vec<MembershipRow>> {
    sqlx::query_as(
        "SELECT o.id AS org_id, o.name AS org_name, m.role, o.is_personal
           FROM app.members m
           JOIN app.organizations o ON o.id = m.org_id
          WHERE m.user_id = $1 AND o.is_storefront AND NOT o.is_personal",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await
}

pub async fn pending_invitation_count(
    ex: impl PgExecutor<'_>,
    email: &str,
    email_verified: bool,
    phone: Option<&str>,
    phone_verified: bool,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*)
           FROM app.invitations i
           JOIN app.organizations o ON o.id = i.org_id
          WHERE i.status = 'pending' AND o.is_storefront AND NOT o.is_personal
            AND (($1::boolean AND i.email = $2)
                 OR ($3::boolean AND i.phone = $4))",
    )
    .bind(email_verified)
    .bind(email)
    .bind(phone_verified)
    .bind(phone)
    .fetch_one(ex)
    .await
}

pub async fn open_request_count(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.reservations
          WHERE org_id = $1 AND guest_user_id = $2
            AND source = 'website' AND status = 'tentative'
            AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .bind(guest_user_id)
    .fetch_one(ex)
    .await
}
