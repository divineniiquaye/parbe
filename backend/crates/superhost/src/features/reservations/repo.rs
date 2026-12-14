use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::dto::ReservationValues;
use crate::enums::{CalendarSource, CancelActor, Channel, PaymentStatus, ReservationStatus};

macro_rules! reservation_select {
    ($tail:literal) => {
        concat!(
            "SELECT r.id, r.property_id, p.name AS property_name, r.listing_id, l.channel,
                    r.source, r.external_uid, r.booking_ref, r.guest_user_id, r.hold_expires_at,
                    r.payment_status, r.cancelled_by, r.cancel_reason, r.confirmed_at,
                    COALESCE((SELECT sum(f.amount_minor) FROM app.payment_refunds f
                               WHERE f.org_id = r.org_id AND f.reservation_id = r.id
                                 AND f.status = 'processed'), 0)::bigint AS refunded_minor,
                    r.status, r.guest_name, r.guest_email, r.guest_phone,
                    r.guest_count, r.check_in, r.check_out, r.start_time, r.end_time, r.same_day,
                    r.total_minor, r.currency, r.notes,
                    r.checked_in_at, r.checked_out_at, r.cancelled_at, r.created_at, r.updated_at,
                    ct.id AS cleaning_task_id
               FROM app.reservations r
               JOIN app.listings l ON l.id = r.listing_id AND l.property_id = r.property_id
               JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
               LEFT JOIN app.cleaning_tasks ct ON ct.reservation_id = r.id ",
            $tail
        )
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReservationRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub listing_id: Uuid,
    pub channel: Channel,
    pub source: CalendarSource,
    pub external_uid: Option<String>,
    pub booking_ref: Option<String>,
    pub guest_user_id: Option<Uuid>,
    pub hold_expires_at: Option<OffsetDateTime>,
    pub payment_status: PaymentStatus,
    pub refunded_minor: i64,
    pub cancelled_by: Option<CancelActor>,
    pub cancel_reason: String,
    pub confirmed_at: Option<OffsetDateTime>,
    pub status: ReservationStatus,
    pub guest_name: String,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub start_time: Option<time::Time>,
    pub end_time: Option<time::Time>,
    pub same_day: bool,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub notes: String,
    pub checked_in_at: Option<OffsetDateTime>,
    pub checked_out_at: Option<OffsetDateTime>,
    pub cancelled_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub cleaning_task_id: Option<Uuid>,
}

#[derive(Debug, Default, Clone)]
pub struct ListFilter {
    pub property_id: Option<Uuid>,
    pub listing_id: Option<Uuid>,
    pub status: Option<ReservationStatus>,
    pub source: Option<CalendarSource>,
    pub requests: bool,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub after: Option<(Date, Uuid)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    f: &ListFilter,
) -> sqlx::Result<Vec<ReservationRow>> {
    let (after_date, after_id) = match f.after {
        Some((d, i)) => (Some(d), Some(i)),
        None => (None, None),
    };
    sqlx::query_as(reservation_select!(
        "WHERE r.org_id = $1
           AND ($2::uuid IS NULL OR r.property_id = $2)
           AND ($3::uuid IS NULL OR r.listing_id = $3)
           AND ($4::app.reservation_status IS NULL OR r.status = $4)
           AND ($5::date IS NULL OR r.check_out > $5)
           AND ($6::date IS NULL OR r.check_in < $6)
           AND ($7::date IS NULL OR (r.check_in, r.id) > ($7, $8::uuid))
           AND ($9::app.calendar_source IS NULL OR r.source = $9)
           AND (NOT $10::boolean OR (r.source = 'website' AND r.status = 'tentative'
                 AND (r.hold_expires_at IS NULL OR r.hold_expires_at > clock_timestamp())))
         ORDER BY CASE WHEN $10::boolean THEN r.hold_expires_at END ASC NULLS LAST,
                  r.check_in, r.id
         LIMIT $11"
    ))
    .bind(org_id)
    .bind(f.property_id)
    .bind(f.listing_id)
    .bind(f.status)
    .bind(f.from)
    .bind(f.to)
    .bind(after_date)
    .bind(after_id)
    .bind(f.source)
    .bind(f.requests)
    .bind(f.fetch)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ReservationRow>> {
    sqlx::query_as(reservation_select!("WHERE r.org_id = $1 AND r.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ReservationRow>> {
    sqlx::query_as(reservation_select!(
        "WHERE r.org_id = $1 AND r.id = $2 FOR UPDATE OF r"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn get_by_ref(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    booking_ref: &str,
    guest_user_id: Uuid,
) -> sqlx::Result<Option<ReservationRow>> {
    sqlx::query_as(reservation_select!(
        "WHERE r.org_id = $1 AND r.booking_ref = $2 AND r.guest_user_id = $3"
    ))
    .bind(org_id)
    .bind(booking_ref)
    .bind(guest_user_id)
    .fetch_optional(ex)
    .await
}

pub async fn find_by_idempotency(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
    key: Uuid,
) -> sqlx::Result<Option<ReservationRow>> {
    sqlx::query_as(reservation_select!(
        "WHERE r.org_id = $1 AND r.guest_user_id = $2 AND r.idempotency_key = $3"
    ))
    .bind(org_id)
    .bind(guest_user_id)
    .bind(key)
    .fetch_optional(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    listing_id: Uuid,
    v: &ReservationValues,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, status, guest_name,
             guest_email, guest_phone, guest_count, check_in, check_out, total_minor, currency, notes, created_by)
         VALUES ($1, $2, $3, 'manual', $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(listing_id)
    .bind(v.status)
    .bind(&v.guest_name)
    .bind(&v.guest_email)
    .bind(&v.guest_phone)
    .bind(v.guest_count)
    .bind(v.check_in)
    .bind(v.check_out)
    .bind(v.total_minor)
    .bind(&v.currency)
    .bind(&v.notes)
    .bind(created_by)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    v: &ReservationValues,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.reservations SET status = $3, guest_name = $4, guest_email = $5, guest_phone = $6,
                guest_count = $7, check_in = $8, check_out = $9, total_minor = $10, currency = $11, notes = $12
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(v.status)
    .bind(&v.guest_name)
    .bind(&v.guest_email)
    .bind(&v.guest_phone)
    .bind(v.guest_count)
    .bind(v.check_in)
    .bind(v.check_out)
    .bind(v.total_minor)
    .bind(&v.currency)
    .bind(&v.notes)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn set_status(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    status: ReservationStatus,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.reservations SET status = $3,
                checked_in_at  = CASE WHEN $3 = 'checked_in'::app.reservation_status  THEN now() ELSE checked_in_at END,
                checked_out_at = CASE WHEN $3 = 'checked_out'::app.reservation_status THEN now() ELSE checked_out_at END,
                cancelled_at   = CASE WHEN $3 = 'cancelled'::app.reservation_status   THEN now() ELSE cancelled_at END
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(status)
    .execute(ex)
    .await
    .map(|_| ())
}

pub struct WebsiteInsert<'a> {
    pub guest_name: &'a str,
    pub guest_email: Option<&'a str>,
    pub guest_phone: Option<&'a str>,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub start_time: time::Time,
    pub end_time: time::Time,
    pub same_day: bool,
    pub total_minor: i64,
    pub experiences_minor: i64,
    pub currency: &'a str,
    pub notes: &'a str,
    pub guest_user_id: Uuid,
    pub booking_ref: &'a str,
    pub hold_expires_at: OffsetDateTime,
    pub idempotency_key: Uuid,
}

pub async fn insert_website(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    listing_id: Uuid,
    v: &WebsiteInsert<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, status,
             guest_name, guest_email, guest_phone, guest_count, check_in, check_out,
             start_time, end_time, same_day, total_minor, experiences_minor, currency, notes,
             created_by, guest_user_id, booking_ref, hold_expires_at, payment_status,
             idempotency_key)
         VALUES ($1, $2, $3, 'website', 'tentative', $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 $13, $14, $15, $16, $17, $17, $18, $19, 'not_required', $20)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(listing_id)
    .bind(v.guest_name)
    .bind(v.guest_email)
    .bind(v.guest_phone)
    .bind(v.guest_count)
    .bind(v.check_in)
    .bind(v.check_out)
    .bind(v.start_time)
    .bind(v.end_time)
    .bind(v.same_day)
    .bind(v.total_minor)
    .bind(v.experiences_minor)
    .bind(v.currency)
    .bind(v.notes)
    .bind(v.guest_user_id)
    .bind(v.booking_ref)
    .bind(v.hold_expires_at)
    .bind(v.idempotency_key)
    .fetch_one(ex)
    .await
}

pub async fn confirm_website(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET status = 'confirmed',
                payment_status = CASE
                    WHEN total_minor IS NOT NULL AND total_minor > 0 THEN 'awaiting_payment'::app.payment_status
                    ELSE 'not_required'::app.payment_status
                END,
                confirmed_at = clock_timestamp(), hold_expires_at = NULL
          WHERE org_id = $1 AND id = $2 AND source = 'website' AND status = 'tentative'
            AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .bind(id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn decline_website(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET status = 'cancelled', cancelled_by = 'staff', cancel_reason = $3,
                cancelled_at = clock_timestamp()
          WHERE org_id = $1 AND id = $2 AND source = 'website' AND status = 'tentative'
            AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .bind(id)
    .bind(reason)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn cancel_website_guest(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    guest_user_id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET status = 'cancelled', cancelled_by = 'guest', cancel_reason = '',
                cancelled_at = clock_timestamp()
          WHERE org_id = $1 AND id = $2 AND guest_user_id = $3 AND source = 'website'
            AND status = 'tentative' AND hold_expires_at > clock_timestamp()",
    )
    .bind(org_id)
    .bind(id)
    .bind(guest_user_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn cancel_website_staff(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET status = 'cancelled', cancelled_by = 'staff', cancelled_at = clock_timestamp()
          WHERE org_id = $1 AND id = $2 AND source = 'website'
            AND (status = 'confirmed'
                 OR (status = 'tentative' AND hold_expires_at > clock_timestamp()))",
    )
    .bind(org_id)
    .bind(id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn guest_list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    guest_user_id: Uuid,
    scope: &str,
    after: Option<(Date, Uuid)>,
    fetch: i64,
) -> sqlx::Result<Vec<ReservationRow>> {
    let (after_date, after_id) = match after {
        Some((d, i)) => (Some(d), Some(i)),
        None => (None, None),
    };
    sqlx::query_as(reservation_select!(
        "WHERE r.org_id = $1 AND r.guest_user_id = $2
           AND ($3::text = 'all'
                OR ($3::text = 'upcoming' AND r.check_out >= CURRENT_DATE AND r.status <> 'cancelled'
                    AND NOT (r.source = 'website' AND r.status = 'tentative'
                             AND r.hold_expires_at <= clock_timestamp()))
                OR ($3::text = 'past' AND (r.check_out < CURRENT_DATE OR r.status = 'cancelled'
                    OR (r.source = 'website' AND r.status = 'tentative'
                        AND r.hold_expires_at <= clock_timestamp()))))
           AND ($4::date IS NULL OR (r.check_in, r.id) < ($4, $5::uuid))
         ORDER BY r.check_in DESC, r.id DESC
         LIMIT $6"
    ))
    .bind(org_id)
    .bind(guest_user_id)
    .bind(scope)
    .bind(after_date)
    .bind(after_id)
    .bind(fetch)
    .fetch_all(ex)
    .await
}
