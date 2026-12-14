use sqlx::PgExecutor;
use uuid::Uuid;

use super::sent::SmsDetails;
use crate::enums::NotificationStatus;

pub struct NewAttempt<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub log_id: Uuid,
    pub seq: i16,
    pub provider: &'a str,
    pub status: NotificationStatus,
    pub test: bool,
    pub error_code: Option<&'a str>,
    pub error: Option<&'a str>,
}

pub struct Answer<'a> {
    pub provider: &'a str,
    pub status: NotificationStatus,
    pub provider_message_id: Option<&'a str>,
    pub error_code: Option<&'a str>,
    pub error: Option<&'a str>,
    pub sms: &'a SmsDetails,
    pub test: bool,
    pub next_check: bool,
    pub final_status: bool,
}

pub async fn insert(ex: impl PgExecutor<'_>, attempt: &NewAttempt<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.notification_attempts
            (id, org_id, log_id, seq, provider, status, test, error_code, error, final_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                 CASE WHEN $6::app.notification_status IN ('skipped', 'logged', 'failed', 'suppressed')
                      THEN now() END)",
    )
    .bind(attempt.id)
    .bind(attempt.org_id)
    .bind(attempt.log_id)
    .bind(attempt.seq)
    .bind(attempt.provider)
    .bind(attempt.status)
    .bind(attempt.test)
    .bind(attempt.error_code)
    .bind(attempt.error)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn answer(
    ex: impl PgExecutor<'_> + Copy,
    org_id: Uuid,
    attempt_id: Uuid,
    answer: &Answer<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.notification_attempts
            SET provider = $3, status = $4, provider_message_id = $5, error_code = $6, error = $7,
                segments = $8, encoding = $9, cost_minor = $10, cost_currency = $11, test = $12,
                sent_at = CASE WHEN $4 = 'sent' THEN now() ELSE sent_at END,
                final_at = CASE WHEN $13 THEN now() ELSE final_at END,
                next_check_at = CASE WHEN $14 THEN now() + interval '10 minutes' END
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(answer.provider)
    .bind(answer.status)
    .bind(answer.provider_message_id)
    .bind(answer.error_code)
    .bind(answer.error)
    .bind(answer.sms.segments)
    .bind(answer.sms.encoding)
    .bind(answer.sms.cost_minor)
    .bind(answer.sms.cost_currency.as_deref())
    .bind(answer.test)
    .bind(answer.final_status)
    .bind(answer.next_check)
    .execute(ex)
    .await?;
    sqlx::query(
        "INSERT INTO app.notification_status_events
            (org_id, attempt_id, source, status, error_code, occurred_at, applied)
         VALUES ($1, $2, 'send', $3, $4, now(), true)",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(answer.status)
    .bind(answer.error_code)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn international_sent_today(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_log
          WHERE org_id = $1
            AND route = 'international_sms'
            AND status <> 'skipped'
            AND created_at >= (date_trunc('day', now() AT TIME ZONE 'Africa/Accra') AT TIME ZONE 'Africa/Accra')",
    )
    .bind(org_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct IntlWindow {
    pub in_hour: i64,
    pub wait: Option<f64>,
}

pub async fn intl_codes_window(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    prefix: Option<&str>,
) -> sqlx::Result<IntlWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_hour,
                EXTRACT(EPOCH FROM (min(created_at) + interval '1 hour' - now()))::float8 AS wait
           FROM app.notification_log
          WHERE org_id = $1
            AND route = 'international_sms'
            AND template = 'otp_sms'
            AND status <> 'skipped'
            AND created_at > now() - interval '1 hour'
            AND ($2::text IS NULL OR left(recipient_masked, length($2::text)) = $2::text)",
    )
    .bind(org_id)
    .bind(prefix)
    .fetch_one(ex)
    .await
}

pub async fn lock_international(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("international:{org_id}"))
        .execute(ex)
        .await?;
    Ok(())
}

pub async fn fail_queued(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    log_id: Uuid,
    error_code: &str,
    error: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "WITH failed AS (
            UPDATE app.notification_attempts
               SET status = 'failed', error_code = $3, error = $4, final_at = now()
             WHERE org_id = $1 AND log_id = $2 AND status = 'queued'
            RETURNING id, org_id)
         INSERT INTO app.notification_status_events
            (org_id, attempt_id, source, status, error_code, occurred_at, applied)
         SELECT org_id, id, 'send', 'failed', $3, now(), true FROM failed",
    )
    .bind(org_id)
    .bind(log_id)
    .bind(error_code)
    .bind(error)
    .execute(ex)
    .await?;
    Ok(())
}
