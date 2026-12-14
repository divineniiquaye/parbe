use serde_json::json;
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::Date;
use uuid::Uuid;

use crate::audit::{self, Change};
use crate::enums::PropertyKind;
use crate::error::AppError;

pub const EVENT_RETENTION_DAYS: i32 = 395;
pub const SALT_RETENTION_DAYS: i32 = 2;

pub async fn local_today(db: impl PgExecutor<'_>) -> sqlx::Result<Date> {
    sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Africa/Accra')::date")
        .fetch_one(db)
        .await
}

// ---------------------------------------------------------------------------------------------
// Ingest
// ---------------------------------------------------------------------------------------------

pub async fn ensure_today_salt(db: &PgPool, fresh: &[u8; 32]) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.analytics_salts (day, salt)
         SELECT (now() AT TIME ZONE 'Africa/Accra')::date, $1
         ON CONFLICT (day) DO NOTHING",
    )
    .bind(fresh.as_slice())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn visitor_hash(db: &PgPool, ip: &str, user_agent: &str) -> sqlx::Result<String> {
    sqlx::query_scalar(
        "SELECT left(encode(sha256(s.salt || convert_to($1 || '|' || $2, 'UTF8')), 'hex'), 32)
           FROM app.analytics_salts s
          WHERE s.day = (now() AT TIME ZONE 'Africa/Accra')::date",
    )
    .bind(ip)
    .bind(user_agent)
    .fetch_one(db)
    .await
}

pub async fn visitor_events_last_hour(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    visitor_hash: &str,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.analytics_events
          WHERE org_id = $1 AND visitor_hash = $2
            AND occurred_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .bind(visitor_hash)
    .fetch_one(db)
    .await
}

pub async fn other_events_today(db: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.analytics_events
          WHERE org_id = $1
            AND day = (now() AT TIME ZONE 'Africa/Accra')::date
            AND path = '/other'",
    )
    .bind(org_id)
    .fetch_one(db)
    .await
}

pub async fn published_property_by_slug(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    slug: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM app.properties
          WHERE org_id = $1 AND slug = $2
            AND published_at IS NOT NULL AND archived_at IS NULL",
    )
    .bind(org_id)
    .bind(slug)
    .fetch_optional(db)
    .await
}

pub struct NewEvent<'a> {
    pub org_id: Uuid,
    pub path: &'a str,
    pub property_id: Option<Uuid>,
    pub referrer_host: Option<&'a str>,
    pub country_code: Option<&'a str>,
    pub device: &'a str,
    pub visitor_hash: &'a str,
}

pub async fn insert_event(db: impl PgExecutor<'_>, event: NewEvent<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.analytics_events
           (org_id, day, path, property_id, referrer_host, country_code, device, visitor_hash)
         VALUES ($1, (now() AT TIME ZONE 'Africa/Accra')::date, $2, $3, $4, $5::char(2), $6, $7)",
    )
    .bind(event.org_id)
    .bind(event.path)
    .bind(event.property_id)
    .bind(event.referrer_host)
    .bind(event.country_code)
    .bind(event.device)
    .bind(event.visitor_hash)
    .execute(db)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Traffic report
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TrafficTotalsRow {
    pub visitors: i64,
    pub page_views: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DayRow {
    pub date: Date,
    pub visitors: i64,
    pub page_views: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PageRow {
    pub path: String,
    pub page_views: i64,
    pub visitors: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReferrerRow {
    pub host: Option<String>,
    pub visitors: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CountryRow {
    pub country_code: Option<String>,
    pub visitors: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DeviceRow {
    pub device: String,
    pub visitors: i64,
}

pub async fn traffic_totals(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<TrafficTotalsRow> {
    sqlx::query_as(
        "SELECT count(DISTINCT (day, visitor_hash)) AS visitors, count(*) AS page_views
           FROM app.analytics_events
          WHERE org_id = $1 AND day >= $2 AND day < $3",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn traffic_daily(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DayRow>> {
    sqlx::query_as(
        "SELECT d.day::date AS date,
                count(DISTINCT e.visitor_hash) AS visitors,
                count(e.id) AS page_views
           FROM generate_series($2::date, $3::date - 1, interval '1 day') AS d(day)
           LEFT JOIN app.analytics_events e ON e.org_id = $1 AND e.day = d.day::date
          GROUP BY d.day
          ORDER BY d.day",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn traffic_top_pages(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<PageRow>> {
    sqlx::query_as(
        "SELECT path, count(*) AS page_views, count(DISTINCT visitor_hash) AS visitors
           FROM app.analytics_events
          WHERE org_id = $1 AND day >= $2 AND day < $3
          GROUP BY path
          ORDER BY page_views DESC, path ASC
          LIMIT 20",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn traffic_referrers(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<ReferrerRow>> {
    sqlx::query_as(
        "SELECT referrer_host AS host, count(DISTINCT visitor_hash) AS visitors
           FROM app.analytics_events
          WHERE org_id = $1 AND day >= $2 AND day < $3
          GROUP BY referrer_host
          ORDER BY visitors DESC, host ASC NULLS LAST
          LIMIT 10",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn traffic_countries(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CountryRow>> {
    sqlx::query_as(
        "SELECT country_code, count(DISTINCT visitor_hash) AS visitors
           FROM app.analytics_events
          WHERE org_id = $1 AND day >= $2 AND day < $3
          GROUP BY country_code
          ORDER BY visitors DESC, country_code ASC NULLS LAST
          LIMIT 10",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn traffic_devices(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<DeviceRow>> {
    sqlx::query_as(
        "SELECT device, count(DISTINCT visitor_hash) AS visitors
           FROM app.analytics_events
          WHERE org_id = $1 AND day >= $2 AND day < $3
          GROUP BY device",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

// ---------------------------------------------------------------------------------------------
// Properties report
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PropertyViewRow {
    pub id: Uuid,
    pub name: String,
    pub kind: PropertyKind,
    pub published: bool,
    pub views: i64,
    pub visitors: i64,
    pub booking_starts: i64,
    pub requests: i64,
    pub confirmed: i64,
    pub paid: i64,
}

pub async fn property_rows(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<PropertyViewRow>> {
    sqlx::query_as(
        "SELECT p.id, p.name, p.kind, (p.published_at IS NOT NULL) AS published,
                ev.views, ev.visitors, ev.booking_starts,
                r.requests, r.confirmed, r.paid
           FROM app.properties p
           CROSS JOIN LATERAL (
                SELECT count(*) FILTER (WHERE e.path NOT LIKE '%/book') AS views,
                       count(DISTINCT e.visitor_hash)
                         FILTER (WHERE e.path NOT LIKE '%/book') AS visitors,
                       count(DISTINCT e.visitor_hash)
                         FILTER (WHERE e.path LIKE '%/book') AS booking_starts
                  FROM app.analytics_events e
                 WHERE e.org_id = p.org_id AND e.property_id = p.id
                   AND e.day >= $2 AND e.day < $3
           ) ev
           CROSS JOIN LATERAL (
                SELECT count(*) AS requests,
                       count(*) FILTER (WHERE r.confirmed_at IS NOT NULL) AS confirmed,
                       count(*) FILTER (WHERE r.paid_at IS NOT NULL) AS paid
                  FROM app.reservations r
                 WHERE r.org_id = p.org_id AND r.property_id = p.id
                   AND r.source = 'website'
                   AND (r.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                   AND (r.created_at AT TIME ZONE 'Africa/Accra')::date < $3
           ) r
          WHERE p.org_id = $1 AND p.archived_at IS NULL
          ORDER BY ev.views DESC, p.name ASC, p.id",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

// ---------------------------------------------------------------------------------------------
// Payments report
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CurrencyRow {
    pub currency: String,
    pub successful_count: i64,
    pub successful_minor: i64,
    pub failed_count: i64,
    pub abandoned_count: i64,
    pub pending_count: i64,
    pub refunded_count: i64,
    pub refunded_minor: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PaymentDayRow {
    pub date: Date,
    pub currency: String,
    pub paid_minor: i64,
    pub refunded_minor: i64,
}

pub async fn payment_currencies(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CurrencyRow>> {
    sqlx::query_as(
        "WITH attempts AS (
             SELECT currency,
                    count(*) FILTER (WHERE status = 'paid') AS successful_count,
                    COALESCE(sum(amount_minor) FILTER (WHERE status = 'paid'), 0)::bigint
                      AS successful_minor,
                    count(*) FILTER (WHERE status = 'failed') AS failed_count,
                    count(*) FILTER (WHERE status = 'abandoned') AS abandoned_count,
                    count(*) FILTER (WHERE status = 'initialized') AS pending_count
               FROM app.payment_attempts
              WHERE org_id = $1
                AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3
              GROUP BY currency
         ), refunds AS (
             SELECT currency,
                    count(*) AS refunded_count,
                    COALESCE(sum(amount_minor), 0)::bigint AS refunded_minor
               FROM app.payment_refunds
              WHERE org_id = $1 AND status = 'processed'
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date < $3
              GROUP BY currency
         )
         SELECT COALESCE(a.currency, r.currency) AS currency,
                COALESCE(a.successful_count, 0) AS successful_count,
                COALESCE(a.successful_minor, 0) AS successful_minor,
                COALESCE(a.failed_count, 0) AS failed_count,
                COALESCE(a.abandoned_count, 0) AS abandoned_count,
                COALESCE(a.pending_count, 0) AS pending_count,
                COALESCE(r.refunded_count, 0) AS refunded_count,
                COALESCE(r.refunded_minor, 0) AS refunded_minor
           FROM attempts a
           FULL JOIN refunds r ON a.currency = r.currency
          ORDER BY currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn payment_days(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<PaymentDayRow>> {
    sqlx::query_as(
        "WITH rows AS (
             SELECT (created_at AT TIME ZONE 'Africa/Accra')::date AS day, currency,
                    amount_minor AS paid_minor, 0::bigint AS refunded_minor
               FROM app.payment_attempts
              WHERE org_id = $1 AND status = 'paid'
                AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3
             UNION ALL
             SELECT (processed_at AT TIME ZONE 'Africa/Accra')::date, currency,
                    0::bigint, amount_minor
               FROM app.payment_refunds
              WHERE org_id = $1 AND status = 'processed'
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date < $3
         )
         SELECT day AS date, currency,
                sum(paid_minor)::bigint AS paid_minor,
                sum(refunded_minor)::bigint AS refunded_minor
           FROM rows
          GROUP BY day, currency
          ORDER BY day, currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

// ---------------------------------------------------------------------------------------------
// Operations report
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FunnelEventsRow {
    pub property_views: i64,
    pub booking_starts: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FunnelStaysRow {
    pub requests: i64,
    pub confirmed: i64,
    pub paid: i64,
    pub completed: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SourceRow {
    pub source: String,
    pub count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OccupancyRow {
    pub properties: i64,
    pub booked_nights: i64,
    pub blocked_nights: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RevenueRow {
    pub currency: String,
    pub paid_minor: i64,
    pub refunded_minor: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReviewRow {
    pub submitted: i64,
    pub published: i64,
    pub hidden: i64,
    pub average: Option<f64>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChatRow {
    pub conversations: i64,
    pub visitor_messages: i64,
    pub staff_messages: i64,
    pub median_first_reply_minutes: Option<i64>,
    pub escalations: i64,
}

pub async fn funnel_events(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<FunnelEventsRow> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE path NOT LIKE '%/book') AS property_views,
                count(DISTINCT visitor_hash) FILTER (WHERE path LIKE '%/book') AS booking_starts
           FROM app.analytics_events
          WHERE org_id = $1 AND property_id IS NOT NULL AND day >= $2 AND day < $3",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn funnel_stays(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<FunnelStaysRow> {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM app.reservations r
               WHERE r.org_id = $1 AND r.source = 'website'
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS requests,
             (SELECT count(*) FROM app.reservations r
               WHERE r.org_id = $1 AND r.source = 'website'
                 AND r.confirmed_at IS NOT NULL
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS confirmed,
             (SELECT count(*) FROM app.reservations r
               WHERE r.org_id = $1 AND r.source = 'website'
                 AND r.paid_at IS NOT NULL
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (r.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS paid,
             (SELECT count(*) FROM app.reservations r
               WHERE r.org_id = $1 AND r.source = 'website' AND r.status = 'checked_out'
                 AND r.check_out >= $2 AND r.check_out < $3) AS completed",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn requests_by_source(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SourceRow>> {
    sqlx::query_as(
        "SELECT source::text AS source, count(*) AS count
           FROM app.reservations
          WHERE org_id = $1
            AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
            AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3
          GROUP BY source",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn occupancy(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<OccupancyRow> {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM app.properties p
               WHERE p.org_id = $1 AND p.archived_at IS NULL) AS properties,
             (SELECT COALESCE(SUM(GREATEST(0,
                        LEAST(r.check_out, $3::date) - GREATEST(r.check_in, $2::date))), 0)::bigint
                FROM app.reservations r
                JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
               WHERE r.org_id = $1 AND p.archived_at IS NULL AND r.status <> 'cancelled'
                 AND r.check_in < $3::date AND r.check_out > $2::date) AS booked_nights,
             (SELECT COALESCE(SUM(GREATEST(0,
                        LEAST(b.ends_on, $3::date) - GREATEST(b.starts_on, $2::date))), 0)::bigint
                FROM app.blocks b
                JOIN app.properties p ON p.id = b.property_id AND p.org_id = b.org_id
               WHERE b.org_id = $1 AND p.archived_at IS NULL
                 AND b.starts_on < $3::date AND b.ends_on > $2::date) AS blocked_nights",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn revenue(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<RevenueRow>> {
    sqlx::query_as(
        "WITH paid AS (
             SELECT currency, sum(amount_minor)::bigint AS paid_minor
               FROM app.payment_attempts
              WHERE org_id = $1 AND status = 'paid'
                AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3
              GROUP BY currency
         ), refunded AS (
             SELECT currency, sum(amount_minor)::bigint AS refunded_minor
               FROM app.payment_refunds
              WHERE org_id = $1 AND status = 'processed'
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (processed_at AT TIME ZONE 'Africa/Accra')::date < $3
              GROUP BY currency
         )
         SELECT COALESCE(paid.currency, refunded.currency) AS currency,
                COALESCE(paid.paid_minor, 0) AS paid_minor,
                COALESCE(refunded.refunded_minor, 0) AS refunded_minor
           FROM paid
           FULL JOIN refunded ON paid.currency = refunded.currency
          ORDER BY currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn reviews(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<ReviewRow> {
    sqlx::query_as(
        "SELECT count(*) AS submitted,
                count(*) FILTER (WHERE status = 'published') AS published,
                count(*) FILTER (WHERE status = 'hidden') AS hidden,
                avg(overall) FILTER (WHERE status = 'published')::float8 AS average
           FROM app.reviews
          WHERE org_id = $1
            AND (submitted_at AT TIME ZONE 'Africa/Accra')::date >= $2
            AND (submitted_at AT TIME ZONE 'Africa/Accra')::date < $3",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn review_requests_sent(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.review_requests
          WHERE org_id = $1
            AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
            AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn chat(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<ChatRow> {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM app.chat_conversations c
               WHERE c.org_id = $1
                 AND (c.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (c.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS conversations,
             (SELECT count(*) FROM app.chat_messages m
               WHERE m.org_id = $1 AND m.author_kind = 'visitor'
                 AND (m.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (m.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS visitor_messages,
             (SELECT count(*) FROM app.chat_messages m
               WHERE m.org_id = $1 AND m.author_kind = 'staff'
                 AND (m.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (m.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS staff_messages,
             (SELECT round(percentile_cont(0.5) WITHIN GROUP (
                        ORDER BY extract(epoch FROM (c.first_staff_reply_at - c.created_at)) / 60.0
                      ))::bigint
                FROM app.chat_conversations c
               WHERE c.org_id = $1 AND c.first_staff_reply_at IS NOT NULL
                 AND (c.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (c.created_at AT TIME ZONE 'Africa/Accra')::date < $3)
               AS median_first_reply_minutes,
             (SELECT count(*) FROM app.chat_escalations e
               WHERE e.org_id = $1
                 AND (e.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                 AND (e.created_at AT TIME ZONE 'Africa/Accra')::date < $3) AS escalations",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

// ---------------------------------------------------------------------------------------------
// Retention (`analytics.purge`)
// ---------------------------------------------------------------------------------------------

pub async fn purge(db: &PgPool, org_id: Uuid) -> Result<(i64, i64), AppError> {
    let mut tx = db.begin().await?;
    let events = delete_events(&mut tx, org_id).await?;
    let salts = delete_salts(&mut tx).await?;
    audit::write(
        &mut tx,
        org_id,
        None,
        Change {
            action: "retention.purge",
            entity_type: "analytics",
            entity_id: None,
            before: None,
            after: Some(json!({ "events": events, "salts": salts })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((events, salts))
}

async fn delete_events(conn: &mut PgConnection, org_id: Uuid) -> sqlx::Result<i64> {
    let deleted = sqlx::query(
        "DELETE FROM app.analytics_events
          WHERE org_id = $1
            AND day < ((now() AT TIME ZONE 'Africa/Accra')::date - $2::integer)",
    )
    .bind(org_id)
    .bind(EVENT_RETENTION_DAYS)
    .execute(conn)
    .await?
    .rows_affected();
    Ok(i64::try_from(deleted).unwrap_or(i64::MAX))
}

async fn delete_salts(conn: &mut PgConnection) -> sqlx::Result<i64> {
    let deleted = sqlx::query(
        "DELETE FROM app.analytics_salts
          WHERE day < ((now() AT TIME ZONE 'Africa/Accra')::date - $1::integer)",
    )
    .bind(SALT_RETENTION_DAYS)
    .execute(conn)
    .await?
    .rows_affected();
    Ok(i64::try_from(deleted).unwrap_or(i64::MAX))
}

// ---------------------------------------------------------------------------------------------
// Finance report (`api.md` §34, `data-model.md` §13.6)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CurrencyAmountRow {
    pub currency: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CancelledRow {
    pub currency: String,
    pub cancelled_count: i64,
    pub paid_minor: i64,
    pub kept_minor: i64,
}

pub async fn cancelled_after_payment(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CancelledRow>> {
    sqlx::query_as(
        "WITH cancelled AS (
             SELECT r.id, r.payment_currency AS currency, r.payment_amount_minor AS paid_minor
               FROM app.reservations r
              WHERE r.org_id = $1
                AND r.cancelled_at IS NOT NULL
                AND r.payment_amount_minor IS NOT NULL
                AND r.payment_currency IS NOT NULL
                AND (r.cancelled_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (r.cancelled_at AT TIME ZONE 'Africa/Accra')::date < $3
         ), kept AS (
             SELECT c.currency, c.paid_minor,
                    GREATEST(c.paid_minor - COALESCE((
                        SELECT sum(f.amount_minor)::bigint
                          FROM app.payment_refunds f
                         WHERE f.org_id = $1 AND f.reservation_id = c.id
                           AND f.status = 'processed'
                           AND (f.processed_at AT TIME ZONE 'Africa/Accra')::date < $3
                    ), 0), 0)::bigint AS kept_minor
               FROM cancelled c
         )
         SELECT currency, count(*) AS cancelled_count,
                sum(paid_minor)::bigint AS paid_minor, sum(kept_minor)::bigint AS kept_minor
           FROM kept
          GROUP BY currency
          ORDER BY currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn missed(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<CurrencyAmountRow>> {
    sqlx::query_as(
        "WITH unpayable AS (
             SELECT r.id
               FROM app.reservations r
              WHERE r.org_id = $1
                AND (r.status = 'cancelled'
                     OR (r.status = 'tentative' AND r.hold_expires_at <= clock_timestamp()))
                AND NOT EXISTS (
                    SELECT 1 FROM app.payment_attempts p
                     WHERE p.org_id = $1 AND p.reservation_id = r.id AND p.status = 'paid')
         ), latest AS (
             SELECT DISTINCT ON (p.reservation_id) p.reservation_id, p.currency, p.amount_minor
               FROM app.payment_attempts p
               JOIN unpayable u ON u.id = p.reservation_id
              WHERE p.org_id = $1 AND p.status IN ('failed', 'abandoned')
                AND (p.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (p.created_at AT TIME ZONE 'Africa/Accra')::date < $3
              ORDER BY p.reservation_id, p.created_at DESC, p.id DESC
         )
         SELECT currency, COALESCE(sum(amount_minor), 0)::bigint AS amount_minor
           FROM latest
          GROUP BY currency
          ORDER BY currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn outstanding(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<CurrencyAmountRow>> {
    sqlx::query_as(
        "SELECT currency::text AS currency, COALESCE(sum(total_minor), 0)::bigint AS amount_minor
           FROM app.reservations
          WHERE org_id = $1 AND status = 'confirmed' AND cancelled_at IS NULL
            AND payment_status = 'awaiting_payment' AND currency IS NOT NULL
          GROUP BY 1
          ORDER BY 1",
    )
    .bind(org_id)
    .fetch_all(db)
    .await
}

pub async fn reservation_currencies(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT DISTINCT currency::text
           FROM app.reservations
          WHERE org_id = $1 AND currency IS NOT NULL
            AND (((created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                  AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3)
              OR ((cancelled_at AT TIME ZONE 'Africa/Accra')::date >= $2
                  AND (cancelled_at AT TIME ZONE 'Africa/Accra')::date < $3))
          ORDER BY 1",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PropertyMoneyRow {
    pub property_id: Uuid,
    pub property_name: String,
    pub currency: String,
    pub collected_minor: i64,
    pub refunded_minor: i64,
}

pub async fn property_money(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<PropertyMoneyRow>> {
    sqlx::query_as(
        "WITH money AS (
             SELECT r.property_id, p.currency, p.amount_minor AS collected_minor,
                    0::bigint AS refunded_minor
               FROM app.payment_attempts p
               JOIN app.reservations r ON r.id = p.reservation_id AND r.org_id = p.org_id
              WHERE p.org_id = $1 AND p.status = 'paid'
                AND (p.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (p.created_at AT TIME ZONE 'Africa/Accra')::date < $3
             UNION ALL
             SELECT r.property_id, f.currency, 0::bigint, f.amount_minor
               FROM app.payment_refunds f
               JOIN app.reservations r ON r.id = f.reservation_id AND r.org_id = f.org_id
              WHERE f.org_id = $1 AND f.status = 'processed'
                AND (f.processed_at AT TIME ZONE 'Africa/Accra')::date >= $2
                AND (f.processed_at AT TIME ZONE 'Africa/Accra')::date < $3
         )
         SELECT m.property_id, pr.name AS property_name, m.currency,
                sum(m.collected_minor)::bigint AS collected_minor,
                sum(m.refunded_minor)::bigint AS refunded_minor
           FROM money m
           JOIN app.properties pr ON pr.id = m.property_id AND pr.org_id = $1
          GROUP BY m.property_id, pr.name, m.currency
          ORDER BY pr.name, m.property_id, m.currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}
