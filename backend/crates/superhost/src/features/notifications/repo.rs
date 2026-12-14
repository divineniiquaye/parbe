use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{NotificationChannel, NotificationStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LogRow {
    pub id: Uuid,
    pub channel: NotificationChannel,
    pub provider: String,
    pub template: String,
    pub recipient_masked: String,
    pub status: NotificationStatus,
    pub provider_message_id: Option<String>,
    pub error: Option<String>,
    pub test: bool,
    pub reservation_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub event: Option<String>,
    pub route: Option<String>,
    pub delivered_via: Option<String>,
    pub attempt_count: i16,
    pub final_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttemptRow {
    pub id: Uuid,
    pub seq: i16,
    pub provider: String,
    pub status: NotificationStatus,
    pub provider_message_id: Option<String>,
    pub delivered_via: Option<String>,
    pub error_code: Option<String>,
    pub error: Option<String>,
    pub segments: Option<i16>,
    pub encoding: Option<String>,
    pub cost_minor: Option<i64>,
    pub cost_currency: Option<String>,
    pub refunded: Option<bool>,
    pub test: bool,
    pub created_at: OffsetDateTime,
    pub sent_at: Option<OffsetDateTime>,
    pub delivered_at: Option<OffsetDateTime>,
    pub final_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EventRow {
    pub attempt_id: Uuid,
    pub source: String,
    pub status: NotificationStatus,
    pub error_code: Option<String>,
    pub occurred_at: OffsetDateTime,
    pub applied: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StatsRow {
    pub channel: String,
    pub provider: String,
    pub total: i64,
    pub delivered: i64,
    pub failed: i64,
    pub suppressed: i64,
    pub pending: i64,
    pub skipped: i64,
    pub delivered_via_rcs: i64,
    pub delivered_via_sms: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StatsCost {
    pub channel: String,
    pub provider: String,
    pub currency: String,
    pub amount_minor: i64,
}

pub async fn purge_inbox(
    conn: &mut PgConnection,
    org_id: Uuid,
    now: OffsetDateTime,
    batch: i64,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "DELETE FROM app.notifications
          WHERE id IN (
                SELECT id FROM app.notifications
                 WHERE org_id = $1
                   AND ((read_at IS NOT NULL AND read_at < $2 - interval '90 days')
                        OR created_at < $2 - interval '365 days')
                 LIMIT $3)",
    )
    .bind(org_id)
    .bind(now)
    .bind(batch)
    .execute(conn)
    .await?;
    Ok(done.rows_affected())
}

pub async fn purge_revoked_push(
    conn: &mut PgConnection,
    org_id: Uuid,
    now: OffsetDateTime,
    batch: i64,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "DELETE FROM app.push_subscriptions
          WHERE id IN (
                SELECT id FROM app.push_subscriptions
                 WHERE org_id = $1 AND revoked_at IS NOT NULL AND revoked_at < $2 - interval '30 days'
                 LIMIT $3)",
    )
    .bind(org_id)
    .bind(now)
    .bind(batch)
    .execute(conn)
    .await?;
    Ok(done.rows_affected())
}

pub async fn purge_provider_events(
    conn: &mut PgConnection,
    now: OffsetDateTime,
    batch: i64,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "DELETE FROM app.provider_events
          WHERE id IN (
                SELECT id FROM app.provider_events
                 WHERE provider IN ('appstract_sms', 'onesignal') AND created_at < $1 - interval '30 days'
                 LIMIT $2)",
    )
    .bind(now)
    .bind(batch)
    .execute(conn)
    .await?;
    Ok(done.rows_affected())
}

#[derive(Debug, Clone, Copy)]
pub struct NewLog<'a> {
    pub org_id: Uuid,
    pub channel: NotificationChannel,
    pub provider: &'a str,
    pub template: &'a str,
    pub recipient_masked: &'a str,
    pub recipient_hash: &'a str,
    pub reservation_id: Option<Uuid>,
    pub status: NotificationStatus,
    pub test: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Outcome<'a> {
    pub provider: &'a str,
    pub status: NotificationStatus,
    pub provider_message_id: Option<&'a str>,
    pub error: Option<&'a str>,
    pub test: bool,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct RecipientWindow {
    pub in_hour: i64,
    pub burst_wait: Option<f64>,
    pub hour_wait: Option<f64>,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct SmsWindow {
    pub in_hour: i64,
    pub cap_wait: Option<f64>,
}

pub async fn recipient_hash(
    ex: impl PgExecutor<'_>,
    pepper: &str,
    recipient: &str,
) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT md5($1 || ':' || lower($2))")
        .bind(pepper)
        .bind(recipient)
        .fetch_one(ex)
        .await
}

pub async fn lock_recipient(ex: impl PgExecutor<'_>, recipient_hash: &str) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(recipient_hash)
        .execute(ex)
        .await?;
    Ok(())
}

pub async fn recipient_window(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    recipient_hash: &str,
    template: &str,
) -> sqlx::Result<RecipientWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_hour,
                EXTRACT(EPOCH FROM (max(created_at) FILTER (WHERE created_at > now() - interval '30 seconds')
                                    + interval '30 seconds' - now()))::float8 AS burst_wait,
                EXTRACT(EPOCH FROM ((array_agg(created_at ORDER BY created_at DESC))[5]
                                    + interval '1 hour' - now()))::float8 AS hour_wait
           FROM app.notification_log
          WHERE org_id = $1 AND recipient_hash = $2 AND template = $3
            AND created_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .bind(recipient_hash)
    .bind(template)
    .fetch_one(ex)
    .await
}

pub async fn sms_window(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<SmsWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_hour,
                EXTRACT(EPOCH FROM ((array_agg(created_at ORDER BY created_at DESC))[300]
                                    + interval '1 hour' - now()))::float8 AS cap_wait
           FROM app.notification_log
          WHERE org_id = $1 AND template = 'otp_sms' AND created_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct ChatSmsWindow {
    pub recipient: i64,
    pub org: i64,
}

pub async fn chat_sms_window(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    recipient_hash: &str,
) -> sqlx::Result<ChatSmsWindow> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE recipient_hash = $2)::bigint AS recipient,
                count(*)::bigint AS org
           FROM app.notification_log
          WHERE org_id = $1 AND template = 'chat_reply_visitor_sms'
            AND status <> 'skipped' AND created_at > now() - interval '24 hours'",
    )
    .bind(org_id)
    .bind(recipient_hash)
    .fetch_one(ex)
    .await
}

pub async fn sms_idempotency_key(
    ex: impl PgExecutor<'_>,
    to_e164: &str,
    template: &str,
    reference: &str,
) -> sqlx::Result<String> {
    sqlx::query_scalar(
        "SELECT md5($1 || ':' || $2 || ':' || $3 || ':' || to_char(now() AT TIME ZONE 'UTC', 'YYYYMMDDHH24MI'))",
    )
    .bind(to_e164)
    .bind(template)
    .bind(reference)
    .fetch_one(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    row: &NewLog<'_>,
    provider_message_id: Option<&str>,
    error: Option<&str>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.notification_log
             (org_id, channel, provider, template, recipient_masked, recipient_hash,
              reservation_id, status, provider_message_id, error, test)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id",
    )
    .bind(row.org_id)
    .bind(row.channel)
    .bind(row.provider)
    .bind(row.template)
    .bind(row.recipient_masked)
    .bind(row.recipient_hash)
    .bind(row.reservation_id)
    .bind(row.status)
    .bind(provider_message_id)
    .bind(error)
    .bind(row.test)
    .fetch_one(ex)
    .await
}

pub async fn finish(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    outcome: &Outcome<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.notification_log
            SET provider = $3, status = $4, provider_message_id = $5, error = $6, test = $7
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(outcome.provider)
    .bind(outcome.status)
    .bind(outcome.provider_message_id)
    .bind(outcome.error)
    .bind(outcome.test)
    .execute(ex)
    .await?;
    Ok(())
}

#[derive(Debug, Default, Clone)]
pub struct LogFilter {
    pub channel: Option<NotificationChannel>,
    pub status: Option<NotificationStatus>,
    pub template: Option<String>,
    pub reservation_id: Option<Uuid>,
    pub provider: Option<String>,
    pub event: Option<String>,
    pub route: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub after: Option<(OffsetDateTime, Uuid)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    filter: &LogFilter,
) -> sqlx::Result<Vec<LogRow>> {
    let (after_at, after_id) = match filter.after {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(
        "SELECT id, channel, provider, template, recipient_masked, status, provider_message_id,
                error, test, reservation_id, created_at, event, route, delivered_via, attempt_count, final_at
           FROM app.notification_log
          WHERE org_id = $1
            AND ($2::app.notification_channel IS NULL OR channel = $2)
            AND ($3::app.notification_status IS NULL OR status = $3)
            AND ($4::text IS NULL OR template = $4)
            AND ($5::uuid IS NULL OR reservation_id = $5)
            AND ($6::text IS NULL OR provider = $6)
            AND ($7::text IS NULL OR event = $7)
            AND ($8::text IS NULL OR route = $8)
            AND ($9::date IS NULL OR (created_at AT TIME ZONE 'Africa/Accra')::date >= $9)
            AND ($10::date IS NULL OR (created_at AT TIME ZONE 'Africa/Accra')::date < $10)
            AND ($11::timestamptz IS NULL OR (created_at, id) < ($11, $12::uuid))
          ORDER BY created_at DESC, id DESC
          LIMIT $13",
    )
    .bind(org_id)
        .bind(filter.channel)
        .bind(filter.status)
        .bind(&filter.template)
        .bind(filter.reservation_id)
        .bind(&filter.provider)
        .bind(&filter.event)
        .bind(&filter.route)
        .bind(filter.from)
        .bind(filter.to)
        .bind(after_at)
        .bind(after_id)
        .bind(filter.fetch)
        .fetch_all(ex)
        .await
}

pub async fn find(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<Option<LogRow>> {
    sqlx::query_as(
        "SELECT id, channel, provider, template, recipient_masked, status, provider_message_id,
                error, test, reservation_id, created_at, event, route, delivered_via, attempt_count, final_at
           FROM app.notification_log
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn attempts_of(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    log_id: Uuid,
) -> sqlx::Result<Vec<AttemptRow>> {
    sqlx::query_as(
        "SELECT id, seq, provider, status, provider_message_id, delivered_via, error_code, error, segments,
                encoding, cost_minor, cost_currency, refunded, test, created_at, sent_at, delivered_at, final_at
           FROM app.notification_attempts
          WHERE org_id = $1 AND log_id = $2
          ORDER BY seq",
    )
    .bind(org_id)
    .bind(log_id)
    .fetch_all(ex)
    .await
}

pub async fn events_of(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    attempt_ids: &[Uuid],
) -> sqlx::Result<Vec<EventRow>> {
    sqlx::query_as(
        "SELECT attempt_id, source, status, error_code, occurred_at, applied
           FROM app.notification_status_events
          WHERE org_id = $1 AND attempt_id = ANY($2)
          ORDER BY occurred_at, recorded_at, id",
    )
    .bind(org_id)
    .bind(attempt_ids)
    .fetch_all(ex)
    .await
}

pub async fn stats_counts(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<StatsRow>> {
    sqlx::query_as(
        "SELECT channel::text AS channel, provider,
                count(*) AS total,
                count(*) FILTER (WHERE status = 'delivered') AS delivered,
                count(*) FILTER (WHERE status IN ('undelivered', 'failed', 'expired', 'bounced')) AS failed,
                count(*) FILTER (WHERE status = 'suppressed') AS suppressed,
                count(*) FILTER (WHERE status IN ('queued', 'sent')) AS pending,
                count(*) FILTER (WHERE status IN ('logged', 'skipped')) AS skipped,
                count(*) FILTER (WHERE delivered_via = 'rcs') AS delivered_via_rcs,
                count(*) FILTER (WHERE delivered_via = 'sms') AS delivered_via_sms
           FROM app.notification_log
          WHERE org_id = $1
            AND (created_at AT TIME ZONE 'Africa/Accra')::date >= $2
            AND (created_at AT TIME ZONE 'Africa/Accra')::date < $3
          GROUP BY channel, provider
          ORDER BY channel, provider",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

pub async fn stats_costs(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<StatsCost>> {
    sqlx::query_as(
        "WITH latest AS (
            SELECT DISTINCT ON (a.log_id) a.log_id, a.cost_minor, a.cost_currency
              FROM app.notification_attempts a
              JOIN app.notification_log l ON l.id = a.log_id AND l.org_id = a.org_id
             WHERE a.org_id = $1
               AND (l.created_at AT TIME ZONE 'Africa/Accra')::date >= $2
               AND (l.created_at AT TIME ZONE 'Africa/Accra')::date < $3
             ORDER BY a.log_id, a.seq DESC)
         SELECT l.channel::text AS channel, l.provider, latest.cost_currency AS currency,
                sum(latest.cost_minor)::bigint AS amount_minor
           FROM latest
           JOIN app.notification_log l ON l.id = latest.log_id
          WHERE latest.cost_minor IS NOT NULL AND latest.cost_currency IS NOT NULL
          GROUP BY l.channel, l.provider, latest.cost_currency
          ORDER BY l.channel, l.provider, latest.cost_currency",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuestContact {
    pub email: String,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
}

pub async fn guest_contact(
    ex: impl PgExecutor<'_>,
    user_id: Uuid,
) -> sqlx::Result<Option<GuestContact>> {
    sqlx::query_as(
        "SELECT email, email_verified, phone, phone_verified FROM app.users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StaffRecipient {
    pub user_id: Uuid,
    pub email: Option<String>,
    pub phone: Option<String>,
}

pub async fn staff_recipients_with_phone(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    roles: &[&str],
) -> sqlx::Result<Vec<StaffRecipient>> {
    let roles: Vec<String> = roles.iter().map(|role| (*role).to_owned()).collect();
    sqlx::query_as(
        "SELECT u.id AS user_id,
                CASE WHEN u.email_verified AND u.email NOT LIKE '%@phone.ebaar.invalid'
                     THEN u.email END AS email,
                CASE WHEN u.phone_verified AND length(u.phone) = 13 AND u.phone LIKE '+233%'
                     THEN u.phone END AS phone
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND m.role::text = ANY($2::text[])
          ORDER BY u.id",
    )
    .bind(org_id)
    .bind(&roles)
    .fetch_all(ex)
    .await
}

pub async fn staff_recipients(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT u.email
           FROM app.members m
           JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND m.role IN ('owner', 'admin', 'manager', 'support')
            AND u.email_verified
            AND u.email NOT LIKE '%@phone.ebaar.invalid'
          ORDER BY u.email",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub struct DispatchLog<'a> {
    pub org_id: Uuid,
    pub channel: NotificationChannel,
    pub provider: &'a str,
    pub template: &'a str,
    pub route: Option<&'a str>,
    pub recipient_masked: &'a str,
    pub recipient_hash: &'a str,
    pub reservation_id: Option<Uuid>,
    pub status: NotificationStatus,
    pub error: Option<&'a str>,
    pub test: bool,
}

pub async fn insert_dispatch(ex: impl PgExecutor<'_>, row: &DispatchLog<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.notification_log
             (org_id, channel, provider, template, route, recipient_masked, recipient_hash,
              reservation_id, status, error, test)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id",
    )
    .bind(row.org_id)
    .bind(row.channel)
    .bind(row.provider)
    .bind(row.template)
    .bind(row.route)
    .bind(row.recipient_masked)
    .bind(row.recipient_hash)
    .bind(row.reservation_id)
    .bind(row.status)
    .bind(row.error)
    .bind(row.test)
    .fetch_one(ex)
    .await
}

pub struct Mirror<'a> {
    pub provider: &'a str,
    pub status: NotificationStatus,
    pub provider_message_id: Option<&'a str>,
    pub error: Option<&'a str>,
    pub test: bool,
    pub attempt_count: i16,
    pub final_status: bool,
}

pub async fn mirror(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    mirror: &Mirror<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.notification_log
            SET provider = $3, status = $4, provider_message_id = $5, error = $6, test = $7,
                attempt_count = $8,
                final_at = CASE WHEN $9 THEN now() ELSE final_at END
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(mirror.provider)
    .bind(mirror.status)
    .bind(mirror.provider_message_id)
    .bind(mirror.error)
    .bind(mirror.test)
    .bind(mirror.attempt_count)
    .bind(mirror.final_status)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn fail_latest_queued(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    template: &str,
    recipient_hash: &str,
    error: &str,
) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "UPDATE app.notification_log
            SET status = 'failed', error = $4, final_at = now()
          WHERE id = (SELECT id FROM app.notification_log
                       WHERE org_id = $1 AND template = $2 AND recipient_hash = $3
                         AND status = 'queued'
                       ORDER BY created_at DESC, id DESC
                       LIMIT 1)
         RETURNING id, provider",
    )
    .bind(org_id)
    .bind(template)
    .bind(recipient_hash)
    .bind(error)
    .fetch_optional(ex)
    .await
}
