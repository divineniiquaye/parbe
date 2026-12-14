use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::NotificationStatus;

#[derive(Debug, Clone, Copy)]
pub struct Transition<'a> {
    pub org_id: Uuid,
    pub attempt_id: Uuid,
    pub log_id: Uuid,
    pub source: &'static str,
    pub status: NotificationStatus,
    pub provider_event_id: Option<&'a str>,
    pub error_code: Option<&'a str>,
    pub delivered_via: Option<&'a str>,
    pub at: OffsetDateTime,
    pub segments: Option<i16>,
    pub refunded: Option<bool>,
    pub cost: Option<(i64, &'a str)>,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct Found {
    pub id: Uuid,
    pub log_id: Uuid,
    pub status: NotificationStatus,
    pub is_final: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Due {
    pub id: Uuid,
    pub log_id: Uuid,
    pub provider: String,
    pub provider_message_id: Option<String>,
    pub check_count: i16,
    pub created_at: OffsetDateTime,
    pub final_before: bool,
}

pub async fn claim_event(
    conn: &mut PgConnection,
    provider: &str,
    event_id: &str,
    payload: &Value,
) -> sqlx::Result<bool> {
    let claimed: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO app.provider_events (provider, provider_event_id, payload, status)
         VALUES ($1::app.provider, $2, $3, 'received')
         ON CONFLICT (provider, provider_event_id) DO NOTHING
         RETURNING id",
    )
    .bind(provider)
    .bind(event_id)
    .bind(payload)
    .fetch_optional(conn)
    .await?;
    Ok(claimed.is_some())
}

pub async fn mark_event(
    conn: &mut PgConnection,
    provider: &str,
    event_id: &str,
    status: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.provider_events SET status = $3, processed_at = now()
          WHERE provider = $1::app.provider AND provider_event_id = $2",
    )
    .bind(provider)
    .bind(event_id)
    .bind(status)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn find_attempt(
    conn: &mut PgConnection,
    org_id: Uuid,
    provider: &str,
    message_id: &str,
) -> sqlx::Result<Option<Found>> {
    sqlx::query_as(
        "SELECT id, log_id, status, final_at IS NOT NULL AS is_final
           FROM app.notification_attempts
          WHERE org_id = $1 AND provider = $2 AND provider_message_id = $3",
    )
    .bind(org_id)
    .bind(provider)
    .bind(message_id)
    .fetch_optional(conn)
    .await
}

pub async fn transition(conn: &mut PgConnection, input: &Transition<'_>) -> sqlx::Result<bool> {
    let (cost_minor, cost_currency) = match input.cost {
        Some((minor, currency)) => (Some(minor), Some(currency)),
        None => (None, None),
    };
    let applied_log: Option<Uuid> = sqlx::query_scalar(
        "UPDATE app.notification_attempts
            SET status        = $3::app.notification_status,
                final_at      = CASE WHEN $4 THEN $5 ELSE final_at END,
                delivered_at  = CASE WHEN $3::app.notification_status = 'delivered' THEN $5 ELSE delivered_at END,
                sent_at       = CASE WHEN $3::app.notification_status = 'sent' AND sent_at IS NULL THEN $5 ELSE sent_at END,
                delivered_via = COALESCE($6, delivered_via),
                error_code    = COALESCE($7, error_code),
                segments      = COALESCE($8, segments),
                refunded      = COALESCE($9, refunded),
                cost_minor    = COALESCE($10, cost_minor),
                cost_currency = COALESCE($11, cost_currency),
                next_check_at = CASE
                    WHEN NOT $4 THEN next_check_at
                    WHEN provider = 'onesignal' AND $3::app.notification_status = 'delivered' AND $6 IS NULL
                        THEN now() + interval '2 minutes'
                    ELSE NULL END
          WHERE org_id = $1 AND id = $2
            AND (
                  (final_at IS NULL
                     AND (CASE WHEN status = 'queued' THEN 1 WHEN status = 'sent' THEN 2 ELSE 3 END)
                         <= (CASE WHEN $3::app.notification_status = 'queued' THEN 1
                                  WHEN $3::app.notification_status = 'sent' THEN 2 ELSE 3 END))
               OR (status = 'expired' AND $3::app.notification_status = 'delivered')
                )
        RETURNING log_id",
    )
    .bind(input.org_id)
    .bind(input.attempt_id)
    .bind(input.status)
    .bind(input.status_is_final())
    .bind(input.at)
    .bind(input.delivered_via)
    .bind(input.error_code)
    .bind(input.segments)
    .bind(input.refunded)
    .bind(cost_minor)
    .bind(cost_currency)
    .fetch_optional(&mut *conn)
    .await?;
    let applied = applied_log.is_some();
    record_event(conn, input, applied).await?;
    if applied {
        mirror_latest(conn, input.org_id, input.log_id).await?;
    }
    Ok(applied)
}

impl Transition<'_> {
    #[must_use]
    pub fn status_is_final(&self) -> bool {
        is_final(self.status)
    }
}

#[must_use]
pub fn is_final(status: NotificationStatus) -> bool {
    matches!(
        status,
        NotificationStatus::Delivered
            | NotificationStatus::Undelivered
            | NotificationStatus::Failed
            | NotificationStatus::Expired
            | NotificationStatus::Bounced
            | NotificationStatus::Suppressed
            | NotificationStatus::Logged
            | NotificationStatus::Skipped
    )
}

pub async fn record_unchanged(conn: &mut PgConnection, input: &Transition<'_>) -> sqlx::Result<()> {
    record_event(conn, input, false).await
}

async fn record_event(
    conn: &mut PgConnection,
    input: &Transition<'_>,
    applied: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.notification_status_events
            (org_id, attempt_id, source, status, provider_event_id, error_code, occurred_at, applied)
         VALUES ($1, $2, $3, $4::app.notification_status, $5, $6, $7, $8)",
    )
    .bind(input.org_id)
    .bind(input.attempt_id)
    .bind(input.source)
    .bind(input.status)
    .bind(input.provider_event_id)
    .bind(input.error_code)
    .bind(input.at)
    .bind(applied)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn mirror_latest(
    conn: &mut PgConnection,
    org_id: Uuid,
    log_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "WITH latest AS (
            SELECT provider, status, delivered_via, final_at, provider_message_id
              FROM app.notification_attempts
             WHERE org_id = $1 AND log_id = $2
             ORDER BY seq DESC
             LIMIT 1)
         UPDATE app.notification_log AS l
            SET provider = latest.provider,
                status = latest.status,
                delivered_via = latest.delivered_via,
                final_at = latest.final_at,
                provider_message_id = COALESCE(latest.provider_message_id, l.provider_message_id),
                attempt_count = (SELECT count(*) FROM app.notification_attempts
                                  WHERE org_id = $1 AND log_id = $2)::smallint
           FROM latest
          WHERE l.org_id = $1 AND l.id = $2",
    )
    .bind(org_id)
    .bind(log_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn learn_channel(
    conn: &mut PgConnection,
    org_id: Uuid,
    attempt_id: Uuid,
    log_id: Uuid,
    via: &str,
    at: OffsetDateTime,
) -> sqlx::Result<bool> {
    let changed: Option<Uuid> = sqlx::query_scalar(
        "UPDATE app.notification_attempts
            SET delivered_via = $3, next_check_at = NULL
          WHERE org_id = $1 AND id = $2 AND final_at IS NOT NULL AND delivered_via IS NULL
        RETURNING id",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(via)
    .fetch_optional(&mut *conn)
    .await?;
    if changed.is_none() {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO app.notification_status_events
            (org_id, attempt_id, source, status, occurred_at, applied)
         VALUES ($1, $2, 'reconcile', 'delivered', $3, true)",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(at)
    .execute(&mut *conn)
    .await?;
    mirror_latest(conn, org_id, log_id).await?;
    Ok(true)
}

pub async fn claim_due(
    conn: &mut PgConnection,
    org_id: Uuid,
    now: OffsetDateTime,
    onesignal: bool,
    limit: i64,
) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as(
        "WITH due AS (
            SELECT id
              FROM app.notification_attempts
             WHERE org_id = $1
               AND next_check_at <= $2
               AND provider_message_id IS NOT NULL
               AND (final_at IS NULL OR (provider = 'onesignal' AND status = 'delivered' AND delivered_via IS NULL))
               AND ((provider = 'onesignal') = $3)
             ORDER BY next_check_at, id
             LIMIT $4
             FOR UPDATE SKIP LOCKED)
         UPDATE app.notification_attempts AS a
            SET check_count = (a.check_count + 1)::smallint,
                next_check_at = CASE
                    WHEN a.final_at IS NOT NULL THEN NULL
                    WHEN a.check_count + 1 = 1 THEN a.created_at + interval '30 minutes'
                    WHEN a.check_count + 1 = 2 THEN a.created_at + interval '2 hours'
                    WHEN a.check_count + 1 = 3 THEN a.created_at + interval '6 hours'
                    WHEN a.check_count + 1 = 4 THEN a.created_at + interval '25 hours'
                    ELSE NULL END
           FROM due
          WHERE a.id = due.id
        RETURNING a.id, a.log_id, a.provider, a.provider_message_id, a.check_count, a.created_at,
                  (a.final_at IS NOT NULL) AS final_before",
    )
    .bind(org_id)
    .bind(now)
    .bind(onesignal)
    .bind(limit)
    .fetch_all(conn)
    .await
}

pub async fn restore_due(
    conn: &mut PgConnection,
    org_id: Uuid,
    ids: &[Uuid],
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE app.notification_attempts
            SET check_count = GREATEST(check_count - 1, 0)::smallint,
                next_check_at = $3
          WHERE org_id = $1 AND id = ANY($2)",
    )
    .bind(org_id)
    .bind(ids)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(done.rows_affected())
}

pub async fn revoke_web_push(
    conn: &mut PgConnection,
    org_id: Uuid,
    subscription_id: &str,
) -> sqlx::Result<u64> {
    let revoked = sqlx::query(
        "UPDATE app.push_subscriptions SET revoked_at = now()
          WHERE org_id = $1 AND surface = 'web' AND subscription_id = $2 AND revoked_at IS NULL",
    )
    .bind(org_id)
    .bind(subscription_id)
    .execute(conn)
    .await?;
    Ok(revoked.rows_affected())
}

pub async fn expire_if_pending(
    conn: &mut PgConnection,
    org_id: Uuid,
    attempt_id: Uuid,
    log_id: Uuid,
    at: OffsetDateTime,
) -> sqlx::Result<bool> {
    let expired: Option<Uuid> = sqlx::query_scalar(
        "UPDATE app.notification_attempts
            SET status = 'expired', final_at = $3, next_check_at = NULL
          WHERE org_id = $1 AND id = $2 AND final_at IS NULL
        RETURNING id",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(at)
    .fetch_optional(&mut *conn)
    .await?;
    if expired.is_none() {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO app.notification_status_events
            (org_id, attempt_id, source, status, occurred_at, applied)
         VALUES ($1, $2, 'reconcile', 'expired', $3, true)",
    )
    .bind(org_id)
    .bind(attempt_id)
    .bind(at)
    .execute(&mut *conn)
    .await?;
    mirror_latest(conn, org_id, log_id).await?;
    Ok(true)
}
