use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::dto::PhotoView;
use crate::enums::PropertyKind;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BookableProperty {
    pub property_id: Uuid,
    pub listing_id: Uuid,
    pub slug: String,
    pub kind: PropertyKind,
    pub timezone: String,
    pub max_guests: i16,
    pub min_nights: i16,
    pub max_nights: i16,
    pub check_in_time: time::Time,
    pub check_out_time: time::Time,
    pub nightly_price_minor: i64,
    pub currency: String,
}

pub async fn bookable_property(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    slug: &str,
) -> sqlx::Result<Option<BookableProperty>> {
    sqlx::query_as(
        "SELECT p.id AS property_id, l.id AS listing_id, p.slug, p.kind, p.timezone,
                p.max_guests, p.min_nights, p.max_nights, p.check_in_time, p.check_out_time,
                l.nightly_price_minor, l.currency
           FROM app.properties p
           JOIN app.listings l ON l.property_id = p.id AND l.org_id = p.org_id
                              AND l.channel = 'direct' AND l.status = 'active'
          WHERE p.org_id = $1 AND p.slug = $2
            AND p.published_at IS NOT NULL AND p.archived_at IS NULL
          ORDER BY l.created_at, l.id
          LIMIT 1",
    )
    .bind(org_id)
    .bind(slug)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BookingSchedule {
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub same_day: bool,
}

pub async fn booking_schedule(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<BookingSchedule>> {
    sqlx::query_as(
        "SELECT to_char(start_time, 'HH24:MI') AS start_time,
                to_char(end_time, 'HH24:MI') AS end_time, same_day
           FROM app.reservations
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

pub async fn cover_photo(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Option<PhotoView>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT url, caption FROM app.uploads
          WHERE org_id = $1 AND entity_type = 'property' AND entity_id = $2
            AND kind = 'image' AND is_public
          ORDER BY position, created_at
          LIMIT 1",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_optional(ex)
    .await?;
    Ok(row.map(|(url, caption)| PhotoView { url, caption }))
}

pub async fn open_requests(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.reservations
          WHERE org_id = $1 AND guest_user_id = $2 AND source = 'website'
            AND status = 'tentative' AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .bind(guest_user_id)
    .fetch_one(ex)
    .await
}

pub async fn creates_since(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
    since: OffsetDateTime,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.reservations
          WHERE org_id = $1 AND guest_user_id = $2 AND source = 'website'
            AND created_at > $3",
    )
    .bind(org_id)
    .bind(guest_user_id)
    .bind(since)
    .fetch_one(ex)
    .await
}

pub async fn oldest_create_since(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
    since: OffsetDateTime,
) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar(
        "SELECT min(created_at) FROM app.reservations
          WHERE org_id = $1 AND guest_user_id = $2 AND source = 'website' AND created_at > $3",
    )
    .bind(org_id)
    .bind(guest_user_id)
    .bind(since)
    .fetch_one(ex)
    .await
}

pub async fn today_in(ex: impl PgExecutor<'_>, timezone: &str) -> sqlx::Result<Option<Date>> {
    sqlx::query_scalar("SELECT (now() AT TIME ZONE $1)::date")
        .bind(timezone)
        .fetch_one(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PropertyInfo {
    pub slug: String,
    pub kind: PropertyKind,
    pub name: String,
    pub public_title: String,
    pub neighbourhood: String,
    pub city: String,
    pub region: String,
    pub country_code: Option<String>,
    pub check_in_time: String,
    pub check_out_time: String,
    pub address_line1: String,
    pub postal_code: String,
}

pub async fn property_info(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Option<PropertyInfo>> {
    sqlx::query_as(
        "SELECT coalesce(p.slug, '') AS slug, p.kind, p.name, p.public_title,
                p.neighbourhood, p.city, p.region, p.country_code,
                to_char(p.check_in_time, 'HH24:MI') AS check_in_time,
                to_char(p.check_out_time, 'HH24:MI') AS check_out_time,
                p.address_line1, p.postal_code
           FROM app.properties p
          WHERE p.org_id = $1 AND p.id = $2",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_optional(ex)
    .await
}
