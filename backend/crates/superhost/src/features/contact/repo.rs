use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::ContactStatus;

pub struct NewContact<'a> {
    pub org_id: Uuid,
    pub name: &'a str,
    pub email: &'a str,
    pub phone: Option<&'a str>,
    pub subject: &'a str,
    pub message: &'a str,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ContactRow {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub subject: String,
    pub message: String,
    pub status: ContactStatus,
    pub handled_by: Option<Uuid>,
    pub handled_by_name: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

pub async fn insert(ex: impl PgExecutor<'_>, input: &NewContact<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.contact_messages (org_id, name, email, phone, subject, message)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(input.org_id)
    .bind(input.name)
    .bind(input.email)
    .bind(input.phone)
    .bind(input.subject)
    .bind(input.message)
    .fetch_one(ex)
    .await
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    status: Option<ContactStatus>,
    after: Option<(OffsetDateTime, Uuid)>,
    fetch: i64,
) -> sqlx::Result<Vec<ContactRow>> {
    let (after_at, after_id) = match after {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(
        "SELECT m.id, m.name, m.email, m.phone, m.subject, m.message, m.status,
                m.handled_by, u.name AS handled_by_name, m.created_at, m.updated_at
           FROM app.contact_messages m
           LEFT JOIN app.users u ON u.id = m.handled_by
          WHERE m.org_id = $1
            AND ($2::app.contact_status IS NULL OR m.status = $2)
            AND ($3::timestamptz IS NULL OR (m.created_at, m.id) < ($3, $4))
          ORDER BY m.created_at DESC, m.id DESC
          LIMIT $5",
    )
    .bind(org_id)
    .bind(status)
    .bind(after_at)
    .bind(after_id)
    .bind(fetch)
    .fetch_all(ex)
    .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ContactRow>> {
    sqlx::query_as(
        "SELECT m.id, m.name, m.email, m.phone, m.subject, m.message, m.status,
                m.handled_by, u.name AS handled_by_name, m.created_at, m.updated_at
           FROM app.contact_messages m
           LEFT JOIN app.users u ON u.id = m.handled_by
          WHERE m.org_id = $1 AND m.id = $2
            FOR UPDATE OF m",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ContactRow>> {
    sqlx::query_as(
        "SELECT m.id, m.name, m.email, m.phone, m.subject, m.message, m.status,
                m.handled_by, u.name AS handled_by_name, m.created_at, m.updated_at
           FROM app.contact_messages m
           LEFT JOIN app.users u ON u.id = m.handled_by
          WHERE m.org_id = $1 AND m.id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn update_status(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    status: ContactStatus,
    handled_by: Option<Uuid>,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.contact_messages
            SET status = $3, handled_by = $4
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(status)
    .bind(handled_by)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct ContactWindow {
    pub in_hour: i64,
    pub burst_wait: Option<f64>,
    pub hour_wait: Option<f64>,
}

pub async fn window(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: &str,
) -> sqlx::Result<ContactWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_hour,
                EXTRACT(EPOCH FROM (max(created_at) FILTER (WHERE created_at > now() - interval '60 seconds')
                                    + interval '60 seconds' - now()))::float8 AS burst_wait,
                EXTRACT(EPOCH FROM ((array_agg(created_at ORDER BY created_at DESC))[5]
                                    + interval '1 hour' - now()))::float8 AS hour_wait
           FROM app.contact_messages
          WHERE org_id = $1 AND email = $2 AND created_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .bind(email)
    .fetch_one(ex)
    .await
}
