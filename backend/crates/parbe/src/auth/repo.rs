use sqlx::PgExecutor;
use uuid::Uuid;

use crate::enums::MemberRole;

#[derive(Debug, Clone, Copy)]
pub struct UserMirror<'a> {
    pub auth_user_id: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    pub email_verified: bool,
}

// Mirrors the Better Auth user into `app.users` on every authenticated request. Returns the local id.
pub async fn upsert_user(ex: impl PgExecutor<'_>, user: UserMirror<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "WITH changed AS (
             INSERT INTO app.users (auth_user_id, email, name, email_verified)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (auth_user_id) DO UPDATE
               SET email = EXCLUDED.email, name = EXCLUDED.name,
                   email_verified = EXCLUDED.email_verified
               WHERE (app.users.email, app.users.name, app.users.email_verified)
                     IS DISTINCT FROM
                     (EXCLUDED.email, EXCLUDED.name, EXCLUDED.email_verified)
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
    .fetch_one(ex)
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
