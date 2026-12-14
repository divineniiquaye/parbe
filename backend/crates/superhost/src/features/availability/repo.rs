use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{CalendarSource, Channel, ReservationStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StayRow {
    pub property_id: Uuid,
    pub id: Uuid,
    pub listing_id: Uuid,
    pub channel: Channel,
    pub source: CalendarSource,
    pub status: ReservationStatus,
    pub guest_name: String,
    pub check_in: Date,
    pub check_out: Date,
    pub booking_ref: Option<String>,
    pub hold_expires_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BlockSpanRow {
    pub property_id: Uuid,
    pub id: Uuid,
    pub listing_id: Uuid,
    pub channel: Channel,
    pub source: CalendarSource,
    pub starts_on: Date,
    pub ends_on: Date,
    pub reason: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TimelinePropertyRow {
    pub id: Uuid,
    pub name: String,
    pub published: bool,
}

pub async fn stays(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<StayRow>> {
    stays_in(ex, org_id, &[property_id], from, to).await
}

pub async fn stays_in(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_ids: &[Uuid],
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<StayRow>> {
    sqlx::query_as(
        "SELECT r.property_id, r.id, r.listing_id, l.channel, r.source, r.status, r.guest_name,
                r.check_in, r.check_out, r.booking_ref, r.hold_expires_at
           FROM app.reservations r
           JOIN app.listings l ON l.id = r.listing_id
          WHERE r.org_id = $1 AND r.property_id = ANY($2)
            AND r.status <> 'cancelled'
            AND NOT (r.source = 'website' AND r.status = 'tentative'
                     AND r.hold_expires_at <= clock_timestamp())
            AND r.stay && daterange($3::date, $4::date, '[)')
          ORDER BY r.check_in, r.id",
    )
    .bind(org_id)
    .bind(property_ids)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

pub async fn blocks(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<BlockSpanRow>> {
    blocks_in(ex, org_id, &[property_id], from, to).await
}

pub async fn blocks_in(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_ids: &[Uuid],
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<BlockSpanRow>> {
    sqlx::query_as(
        "SELECT b.property_id, b.id, b.listing_id, l.channel, b.source, b.starts_on, b.ends_on,
                b.reason
           FROM app.blocks b
           JOIN app.listings l ON l.id = b.listing_id
          WHERE b.org_id = $1 AND b.property_id = ANY($2)
            AND b.span && daterange($3::date, $4::date, '[)')
          ORDER BY b.starts_on, b.id",
    )
    .bind(org_id)
    .bind(property_ids)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

pub async fn timeline_properties(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_ids: &[Uuid],
) -> sqlx::Result<Vec<TimelinePropertyRow>> {
    if property_ids.is_empty() {
        sqlx::query_as(
            "SELECT p.id, p.name, (p.published_at IS NOT NULL) AS published
               FROM app.properties p
              WHERE p.org_id = $1 AND p.archived_at IS NULL
              ORDER BY p.name, p.id",
        )
        .bind(org_id)
        .fetch_all(ex)
        .await
    } else {
        sqlx::query_as(
            "SELECT p.id, p.name, (p.published_at IS NOT NULL) AS published
               FROM app.properties p
              WHERE p.org_id = $1 AND p.id = ANY($2)
              ORDER BY p.name, p.id",
        )
        .bind(org_id)
        .bind(property_ids)
        .fetch_all(ex)
        .await
    }
}
