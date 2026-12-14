use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{Channel, ReservationStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SummaryRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub channel: Channel,
    pub guest_name: String,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub status: ReservationStatus,
    pub guest_user_id: Option<Uuid>,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
}

pub async fn check_ins(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<SummaryRow>> {
    sqlx::query_as(
        "SELECT r.id, r.property_id, p.name AS property_name, l.channel, r.guest_name, r.guest_count,
                r.check_in, r.check_out, r.status, r.guest_user_id, r.guest_email, r.guest_phone
           FROM app.reservations r
           JOIN app.listings l ON l.id = r.listing_id
           JOIN app.properties p ON p.id = r.property_id
          WHERE r.org_id = $1 AND r.status <> 'cancelled' AND r.check_in = $2
          ORDER BY p.name, r.id",
    )
    .bind(org_id)
    .bind(day)
    .fetch_all(ex)
    .await
}

pub async fn check_outs(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<SummaryRow>> {
    sqlx::query_as(
        "SELECT r.id, r.property_id, p.name AS property_name, l.channel, r.guest_name, r.guest_count,
                r.check_in, r.check_out, r.status, r.guest_user_id, r.guest_email, r.guest_phone
           FROM app.reservations r
           JOIN app.listings l ON l.id = r.listing_id
           JOIN app.properties p ON p.id = r.property_id
          WHERE r.org_id = $1 AND r.status <> 'cancelled' AND r.check_out = $2
          ORDER BY p.name, r.id",
    )
    .bind(org_id)
    .bind(day)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PendingRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub guest_name: String,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub booking_ref: String,
    pub hold_expires_at: OffsetDateTime,
}

pub async fn pending_requests(
    conn: &mut PgConnection,
    org_id: Uuid,
    limit: i64,
) -> sqlx::Result<(i64, Vec<PendingRow>)> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.reservations
          WHERE org_id = $1 AND source = 'website' AND status = 'tentative'
            AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .fetch_one(&mut *conn)
    .await?;
    let rows = sqlx::query_as(
        "SELECT r.id, r.property_id, p.name AS property_name, r.guest_name, r.guest_count,
                r.check_in, r.check_out, r.booking_ref, r.hold_expires_at
           FROM app.reservations r
           JOIN app.properties p ON p.id = r.property_id
          WHERE r.org_id = $1 AND r.source = 'website' AND r.status = 'tentative'
            AND r.hold_expires_at > clock_timestamp()
          ORDER BY r.hold_expires_at, r.id
          LIMIT $2",
    )
    .bind(org_id)
    .bind(limit)
    .fetch_all(conn)
    .await?;
    Ok((count, rows))
}

pub async fn active_property_count(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.properties WHERE org_id = $1 AND archived_at IS NULL",
    )
    .bind(org_id)
    .fetch_one(ex)
    .await
}

pub async fn booked_nights(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(GREATEST(0, LEAST(r.check_out, $3::date) - GREATEST(r.check_in, $2::date))), 0)::bigint
           FROM app.reservations r
           JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
          WHERE r.org_id = $1 AND p.archived_at IS NULL AND r.status <> 'cancelled'
            AND r.check_in < $3::date AND r.check_out > $2::date",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(ex)
    .await
}

pub async fn blocked_nights(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(GREATEST(0, LEAST(b.ends_on, $3::date) - GREATEST(b.starts_on, $2::date))), 0)::bigint
           FROM app.blocks b
           JOIN app.properties p ON p.id = b.property_id AND p.org_id = b.org_id
          WHERE b.org_id = $1 AND p.archived_at IS NULL
            AND b.starts_on < $3::date AND b.ends_on > $2::date",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(ex)
    .await
}
