use sqlx::PgExecutor;
use uuid::Uuid;

use crate::enums::MemberRole;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MembershipRow {
    pub org_id: Uuid,
    pub org_name: String,
    pub role: MemberRole,
}

pub async fn memberships(
    ex: impl PgExecutor<'_>,
    user_id: Uuid,
) -> sqlx::Result<Vec<MembershipRow>> {
    sqlx::query_as(
        "SELECT o.id AS org_id, o.name AS org_name, m.role
           FROM app.members m
           JOIN app.organizations o ON o.id = m.org_id
          WHERE m.user_id = $1
          ORDER BY o.name, o.id",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await
}

pub async fn pending_invitation_count(ex: impl PgExecutor<'_>, email: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.invitations WHERE status = 'pending' AND email = $1",
    )
    .bind(email)
    .fetch_one(ex)
    .await
}
