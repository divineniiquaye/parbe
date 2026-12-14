use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

use super::super::repo::{CONV, ConvRow, MessageRow, Summary};

#[derive(Debug, Clone, FromRow)]
pub struct TicketRow {
    pub org_id: Uuid,
    pub kind: String,
    pub visitor_id: Option<Uuid>,
    pub guest_user_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
}

pub async fn consume_ticket(
    ex: impl PgExecutor<'_>,
    token: &str,
) -> sqlx::Result<Option<TicketRow>> {
    sqlx::query_as(
        "UPDATE app.chat_tickets
            SET used_at = now()
          WHERE token_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex')
            AND used_at IS NULL
            AND expires_at > now()
         RETURNING org_id, kind, visitor_id, guest_user_id, user_id",
    )
    .bind(token)
    .fetch_optional(ex)
    .await
}

// The conversation a visitor socket may deliver (`data-model.md` §10.5.1, §10.5.13): the open one
// for this browser and person, else one closed less than 24 hours ago.
// A conversation linked to a guest is never returned for an anonymous ticket (`guest_user_id` must
// match exactly).
pub async fn visitor_conversation(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
) -> sqlx::Result<Option<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.visitor_id = $2
            AND c.guest_user_id IS NOT DISTINCT FROM $3
            AND (c.status = 'open'
                 OR (c.status = 'closed' AND c.closed_at > now() - interval '24 hours'))
          ORDER BY (c.status = 'open') DESC, c.last_message_at DESC
          LIMIT 1"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(visitor)
        .bind(guest)
        .fetch_optional(ex)
        .await
}

pub async fn conversation(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ConvRow>> {
    super::super::repo::conv_by_id(ex, org, id).await
}

pub async fn messages_after(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    after: i32,
    limit: i64,
) -> sqlx::Result<Vec<MessageRow>> {
    super::super::repo::messages_after(ex, org, conversation, after, limit).await
}

pub async fn summary(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<Summary> {
    super::super::repo::summary(ex, org).await
}
