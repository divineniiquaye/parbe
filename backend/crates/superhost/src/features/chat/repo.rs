// Hashes are computed in SQL (`sha256`), so the raw cookie, client hash and ticket are bound as
// parameters and never stored.

use sqlx::{FromRow, PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

pub const CONV: &str = "c.id, c.visitor_id, c.guest_user_id, c.status,
    c.contact_name, c.contact_email, c.contact_phone, c.awaiting_since, c.last_seq,
    c.first_page, c.first_staff_reply_at, c.last_message_at, c.closed_at, c.closed_by, c.created_at,
    (SELECT left(m.body, 120) FROM app.chat_messages m WHERE m.conversation_id = c.id
      ORDER BY m.seq DESC LIMIT 1) AS preview,
    (SELECT u.name FROM app.users u WHERE u.id = c.guest_user_id) AS guest_name,
    (SELECT u.name FROM app.users u WHERE u.id = c.closed_by) AS closed_by_name";

#[derive(Debug, Clone, FromRow)]
pub struct ConvRow {
    pub id: Uuid,
    pub visitor_id: Uuid,
    pub guest_user_id: Option<Uuid>,
    pub status: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub awaiting_since: Option<OffsetDateTime>,
    pub last_seq: i32,
    pub first_page: Option<String>,
    pub first_staff_reply_at: Option<OffsetDateTime>,
    pub last_message_at: OffsetDateTime,
    pub closed_at: Option<OffsetDateTime>,
    pub closed_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub preview: Option<String>,
    pub guest_name: Option<String>,
    pub closed_by_name: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct MessageRow {
    pub id: i64,
    pub seq: i32,
    pub author_kind: String,
    pub author_name: Option<String>,
    pub body: String,
    pub bot_answer_id: Option<Uuid>,
    pub client_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, FromRow)]
pub struct Waiting {
    pub awaiting_since: Option<OffsetDateTime>,
    pub ack_for: Option<OffsetDateTime>,
    pub guest_user_id: Option<Uuid>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Clone, Copy, FromRow)]
pub struct Window {
    pub n: i64,
    pub retry: Option<f64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Summary {
    pub waiting: i64,
    pub open: i64,
    pub oldest: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, FromRow)]
pub struct BotRow {
    pub id: Uuid,
    pub question: String,
    pub answer: String,
    pub position: i32,
    pub active: bool,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, FromRow)]
pub struct CannedRow {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub position: i32,
    pub updated_at: OffsetDateTime,
}

const MESSAGE_COLUMNS: &str = "m.id, m.seq, m.author_kind,
    CASE WHEN m.author_kind = 'staff' THEN NULLIF(split_part(btrim(u.name), ' ', 1), '') END AS author_name,
    m.body, m.bot_answer_id, m.client_id, m.created_at";

// ---------------------------------------------------------------------------------------------
// Visitors and the current conversation
// ---------------------------------------------------------------------------------------------

pub async fn upsert_visitor(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    cookie: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash)
         VALUES ($1, encode(sha256(convert_to($2, 'UTF8')), 'hex'))
         ON CONFLICT (token_hash) DO UPDATE
            SET last_seen_at = CASE WHEN app.chat_visitors.last_seen_at < now() - interval '1 minute'
                                    THEN now() ELSE app.chat_visitors.last_seen_at END
          WHERE app.chat_visitors.org_id = EXCLUDED.org_id
         RETURNING id",
    )
    .bind(org)
    .bind(cookie)
    .fetch_optional(ex)
    .await
}

pub async fn lock_current(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
) -> sqlx::Result<Option<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.visitor_id = $2 AND c.status = 'open'
            AND c.guest_user_id IS NOT DISTINCT FROM $3
          FOR UPDATE OF c"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(visitor)
        .bind(guest)
        .fetch_optional(ex)
        .await
}

pub async fn link_anonymous(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "UPDATE app.chat_conversations SET guest_user_id = $3
          WHERE org_id = $1 AND visitor_id = $2 AND status = 'open' AND guest_user_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM app.chat_conversations o
                             WHERE o.org_id = $1 AND o.visitor_id = $2 AND o.status = 'open'
                               AND o.guest_user_id = $3)
         RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .fetch_optional(ex)
    .await
}

pub async fn recent_closed(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
) -> sqlx::Result<Option<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.visitor_id = $2 AND c.status = 'closed'
            AND c.closed_at > now() - interval '24 hours'
            AND c.guest_user_id IS NOT DISTINCT FROM $3
          ORDER BY c.closed_at DESC LIMIT 1"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(visitor)
        .bind(guest)
        .fetch_optional(ex)
        .await
}

pub async fn conv_by_id(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ConvRow>> {
    let sql =
        format!("SELECT {CONV} FROM app.chat_conversations c WHERE c.org_id = $1 AND c.id = $2");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn conv_by_id_for_update(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.id = $2 FOR UPDATE OF c"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn insert_conversation(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
    client_hash: &str,
    first_page: Option<&str>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, guest_user_id, client_hash, first_page)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT DO NOTHING
         RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .bind(client_hash)
    .bind(first_page)
    .fetch_optional(ex)
    .await
}

pub async fn replay_for_visitor(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
    client_id: Uuid,
) -> sqlx::Result<Option<(Uuid, i32)>> {
    sqlx::query_as(
        "SELECT m.conversation_id, m.seq
           FROM app.chat_messages m
           JOIN app.chat_conversations c ON c.id = m.conversation_id
          WHERE m.org_id = $1 AND c.visitor_id = $2
            AND c.guest_user_id IS NOT DISTINCT FROM $3 AND m.client_id = $4
          LIMIT 1",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .bind(client_id)
    .fetch_optional(ex)
    .await
}

pub async fn seq_by_client(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    client_id: Uuid,
) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar(
        "SELECT seq FROM app.chat_messages
          WHERE org_id = $1 AND conversation_id = $2 AND client_id = $3",
    )
    .bind(org)
    .bind(conversation)
    .bind(client_id)
    .fetch_optional(ex)
    .await
}

// ---------------------------------------------------------------------------------------------
// Writes to a conversation (each runs inside the caller's transaction, on a locked row)
// ---------------------------------------------------------------------------------------------

pub async fn touch_visitor_message(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> sqlx::Result<Waiting> {
    sqlx::query_as(
        "UPDATE app.chat_conversations
            SET last_seq = $3, last_message_at = now(),
                handoff_at = COALESCE(handoff_at, now()),
                awaiting_since = COALESCE(awaiting_since, now())
          WHERE org_id = $1 AND id = $2
         RETURNING awaiting_since, ack_for, guest_user_id, contact_email, contact_phone",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .fetch_one(ex)
    .await
}

pub async fn touch_contact(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    name: &str,
    email: Option<&str>,
    phone: Option<&str>,
) -> sqlx::Result<Waiting> {
    sqlx::query_as(
        "UPDATE app.chat_conversations
            SET contact_name = $4, contact_email = $5, contact_phone = $6,
                last_seq = $3, last_message_at = now(),
                handoff_at = COALESCE(handoff_at, now()),
                awaiting_since = COALESCE(awaiting_since, now())
          WHERE org_id = $1 AND id = $2
         RETURNING awaiting_since, ack_for, guest_user_id, contact_email, contact_phone",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(name)
    .bind(email)
    .bind(phone)
    .fetch_one(ex)
    .await
}

pub async fn set_ack(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    awaiting: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations
            SET last_seq = $3, last_message_at = now(), ack_for = $4
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(awaiting)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn advance(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations SET last_seq = $3, last_message_at = now()
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn set_read(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations
            SET visitor_read_seq = GREATEST(visitor_read_seq, LEAST($3, last_seq))
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn staff_reply_fields(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations
            SET last_seq = $3, last_message_at = now(), awaiting_since = NULL,
                first_staff_reply_at = COALESCE(first_staff_reply_at, now())
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn close(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    actor: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations
            SET status = 'closed', closed_at = now(), closed_by = $3, awaiting_since = NULL
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .bind(actor)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn reopen(ex: impl PgExecutor<'_>, org: Uuid, conversation: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.chat_conversations SET status = 'open', closed_at = NULL, closed_by = NULL
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org)
    .bind(conversation)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn staff_online(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
                 SELECT 1 FROM app.chat_tickets t
                   JOIN app.members m ON m.org_id = t.org_id AND m.user_id = t.user_id
                  WHERE t.org_id = $1 AND t.kind = 'staff'
                    AND t.created_at > now() - interval '5 minutes'
                    AND m.role IN ('owner', 'admin', 'manager', 'support'))
             OR EXISTS (
                 SELECT 1 FROM app.chat_messages msg
                  WHERE msg.org_id = $1 AND msg.author_kind = 'staff'
                    AND msg.created_at > now() - interval '10 minutes')",
    )
    .bind(org)
    .fetch_one(ex)
    .await
}

pub async fn other_open_for_person(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
    except: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.chat_conversations o
                         WHERE o.org_id = $1 AND o.visitor_id = $2 AND o.status = 'open'
                           AND o.guest_user_id IS NOT DISTINCT FROM $3 AND o.id <> $4)",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .bind(except)
    .fetch_one(ex)
    .await
}

// ---------------------------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------------------------

pub struct NewMessage<'a> {
    pub org: Uuid,
    pub conversation: Uuid,
    pub seq: i32,
    pub author_kind: &'static str,
    pub author_user: Option<Uuid>,
    pub body: &'a str,
    pub bot_answer: Option<Uuid>,
    pub client_id: Option<Uuid>,
}

pub async fn insert_message(ex: impl PgExecutor<'_>, message: &NewMessage<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.chat_messages
           (org_id, conversation_id, seq, author_kind, author_user_id, body, bot_answer_id, client_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(message.org)
    .bind(message.conversation)
    .bind(message.seq)
    .bind(message.author_kind)
    .bind(message.author_user)
    .bind(message.body)
    .bind(message.bot_answer)
    .bind(message.client_id)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn messages_last(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<MessageRow>> {
    let sql = format!(
        "SELECT {MESSAGE_COLUMNS} FROM app.chat_messages m
           LEFT JOIN app.users u ON u.id = m.author_user_id
          WHERE m.org_id = $1 AND m.conversation_id = $2
          ORDER BY m.seq DESC LIMIT $3"
    );
    let mut rows: Vec<MessageRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(conversation)
        .bind(limit)
        .fetch_all(ex)
        .await?;
    rows.reverse();
    Ok(rows)
}

pub async fn messages_after(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    after: i32,
    limit: i64,
) -> sqlx::Result<Vec<MessageRow>> {
    let sql = format!(
        "SELECT {MESSAGE_COLUMNS} FROM app.chat_messages m
           LEFT JOIN app.users u ON u.id = m.author_user_id
          WHERE m.org_id = $1 AND m.conversation_id = $2 AND m.seq > $3
          ORDER BY m.seq ASC LIMIT $4"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(conversation)
        .bind(after)
        .bind(limit)
        .fetch_all(ex)
        .await
}

pub async fn message_by_seq(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> sqlx::Result<Option<MessageRow>> {
    let sql = format!(
        "SELECT {MESSAGE_COLUMNS} FROM app.chat_messages m
           LEFT JOIN app.users u ON u.id = m.author_user_id
          WHERE m.org_id = $1 AND m.conversation_id = $2 AND m.seq = $3"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(conversation)
        .bind(seq)
        .fetch_optional(ex)
        .await
}

// ---------------------------------------------------------------------------------------------
// Rate-limit windows (`data-model.md` §10.5.12), counted from the rows themselves
// ---------------------------------------------------------------------------------------------

pub async fn visitor_messages_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(m.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_messages m
           JOIN app.chat_conversations c ON c.id = m.conversation_id
          WHERE m.org_id = $1 AND c.visitor_id = $2 AND m.author_kind = 'visitor'
            AND m.created_at > now() - make_interval(secs => $3)",
    )
    .bind(org)
    .bind(visitor)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub async fn contacts_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(m.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_messages m
           JOIN app.chat_conversations c ON c.id = m.conversation_id
          WHERE m.org_id = $1 AND c.visitor_id = $2 AND m.author_kind = 'system'
            AND m.created_at > now() - make_interval(secs => $3)",
    )
    .bind(org)
    .bind(visitor)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub async fn staff_messages_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    user: Uuid,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(m.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_messages m
          WHERE m.org_id = $1 AND m.author_user_id = $2 AND m.author_kind = 'staff'
            AND m.created_at > now() - make_interval(secs => $3)",
    )
    .bind(org)
    .bind(user)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub async fn conversations_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    client_hash: Option<&str>,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(c.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.created_at > now() - make_interval(secs => $3)
            AND ($2::text IS NULL OR c.client_hash = $2)",
    )
    .bind(org)
    .bind(client_hash)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub async fn visitor_tickets_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    visitor: Uuid,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(t.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_tickets t
          WHERE t.org_id = $1 AND t.kind = 'visitor' AND t.visitor_id = $2
            AND t.created_at > now() - make_interval(secs => $3)",
    )
    .bind(org)
    .bind(visitor)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub async fn staff_tickets_in(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    user: Uuid,
    secs: f64,
) -> sqlx::Result<Window> {
    sqlx::query_as(
        "SELECT count(*) AS n,
                extract(epoch FROM min(t.created_at) + make_interval(secs => $3) - now())::float8 AS retry
           FROM app.chat_tickets t
          WHERE t.org_id = $1 AND t.kind = 'staff' AND t.user_id = $2
            AND t.created_at > now() - make_interval(secs => $3)",
    )
    .bind(org)
    .bind(user)
    .bind(secs)
    .fetch_one(ex)
    .await
}

pub struct NewTicket {
    pub org: Uuid,
    pub kind: &'static str,
    pub visitor: Option<Uuid>,
    pub guest: Option<Uuid>,
    pub user: Option<Uuid>,
}

pub async fn insert_ticket(
    ex: impl PgExecutor<'_>,
    token: &str,
    ticket: &NewTicket,
) -> sqlx::Result<OffsetDateTime> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_tickets
           (token_hash, org_id, kind, visitor_id, guest_user_id, user_id, expires_at)
         VALUES (encode(sha256(convert_to($1, 'UTF8')), 'hex'), $2, $3, $4, $5, $6,
                 now() + interval '60 seconds')
         RETURNING expires_at",
    )
    .bind(token)
    .bind(ticket.org)
    .bind(ticket.kind)
    .bind(ticket.visitor)
    .bind(ticket.guest)
    .bind(ticket.user)
    .fetch_one(ex)
    .await
}

// ---------------------------------------------------------------------------------------------
// Staff inbox
// ---------------------------------------------------------------------------------------------

pub async fn summary(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<Summary> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE c.awaiting_since IS NOT NULL) AS waiting,
                count(*) AS open,
                min(c.awaiting_since) AS oldest
           FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.status = 'open'",
    )
    .bind(org)
    .fetch_one(ex)
    .await
}

pub async fn list_recent(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    status: &str,
    q: Option<&str>,
    cursor: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1
            AND ($2 = 'all' OR ($2 = 'open' AND c.status = 'open') OR ($2 = 'closed' AND c.status = 'closed'))
            AND ($3::text IS NULL OR strpos(lower(coalesce(c.contact_name, '')), $3) > 0
                 OR strpos(lower(coalesce(c.contact_email, '')), $3) > 0
                 OR strpos(lower(coalesce(c.contact_phone, '')), $3) > 0)
            AND ($4::timestamptz IS NULL OR (c.last_message_at, c.id) < ($4, $5))
          ORDER BY c.last_message_at DESC, c.id DESC
          LIMIT $6"
    );
    let (at, id) = match cursor {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(status)
        .bind(q)
        .bind(at)
        .bind(id)
        .bind(limit)
        .fetch_all(ex)
        .await
}

pub async fn list_waiting(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    q: Option<&str>,
    cursor: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ConvRow>> {
    let sql = format!(
        "SELECT {CONV} FROM app.chat_conversations c
          WHERE c.org_id = $1 AND c.status = 'open' AND c.awaiting_since IS NOT NULL
            AND ($2::text IS NULL OR strpos(lower(coalesce(c.contact_name, '')), $2) > 0
                 OR strpos(lower(coalesce(c.contact_email, '')), $2) > 0
                 OR strpos(lower(coalesce(c.contact_phone, '')), $2) > 0)
            AND ($3::timestamptz IS NULL OR (c.awaiting_since, c.id) > ($3, $4))
          ORDER BY c.awaiting_since ASC, c.id ASC
          LIMIT $5"
    );
    let (at, id) = match cursor {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(q)
        .bind(at)
        .bind(id)
        .bind(limit)
        .fetch_all(ex)
        .await
}

pub async fn lock_catalogue(conn: &mut PgConnection, org: Uuid, table: &str) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("{table}:{org}"))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn normalise_email(ex: impl PgExecutor<'_>, raw: &str) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT app.normalise_email($1)")
        .bind(raw)
        .fetch_one(ex)
        .await
}

pub async fn normalise_phone(ex: impl PgExecutor<'_>, raw: &str) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT app.normalise_phone($1)")
        .bind(raw)
        .fetch_one(ex)
        .await
}

pub async fn notify(
    conn: &mut PgConnection,
    org: Uuid,
    conversation: Uuid,
    seq: Option<i32>,
) -> sqlx::Result<()> {
    let payload = match seq {
        Some(seq) => {
            serde_json::json!({ "o": org, "c": conversation, "s": seq, "k": "message" })
        }
        None => serde_json::json!({ "o": org, "c": conversation, "k": "conversation" }),
    };
    sqlx::query("SELECT pg_notify('chat_events', $1)")
        .bind(payload.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Bot answers and canned replies
// ---------------------------------------------------------------------------------------------

pub async fn bot_list(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<Vec<BotRow>> {
    sqlx::query_as(
        "SELECT id, question, answer, position, active, updated_at
           FROM app.chat_bot_answers WHERE org_id = $1 ORDER BY position, id",
    )
    .bind(org)
    .fetch_all(ex)
    .await
}

pub async fn bot_active(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<Vec<BotRow>> {
    sqlx::query_as(
        "SELECT id, question, answer, position, active, updated_at
           FROM app.chat_bot_answers WHERE org_id = $1 AND active
          ORDER BY position, id LIMIT 20",
    )
    .bind(org)
    .fetch_all(ex)
    .await
}

pub async fn bot_get(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
    lock: bool,
) -> sqlx::Result<Option<BotRow>> {
    let sql = format!(
        "SELECT id, question, answer, position, active, updated_at
           FROM app.chat_bot_answers WHERE org_id = $1 AND id = $2{}",
        if lock { " FOR UPDATE" } else { "" }
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn bot_active_count(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    except: Option<Uuid>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.chat_bot_answers
          WHERE org_id = $1 AND active AND ($2::uuid IS NULL OR id <> $2)",
    )
    .bind(org)
    .bind(except)
    .fetch_one(ex)
    .await
}

pub async fn bot_next_position(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<i32> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0)::integer FROM app.chat_bot_answers WHERE org_id = $1",
    )
    .bind(org)
    .fetch_one(ex)
    .await
}

pub async fn bot_insert(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    question: &str,
    answer: &str,
    position: i32,
    active: bool,
    actor: Uuid,
) -> sqlx::Result<BotRow> {
    sqlx::query_as(
        "INSERT INTO app.chat_bot_answers (org_id, question, answer, position, active, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, question, answer, position, active, updated_at",
    )
    .bind(org)
    .bind(question)
    .bind(answer)
    .bind(position)
    .bind(active)
    .bind(actor)
    .fetch_one(ex)
    .await
}

pub async fn bot_update(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
    row: &BotRow,
    actor: Uuid,
) -> sqlx::Result<BotRow> {
    sqlx::query_as(
        "UPDATE app.chat_bot_answers
            SET question = $3, answer = $4, position = $5, active = $6, updated_by = $7
          WHERE org_id = $1 AND id = $2
         RETURNING id, question, answer, position, active, updated_at",
    )
    .bind(org)
    .bind(id)
    .bind(&row.question)
    .bind(&row.answer)
    .bind(row.position)
    .bind(row.active)
    .bind(actor)
    .fetch_one(ex)
    .await
}

pub async fn bot_delete(ex: impl PgExecutor<'_>, org: Uuid, id: Uuid) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM app.chat_bot_answers WHERE org_id = $1 AND id = $2")
        .bind(org)
        .bind(id)
        .execute(ex)
        .await?;
    Ok(done.rows_affected())
}

pub async fn canned_list(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<Vec<CannedRow>> {
    sqlx::query_as(
        "SELECT id, title, body, position, updated_at
           FROM app.chat_canned_replies WHERE org_id = $1 ORDER BY position, id",
    )
    .bind(org)
    .fetch_all(ex)
    .await
}

pub async fn canned_get(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
    lock: bool,
) -> sqlx::Result<Option<CannedRow>> {
    let sql = format!(
        "SELECT id, title, body, position, updated_at
           FROM app.chat_canned_replies WHERE org_id = $1 AND id = $2{}",
        if lock { " FOR UPDATE" } else { "" }
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn canned_count(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM app.chat_canned_replies WHERE org_id = $1")
        .bind(org)
        .fetch_one(ex)
        .await
}

pub async fn canned_next_position(ex: impl PgExecutor<'_>, org: Uuid) -> sqlx::Result<i32> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0)::integer FROM app.chat_canned_replies WHERE org_id = $1",
    )
    .bind(org)
    .fetch_one(ex)
    .await
}

pub async fn canned_insert(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    title: &str,
    body: &str,
    position: i32,
    actor: Uuid,
) -> sqlx::Result<CannedRow> {
    sqlx::query_as(
        "INSERT INTO app.chat_canned_replies (org_id, title, body, position, updated_by)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, title, body, position, updated_at",
    )
    .bind(org)
    .bind(title)
    .bind(body)
    .bind(position)
    .bind(actor)
    .fetch_one(ex)
    .await
}

pub async fn canned_update(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
    row: &CannedRow,
    actor: Uuid,
) -> sqlx::Result<CannedRow> {
    sqlx::query_as(
        "UPDATE app.chat_canned_replies
            SET title = $3, body = $4, position = $5, updated_by = $6
          WHERE org_id = $1 AND id = $2
         RETURNING id, title, body, position, updated_at",
    )
    .bind(org)
    .bind(id)
    .bind(&row.title)
    .bind(&row.body)
    .bind(row.position)
    .bind(actor)
    .fetch_one(ex)
    .await
}

pub async fn canned_delete(ex: impl PgExecutor<'_>, org: Uuid, id: Uuid) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM app.chat_canned_replies WHERE org_id = $1 AND id = $2")
        .bind(org)
        .bind(id)
        .execute(ex)
        .await?;
    Ok(done.rows_affected())
}

pub async fn bot_active_one(
    ex: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BotRow>> {
    sqlx::query_as(
        "SELECT id, question, answer, position, active, updated_at
           FROM app.chat_bot_answers WHERE org_id = $1 AND id = $2 AND active",
    )
    .bind(org)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn lock_visitor(conn: &mut PgConnection, visitor: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("chat.visitor:{visitor}"))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn lock_new_conversations(conn: &mut PgConnection, org: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("chat.new:{org}"))
        .execute(conn)
        .await?;
    Ok(())
}
