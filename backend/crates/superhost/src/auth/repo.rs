use sqlx::PgExecutor;
use uuid::Uuid;

use crate::enums::MemberRole;

#[derive(Debug, Clone, Copy)]
pub struct UserMirror<'a> {
    pub auth_user_id: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    pub email_verified: bool,
    pub phone: Option<&'a str>,
    pub phone_verified: bool,
}

pub async fn upsert_user(ex: impl PgExecutor<'_>, user: UserMirror<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "WITH changed AS (
             INSERT INTO app.users (auth_user_id, email, name, email_verified, phone, phone_verified)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (auth_user_id) DO UPDATE
               SET email = EXCLUDED.email, name = EXCLUDED.name,
                   email_verified = EXCLUDED.email_verified,
                   phone = EXCLUDED.phone, phone_verified = EXCLUDED.phone_verified
               WHERE (app.users.email, app.users.name, app.users.email_verified,
                      app.users.phone, app.users.phone_verified)
                     IS DISTINCT FROM
                     (EXCLUDED.email, EXCLUDED.name, EXCLUDED.email_verified,
                      EXCLUDED.phone, EXCLUDED.phone_verified)
             RETURNING id
         )
         SELECT id FROM changed
         UNION ALL
         SELECT id FROM app.users WHERE auth_user_id = $1
         LIMIT 1",
    )
    .bind(user.auth_user_id)
    .bind(user.email)
    .bind(user.name)
    .bind(user.email_verified)
    .bind(user.phone)
    .bind(user.phone_verified)
    .fetch_one(ex)
    .await
}

pub async fn storefront_role(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<MemberRole>> {
    sqlx::query_scalar(
        "SELECT m.role
           FROM app.members m
           JOIN app.organizations o ON o.id = m.org_id
          WHERE m.org_id = $1 AND m.user_id = $2 AND o.is_storefront AND NOT o.is_personal",
    )
    .bind(org_id)
    .bind(user_id)
    .fetch_optional(ex)
    .await
}

pub async fn membership_role(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<MemberRole>> {
    sqlx::query_scalar("SELECT role FROM app.members WHERE org_id = $1 AND user_id = $2")
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(ex)
        .await
}

pub async fn has_open_cleaning_task(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM app.cleaning_tasks
             WHERE org_id = $1 AND assignee_user_id = $2 AND property_id = $3 AND status <> 'done'
         )",
    )
    .bind(org_id)
    .bind(user_id)
    .bind(property_id)
    .fetch_one(ex)
    .await
}
