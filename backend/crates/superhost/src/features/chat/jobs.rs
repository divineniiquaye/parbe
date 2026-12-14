use std::time::Duration;

use serde_json::json;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::time::Instant;
use uuid::Uuid;

use crate::audit::{self, Change};
use crate::features::notifications::service::{
    self as notifications, ChatDigestSent, ChatQuote, ChatReplyMessage, Context,
};
use crate::features::notifications::templates;
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub const ESCALATE_JOB: &str = "chat.escalate";
pub const FOLLOWUP_JOB: &str = "chat.visitor_followup";
pub const PURGE_JOB: &str = "chat.purge";
pub const FOLLOWUP_BATCH: u32 = 20;
const SMS_CAP: i64 = 12;
const STOP_MARGIN: Duration = Duration::from_secs(3);
const WRITE_MARGIN: Duration = Duration::from_secs(1);

// ---------------------------------------------------------------------------------------------
// chat.escalate (`data-model.md` §10.5.10)
// ---------------------------------------------------------------------------------------------

pub struct EscalateJob;

impl Job for EscalateJob {
    fn name(&self) -> &'static str {
        ESCALATE_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| failure(ESCALATE_JOB, error))?
            else {
                // No storefront yet: there is nothing to escalate and no org to audit against.
                return Ok(0);
            };
            let notif =
                Context::from_state(ctx.state).map_err(|error| failure(ESCALATE_JOB, error))?;
            let now = ctx.started_at;

            // Steps 1–4: gate, claim, cap and insert in one transaction under the org's lock. The
            // claim commits before anything is sent (`data-model.md` §10.7).
            let (escalation_id, count, oldest, sms) = {
                let mut tx = ctx
                    .pool
                    .begin()
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                lock_escalations(&mut tx, org_id)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                if digest_within_the_hour(&mut tx, org_id, now)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?
                {
                    // Nothing is claimed: a conversation that waited through the gate keeps
                    // `escalated_for` null and joins the next digest.
                    tx.commit()
                        .await
                        .map_err(|error| failure(ESCALATE_JOB, error))?;
                    return Ok(0);
                }
                if claim_waiting(&mut tx, org_id, now)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?
                    == 0
                {
                    tx.commit()
                        .await
                        .map_err(|error| failure(ESCALATE_JOB, error))?;
                    return Ok(0);
                }
                let totals = waiting_totals(&mut tx, org_id, now)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                let sms = !sms_cap_reached(&mut tx, org_id, now)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                let id = insert_escalation(&mut tx, org_id, totals.count, sms, now)
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                tx.commit()
                    .await
                    .map_err(|error| failure(ESCALATE_JOB, error))?;
                (id, totals.count, totals.oldest, sms)
            };

            if !sms {
                // One error line per digest the cap withholds, the org id only
                // (`data-model.md` §10.5.10): never a recipient, contact or message.
                tracing::error!(org_id = %org_id, "chat escalation SMS daily cap reached");
            }
            let oldest_wait = oldest.map_or(TimeDuration::ZERO, |since| {
                (now - since).max(TimeDuration::ZERO)
            });
            let send_budget = deadline
                .saturating_duration_since(Instant::now())
                .saturating_sub(WRITE_MARGIN);
            let sent = match tokio::time::timeout(
                send_budget,
                notifications::send_chat_waiting_digest(&notif, org_id, count, oldest_wait, sms),
            )
            .await
            {
                Ok(sent) => sent,
                Err(_) => {
                    // Some recipients may have been reached; the swallowed answer means their
                    // count is unknown. Sends are at most once, so they are never retried.
                    tracing::warn!(org_id = %org_id, "the chat digest send did not finish inside the tick budget");
                    ChatDigestSent::default()
                }
            };

            // The row's counts are the recipients the send reached (`data-model.md` §10.5.10).
            set_escalation_counts(ctx.pool, org_id, escalation_id, sent)
                .await
                .map_err(|error| failure(ESCALATE_JOB, error))?;
            Ok(1)
        })
    }
}

async fn lock_escalations(conn: &mut PgConnection, org: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("chat.escalate:{org}"))
        .execute(conn)
        .await?;
    Ok(())
}

async fn digest_within_the_hour(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.chat_escalations
                         WHERE org_id = $1 AND created_at > $2 - interval '60 minutes')",
    )
    .bind(org)
    .bind(now)
    .fetch_one(conn)
    .await
}

async fn claim_waiting(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let claimed: Vec<Uuid> = sqlx::query_scalar(
        "WITH due AS (
             SELECT c.id, c.awaiting_since
               FROM app.chat_conversations c
              WHERE c.org_id = $1 AND c.awaiting_since IS NOT NULL
                AND c.awaiting_since <= $2 - interval '60 minutes'
                AND c.escalated_for IS DISTINCT FROM c.awaiting_since
              ORDER BY c.awaiting_since, c.id
                FOR UPDATE SKIP LOCKED
         )
         UPDATE app.chat_conversations c
            SET escalated_for = due.awaiting_since
           FROM due
          WHERE c.id = due.id
         RETURNING c.id",
    )
    .bind(org)
    .bind(now)
    .fetch_all(conn)
    .await?;
    Ok(u64::try_from(claimed.len()).unwrap_or(u64::MAX))
}

#[derive(Debug, Clone, Copy, FromRow)]
struct WaitingTotals {
    count: i64,
    oldest: Option<OffsetDateTime>,
}

async fn waiting_totals(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<WaitingTotals> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS count, min(c.awaiting_since) AS oldest
           FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.awaiting_since IS NOT NULL
            AND c.awaiting_since <= $2 - interval '60 minutes'",
    )
    .bind(org)
    .bind(now)
    .fetch_one(conn)
    .await
}

async fn sms_cap_reached(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let sent: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM app.chat_escalations
          WHERE org_id = $1 AND sms_sent AND created_at > $2 - interval '24 hours'",
    )
    .bind(org)
    .bind(now)
    .fetch_one(conn)
    .await?;
    Ok(sent >= SMS_CAP)
}

async fn insert_escalation(
    conn: &mut PgConnection,
    org: Uuid,
    count: i64,
    sms: bool,
    now: OffsetDateTime,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_escalations (org_id, conversation_count, sms_sent, created_at)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(org)
    .bind(i32::try_from(count).unwrap_or(i32::MAX))
    .bind(sms)
    .bind(now)
    .fetch_one(conn)
    .await
}

async fn set_escalation_counts(
    pool: &PgPool,
    org: Uuid,
    id: Uuid,
    sent: ChatDigestSent,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_escalations SET email_recipients = $3, sms_recipients = $4
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(id)
    .bind(i32::try_from(sent.emails).unwrap_or(i32::MAX))
    .bind(i32::try_from(sent.sms).unwrap_or(i32::MAX))
    .execute(pool)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// chat.visitor_followup (`data-model.md` §10.5.11)
// ---------------------------------------------------------------------------------------------

pub struct VisitorFollowupJob;

impl Job for VisitorFollowupJob {
    fn name(&self) -> &'static str {
        FOLLOWUP_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| failure(FOLLOWUP_JOB, error))?
            else {
                return Ok(0);
            };
            let notif =
                Context::from_state(ctx.state).map_err(|error| failure(FOLLOWUP_JOB, error))?;
            let now = ctx.started_at;
            let mut processed = 0_u32;

            for _ in 0..FOLLOWUP_BATCH {
                if deadline.saturating_duration_since(Instant::now()) < STOP_MARGIN {
                    // The rest stays unclaimed and due again on the next tick.
                    break;
                }
                let mut tx = ctx
                    .pool
                    .begin()
                    .await
                    .map_err(|error| failure(FOLLOWUP_JOB, error))?;
                let Some(candidate) = next_followup(&mut tx, org_id, now)
                    .await
                    .map_err(|error| failure(FOLLOWUP_JOB, error))?
                else {
                    tx.commit()
                        .await
                        .map_err(|error| failure(FOLLOWUP_JOB, error))?;
                    break;
                };
                // The quotes travel with the email only; an SMS names no staff member and no text.
                let quotes = match candidate.email.is_some() {
                    true => {
                        followup_quotes(&mut *tx, org_id, candidate.id, candidate.visitor_read_seq)
                            .await
                            .map_err(|error| failure(FOLLOWUP_JOB, error))?
                    }
                    false => Vec::new(),
                };
                let claimed =
                    claim_followup(&mut tx, org_id, candidate.id, candidate.staff_seq, now)
                        .await
                        .map_err(|error| failure(FOLLOWUP_JOB, error))?;
                // The claim commits before the send: a crash or timeout never sends twice.
                tx.commit()
                    .await
                    .map_err(|error| failure(FOLLOWUP_JOB, error))?;
                if !claimed {
                    continue;
                }

                // Both channels, each at most once in this episode: the email first, then the SMS. The email may
                // take half of the remaining budget, so a slow email leaves the text some time. A send that does
                // not finish is logged `failed` (the provider may have accepted it, so it counts toward the caps)
                // and is never retried.
                let budget = deadline
                    .saturating_duration_since(Instant::now())
                    .saturating_sub(WRITE_MARGIN);
                let mut timed_out = false;
                if let Some(to) = candidate.email.as_deref() {
                    let borrowed: Vec<ChatQuote<'_>> = quotes
                        .iter()
                        .map(|quote| ChatQuote {
                            staff_first_name: &quote.staff_first_name,
                            text: &quote.text,
                        })
                        .collect();
                    let message = ChatReplyMessage {
                        org_id,
                        to,
                        name: &candidate.name,
                        quotes: &borrowed,
                    };
                    let email = tokio::time::timeout(
                        budget / 2,
                        notifications::send_chat_reply_visitor(&notif, &message),
                    )
                    .await;
                    if email.is_err() {
                        timed_out = true;
                        notifications::record_chat_reply_email_timeout(&notif, org_id, to).await;
                    }
                }
                if let Some(phone) = candidate.phone.as_deref() {
                    let sms_budget = deadline
                        .saturating_duration_since(Instant::now())
                        .saturating_sub(WRITE_MARGIN);
                    let sms = tokio::time::timeout(
                        sms_budget,
                        notifications::send_chat_reply_visitor_sms(&notif, org_id, phone),
                    )
                    .await;
                    if sms.is_err() {
                        timed_out = true;
                        notifications::record_chat_reply_sms_timeout(&notif, org_id, phone).await;
                    }
                }
                processed += 1;
                if timed_out {
                    tracing::warn!(
                        org_id = %org_id,
                        conversation_id = %candidate.id,
                        "the chat follow-up send did not finish inside the tick budget"
                    );
                    break;
                }
            }
            Ok(processed)
        })
    }
}

#[derive(Debug, Clone, FromRow)]
struct FollowupCandidate {
    id: Uuid,
    visitor_read_seq: i32,
    staff_seq: i32,
    email: Option<String>,
    phone: Option<String>,
    name: String,
}

async fn next_followup(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Option<FollowupCandidate>> {
    sqlx::query_as(
        "SELECT c.id, c.visitor_read_seq, ls.seq AS staff_seq,
                COALESCE(c.contact_email,
                         CASE WHEN u.email_verified AND u.email NOT LIKE '%@phone.ebaar.invalid'
                              THEN u.email END) AS email,
                COALESCE(c.contact_phone,
                         CASE WHEN u.phone_verified THEN u.phone END) AS phone,
                COALESCE(NULLIF(btrim(c.contact_name), ''), NULLIF(btrim(u.name), ''), 'there')
                    AS name
           FROM app.chat_conversations c
           JOIN LATERAL (
                SELECT m.seq, m.created_at
                  FROM app.chat_messages m
                 WHERE m.org_id = c.org_id AND m.conversation_id = c.id
                   AND m.author_kind = 'staff'
                 ORDER BY m.seq DESC
                 LIMIT 1
           ) ls ON true
           LEFT JOIN app.users u ON u.id = c.guest_user_id
          WHERE c.org_id = $1
            AND ls.seq > c.visitor_read_seq
            AND ls.seq > c.visitor_notified_seq
            AND ls.created_at <= $2 - interval '30 minutes'
            AND NOT EXISTS (
                 SELECT 1 FROM app.chat_messages v
                  WHERE v.org_id = c.org_id AND v.conversation_id = c.id
                    AND v.author_kind = 'visitor' AND v.seq > ls.seq)
            AND (c.visitor_notified_at IS NULL
                 OR c.visitor_notified_at <= $2 - interval '6 hours')
            AND (COALESCE(c.contact_email,
                          CASE WHEN u.email_verified AND u.email NOT LIKE '%@phone.ebaar.invalid'
                               THEN u.email END) IS NOT NULL
                 OR COALESCE(c.contact_phone,
                             CASE WHEN u.phone_verified THEN u.phone END) IS NOT NULL)
          ORDER BY ls.created_at, c.id
          LIMIT 1
            FOR UPDATE OF c SKIP LOCKED",
    )
    .bind(org)
    .bind(now)
    .fetch_optional(conn)
    .await
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowupQuote {
    pub staff_first_name: String,
    pub text: String,
}

pub async fn followup_quotes(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    after_seq: i32,
) -> sqlx::Result<Vec<FollowupQuote>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT COALESCE(NULLIF(split_part(btrim(u.name), ' ', 1), ''), 'Ebaar Homes') AS first_name,
                m.body
           FROM app.chat_messages m
           LEFT JOIN app.users u ON u.id = m.author_user_id
          WHERE m.org_id = $1 AND m.conversation_id = $2 AND m.author_kind = 'staff'
            AND m.seq > $3
          ORDER BY m.seq DESC
          LIMIT 3",
    )
    .bind(org)
    .bind(conversation)
    .bind(after_seq)
    .fetch_all(ex)
    .await?;
    // Newest first from SQL, chronological in the email: a follow-up reads like the conversation.
    Ok(rows
        .into_iter()
        .rev()
        .map(|(staff_first_name, text)| FollowupQuote {
            staff_first_name,
            text: text.chars().take(templates::CHAT_QUOTE_CHARS).collect(),
        })
        .collect())
}

async fn claim_followup(
    conn: &mut PgConnection,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let claimed: Option<Uuid> = sqlx::query_scalar(
        "UPDATE app.chat_conversations
            SET visitor_notified_seq = $3, visitor_notified_at = $4
          WHERE org_id = $1 AND id = $2
            AND visitor_notified_seq < $3 AND visitor_read_seq < $3
          RETURNING id",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(now)
    .fetch_optional(conn)
    .await?;
    Ok(claimed.is_some())
}

// ---------------------------------------------------------------------------------------------
// chat.purge (`data-model.md` §10.7)
// ---------------------------------------------------------------------------------------------

pub struct PurgeJob;

impl Job for PurgeJob {
    fn name(&self) -> &'static str {
        PURGE_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| failure(PURGE_JOB, error))?
            else {
                // Chat is storefront-only: without one there is nothing to purge and no org to
                // audit against.
                return Ok(0);
            };
            let now = ctx.started_at;
            let mut tx = ctx
                .pool
                .begin()
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            let tickets = delete_expired_tickets(&mut tx, org_id, now)
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            let conversations = delete_idle_conversations(&mut tx, org_id, now)
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            let visitors = delete_stale_visitors(&mut tx, org_id, now)
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            let client_hashes = clear_client_hashes(&mut tx, org_id, now)
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            audit::write(
                &mut tx,
                org_id,
                None,
                Change {
                    action: "retention.purge",
                    entity_type: "chat",
                    entity_id: None,
                    before: None,
                    after: Some(json!({
                        "tickets": tickets,
                        "conversations": conversations,
                        "visitors": visitors,
                        "clientHashes": client_hashes,
                    })),
                },
            )
            .await
            .map_err(|error| failure(PURGE_JOB, error))?;
            tx.commit()
                .await
                .map_err(|error| failure(PURGE_JOB, error))?;
            let processed = tickets
                .saturating_add(conversations)
                .saturating_add(visitors)
                .saturating_add(client_hashes);
            Ok(u32::try_from(processed).unwrap_or(u32::MAX))
        })
    }
}

async fn delete_expired_tickets(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let deleted = sqlx::query("DELETE FROM app.chat_tickets WHERE org_id = $1 AND expires_at < $2")
        .bind(org)
        .bind(now)
        .execute(conn)
        .await?;
    Ok(deleted.rows_affected())
}

async fn delete_idle_conversations(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let deleted = sqlx::query(
        "DELETE FROM app.chat_conversations
          WHERE org_id = $1 AND last_message_at < $2 - interval '24 months'",
    )
    .bind(org)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(deleted.rows_affected())
}

async fn delete_stale_visitors(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let deleted = sqlx::query(
        "DELETE FROM app.chat_visitors v
          WHERE v.org_id = $1 AND v.last_seen_at < $2 - interval '30 days'
            AND NOT EXISTS (SELECT 1 FROM app.chat_conversations c WHERE c.visitor_id = v.id)",
    )
    .bind(org)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(deleted.rows_affected())
}

async fn clear_client_hashes(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let cleared = sqlx::query(
        "UPDATE app.chat_conversations SET client_hash = NULL
          WHERE org_id = $1 AND client_hash IS NOT NULL
            AND created_at < $2 - interval '2 days'",
    )
    .bind(org)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(cleared.rows_affected())
}

fn failure(job: &str, error: impl std::fmt::Display) -> JobError {
    JobError::failed(format!("{job}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chat_job_has_its_contract_name_and_cadence() {
        assert_eq!(EscalateJob.name(), "chat.escalate");
        assert_eq!(EscalateJob.cadence(), Cadence::EveryTick);
        assert_eq!(VisitorFollowupJob.name(), "chat.visitor_followup");
        assert_eq!(VisitorFollowupJob.cadence(), Cadence::EveryTick);
        assert_eq!(PurgeJob.name(), "chat.purge");
        assert_eq!(PurgeJob.cadence(), Cadence::Daily);
    }
}
