use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::dto::BlockValues;
use crate::enums::CalendarSource;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BlockRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub listing_id: Uuid,
    pub source: CalendarSource,
    pub external_uid: Option<String>,
    pub starts_on: Date,
    pub ends_on: Date,
    pub reason: String,
    pub created_at: OffsetDateTime,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Option<Uuid>,
    from: Option<Date>,
    to: Option<Date>,
) -> sqlx::Result<Vec<BlockRow>> {
    sqlx::query_as(
        "SELECT id, property_id, listing_id, source, external_uid, starts_on, ends_on, reason, created_at
           FROM app.blocks
          WHERE org_id = $1
            AND ($2::uuid IS NULL OR property_id = $2)
            AND ($3::date IS NULL OR ends_on > $3)
            AND ($4::date IS NULL OR starts_on < $4)
          ORDER BY starts_on, id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BlockRow>> {
    sqlx::query_as(
        "SELECT id, property_id, listing_id, source, external_uid, starts_on, ends_on, reason, created_at
           FROM app.blocks WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BlockRow>> {
    sqlx::query_as(
        "SELECT id, property_id, listing_id, source, external_uid, starts_on, ends_on, reason, created_at
           FROM app.blocks WHERE org_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    v: &BlockValues,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, source, starts_on, ends_on, reason, created_by)
         VALUES ($1, $2, $3, 'manual', $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(v.listing_id)
    .bind(v.starts_on)
    .bind(v.ends_on)
    .bind(&v.reason)
    .bind(created_by)
    .fetch_one(ex)
    .await
}

pub async fn delete(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app.blocks WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .execute(ex)
        .await
        .map(|_| ())
}
