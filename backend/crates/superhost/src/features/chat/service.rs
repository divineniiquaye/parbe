use sqlx::{PgConnection, PgPool};
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::validate;
use time::OffsetDateTime;
use uuid::Uuid;

use super::dto::{
    BotChip, ChatMessage, ContactInput, ConversationEnvelope, ConversationWrite,
    ConversationsQuery, DetailQuery, GuestRef, MessageInput, QuickReplyInput, ReadInput,
    SessionInput, SessionView, SocketView, StaffContact, StaffConversation, StaffDetail,
    StaffMessageInput, StaffMessageWrite, StaffSummary, TicketView, UserRef, VisitorContact,
    VisitorConversation,
};
use super::error;
use super::headers::Visitor;
use super::repo::{self, ConvRow, MessageRow, NewMessage, NewTicket, Waiting};
use super::texts;
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::analytics::ingest;
use crate::features::guests::service::{self as guests, ContactMatch};
use crate::features::orgs;

pub const STAFF_ROLES: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];

const MINUTE: f64 = 60.0;
const HOUR: f64 = 3_600.0;
const TEN_MINUTES: f64 = 600.0;
const VISITOR_PER_MINUTE: i64 = 10;
const VISITOR_PER_HOUR: i64 = 60;
const CLIENT_CONVERSATIONS_PER_HOUR: i64 = 10;
const STOREFRONT_CONVERSATIONS_PER_HOUR: i64 = 120;
const CONTACTS_PER_HOUR: i64 = 5;
const STAFF_PER_MINUTE: i64 = 30;
const TICKETS_PER_TEN_MINUTES: i64 = 10;

const MESSAGE_MAX_CHARS: usize = 2_000;
const VISITOR_HISTORY: i64 = 50;
const POLL_LIMIT: i64 = 200;
const STAFF_DEFAULT_LIMIT: i64 = 100;
const STAFF_MAX_LIMIT: i64 = 200;

#[derive(Debug)]
pub struct Written<T> {
    pub created: bool,
    pub body: T,
}

// ---------------------------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------------------------

async fn storefront(db: &PgPool) -> Result<Uuid, AppError> {
    orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(error::storefront_not_configured)
}

fn text(raw: &str, field: &str, min: usize, max: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.contains('\0') {
        return Err(error::invalid(field, "invalid characters"));
    }
    let len = trimmed.chars().count();
    if (min..=max).contains(&len) {
        Ok(trimmed.to_owned())
    } else {
        Err(error::invalid(field, &format!("{min}-{max} characters")))
    }
}

fn page_of(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(value) if value.chars().count() > 300 || value.contains('\0') => {
            Err(error::invalid("page", "0-300 characters"))
        }
        Some(value) => Ok(Some(ingest::normalise_path(value))),
    }
}

async fn visitor_id(
    conn: &mut PgConnection,
    org: Uuid,
    visitor: &Visitor,
) -> Result<Uuid, AppError> {
    let id = repo::upsert_visitor(&mut *conn, org, &visitor.cookie)
        .await?
        .ok_or_else(error::not_found)?;
    repo::lock_visitor(&mut *conn, id).await?;
    Ok(id)
}

fn person(visitor: &Visitor) -> Option<Uuid> {
    visitor.guest.as_ref().map(|guest| guest.user_id)
}

async fn current_or_link(
    conn: &mut PgConnection,
    org: Uuid,
    visitor_id: Uuid,
    guest: Option<Uuid>,
) -> Result<Option<ConvRow>, AppError> {
    if let Some(row) = repo::lock_current(&mut *conn, org, visitor_id, guest).await? {
        return Ok(Some(row));
    }
    let Some(guest) = guest else {
        return Ok(None);
    };
    match repo::link_anonymous(&mut *conn, org, visitor_id, guest).await? {
        Some(linked) => {
            repo::notify(&mut *conn, org, linked, None).await?;
            Ok(repo::lock_current(&mut *conn, org, visitor_id, Some(guest)).await?)
        }
        None => Ok(None),
    }
}

enum Target {
    Replay { conversation: Uuid, seq: i32 },
    Locked(Box<ConvRow>),
}

async fn target(
    conn: &mut PgConnection,
    org: Uuid,
    visitor: &Visitor,
    visitor_id: Uuid,
    client_id: Option<Uuid>,
    page: Option<&str>,
) -> Result<Target, AppError> {
    let guest = person(visitor);
    if let Some(row) = current_or_link(conn, org, visitor_id, guest).await? {
        if let Some(replay) = replay(conn, org, visitor_id, guest, client_id).await? {
            return Ok(replay);
        }
        return Ok(Target::Locked(Box::new(row)));
    }
    if let Some(replay) = replay(conn, org, visitor_id, guest, client_id).await? {
        return Ok(replay);
    }
    new_conversation_limits(conn, org, visitor).await?;
    repo::insert_conversation(
        &mut *conn,
        org,
        visitor_id,
        guest,
        &visitor.client_hash,
        page,
    )
    .await?;
    // Either this transaction inserted the row, or a concurrent one did and this waits for it to
    // commit. The row is locked from here on.
    let row = repo::lock_current(&mut *conn, org, visitor_id, guest)
        .await?
        .ok_or_else(|| AppError::internal("the new conversation vanished before it was locked"))?;
    if let Some(replay) = replay(conn, org, visitor_id, guest, client_id).await? {
        return Ok(replay);
    }
    Ok(Target::Locked(Box::new(row)))
}

async fn replay(
    conn: &mut PgConnection,
    org: Uuid,
    visitor_id: Uuid,
    guest: Option<Uuid>,
    client_id: Option<Uuid>,
) -> Result<Option<Target>, AppError> {
    let Some(client_id) = client_id else {
        return Ok(None);
    };
    Ok(
        repo::replay_for_visitor(&mut *conn, org, visitor_id, guest, client_id)
            .await?
            .map(|(conversation, seq)| Target::Replay { conversation, seq }),
    )
}

async fn visitor_message_limits(
    conn: &mut PgConnection,
    org: Uuid,
    visitor_id: Uuid,
) -> Result<(), AppError> {
    let minute = repo::visitor_messages_in(&mut *conn, org, visitor_id, MINUTE).await?;
    if minute.n >= VISITOR_PER_MINUTE {
        return Err(error::visitor_too_fast(minute.retry.unwrap_or(MINUTE)));
    }
    let hour = repo::visitor_messages_in(&mut *conn, org, visitor_id, HOUR).await?;
    if hour.n >= VISITOR_PER_HOUR {
        return Err(error::visitor_too_many(hour.retry.unwrap_or(HOUR)));
    }
    Ok(())
}

async fn new_conversation_limits(
    conn: &mut PgConnection,
    org: Uuid,
    visitor: &Visitor,
) -> Result<(), AppError> {
    // One storefront at a time: the counts below see every conversation a parallel start committed.
    repo::lock_new_conversations(&mut *conn, org).await?;
    let global = repo::conversations_in(&mut *conn, org, None, HOUR).await?;
    if global.n >= STOREFRONT_CONVERSATIONS_PER_HOUR {
        return Err(error::busy(global.retry.unwrap_or(HOUR)));
    }
    let client = repo::conversations_in(&mut *conn, org, Some(&visitor.client_hash), HOUR).await?;
    if client.n >= CLIENT_CONVERSATIONS_PER_HOUR {
        return Err(error::client_too_many(client.retry.unwrap_or(HOUR)));
    }
    Ok(())
}

fn has_contact(waiting: &Waiting) -> bool {
    waiting.guest_user_id.is_some()
        || waiting.contact_email.is_some()
        || waiting.contact_phone.is_some()
}

async fn acknowledge(
    conn: &mut PgConnection,
    org: Uuid,
    conversation: Uuid,
    was_waiting: bool,
    seq: i32,
    waiting: &Waiting,
) -> Result<i32, AppError> {
    let Some(awaiting) = waiting.awaiting_since else {
        return Ok(seq);
    };
    if was_waiting || waiting.ack_for == Some(awaiting) {
        return Ok(seq);
    }
    let text = if has_contact(waiting) {
        texts::ACK_WITH_CONTACT
    } else {
        texts::ACK_NO_CONTACT
    };
    let ack = seq + 1;
    let message = NewMessage {
        org,
        conversation,
        seq: ack,
        author_kind: "bot",
        author_user: None,
        body: text,
        bot_answer: None,
        client_id: None,
    };
    repo::insert_message(&mut *conn, &message).await?;
    repo::set_ack(&mut *conn, org, conversation, ack, awaiting).await?;
    Ok(ack)
}

fn message_view(row: MessageRow) -> ChatMessage {
    ChatMessage {
        id: row.id,
        seq: row.seq,
        author_kind: row.author_kind,
        author_name: row.author_name,
        body: row.body,
        bot_answer_id: row.bot_answer_id,
        client_id: row.client_id,
        created_at: row.created_at,
    }
}

fn visitor_view(row: &ConvRow, messages: Vec<MessageRow>) -> VisitorConversation {
    VisitorConversation {
        id: row.id,
        status: row.status.clone(),
        contact: row.contact_name.as_ref().map(|name| VisitorContact {
            name: name.clone(),
            has_email: row.contact_email.is_some(),
            has_phone: row.contact_phone.is_some(),
        }),
        waiting: row.awaiting_since.is_some(),
        last_seq: row.last_seq,
        messages: messages.into_iter().map(message_view).collect(),
    }
}

async fn visitor_write(
    conn: &mut PgConnection,
    org: Uuid,
    conversation: Uuid,
    after: i32,
) -> Result<VisitorConversation, AppError> {
    let row = repo::conv_by_id(&mut *conn, org, conversation)
        .await?
        .ok_or_else(error::not_found)?;
    let messages = repo::messages_after(&mut *conn, org, conversation, after, POLL_LIMIT).await?;
    Ok(visitor_view(&row, messages))
}

// ---------------------------------------------------------------------------------------------
// Visitor routes (`api.md` §23.2)
// ---------------------------------------------------------------------------------------------

pub async fn session(
    db: &PgPool,
    visitor: &Visitor,
    input: SessionInput,
    socket_available: bool,
) -> Result<SessionView, AppError> {
    page_of(Some(&input.page))?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let guest = person(visitor);
    let current = current_or_link(&mut tx, org, vid, guest).await?;
    let conversation = match current {
        Some(row) => Some(row),
        None => repo::recent_closed(&mut *tx, org, vid, guest).await?,
    };
    let view = match conversation {
        Some(row) => {
            let messages = repo::messages_last(&mut *tx, org, row.id, VISITOR_HISTORY).await?;
            Some(visitor_view(&row, messages))
        }
        None => None,
    };
    let chips = repo::bot_active(&mut *tx, org).await?;
    let staff_online = repo::staff_online(&mut *tx, org).await?;
    tx.commit().await?;
    Ok(SessionView {
        greeting: texts::GREETING,
        bot_answers: chips
            .into_iter()
            .map(|row| BotChip {
                id: row.id,
                question: row.question,
            })
            .collect(),
        conversation: view,
        signed_in: visitor.guest.is_some(),
        staff_online,
        socket: SocketView {
            available: socket_available,
        },
    })
}

pub async fn poll(
    db: &PgPool,
    visitor: &Visitor,
    after_seq: i64,
) -> Result<ConversationEnvelope, AppError> {
    let after = i32::try_from(after_seq)
        .ok()
        .filter(|value| *value >= 0)
        .ok_or_else(|| error::invalid("afterSeq", "0 or more"))?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let guest = person(visitor);
    let current = current_or_link(&mut tx, org, vid, guest).await?;
    let conversation = match current {
        Some(row) => Some(row),
        None => repo::recent_closed(&mut *tx, org, vid, guest).await?,
    };
    let view = match conversation {
        Some(row) => {
            let messages = repo::messages_after(&mut *tx, org, row.id, after, POLL_LIMIT).await?;
            Some(visitor_view(&row, messages))
        }
        None => None,
    };
    let staff_online = repo::staff_online(&mut *tx, org).await?;
    tx.commit().await?;
    Ok(ConversationEnvelope {
        conversation: view,
        staff_online,
    })
}

pub async fn send(
    db: &PgPool,
    visitor: &Visitor,
    input: MessageInput,
) -> Result<Written<ConversationWrite>, AppError> {
    let body = text(&input.body, "body", 1, MESSAGE_MAX_CHARS)?;
    let page = page_of(input.page.as_deref())?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let row = match target(
        &mut tx,
        org,
        visitor,
        vid,
        Some(input.client_id),
        page.as_deref(),
    )
    .await?
    {
        Target::Replay { conversation, seq } => {
            let view = replay_view(&mut tx, org, conversation, seq).await?;
            tx.commit().await?;
            return Ok(Written {
                created: false,
                body: ConversationWrite { conversation: view },
            });
        }
        Target::Locked(row) => row,
    };
    visitor_message_limits(&mut tx, org, vid).await?;

    let was_waiting = row.awaiting_since.is_some();
    let prev = row.last_seq;
    let seq = prev + 1;
    let message = NewMessage {
        org,
        conversation: row.id,
        seq,
        author_kind: "visitor",
        author_user: None,
        body: &body,
        bot_answer: None,
        client_id: Some(input.client_id),
    };
    repo::insert_message(&mut *tx, &message).await?;
    let waiting = repo::touch_visitor_message(&mut *tx, org, row.id, seq).await?;
    let last = acknowledge(&mut tx, org, row.id, was_waiting, seq, &waiting).await?;
    repo::notify(&mut tx, org, row.id, Some(last)).await?;
    let view = visitor_write(&mut tx, org, row.id, prev).await?;
    tx.commit().await?;
    Ok(Written {
        created: true,
        body: ConversationWrite { conversation: view },
    })
}

pub async fn quick_reply(
    db: &PgPool,
    visitor: &Visitor,
    answer_id: Uuid,
    input: QuickReplyInput,
) -> Result<Written<ConversationWrite>, AppError> {
    let page = page_of(input.page.as_deref())?;
    let org = storefront(db).await?;
    let answer = repo::bot_active_one(db, org, answer_id)
        .await?
        .ok_or_else(error::not_found)?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let row = match target(
        &mut tx,
        org,
        visitor,
        vid,
        Some(input.client_id),
        page.as_deref(),
    )
    .await?
    {
        Target::Replay { conversation, seq } => {
            let view = replay_view(&mut tx, org, conversation, seq).await?;
            tx.commit().await?;
            return Ok(Written {
                created: false,
                body: ConversationWrite { conversation: view },
            });
        }
        Target::Locked(row) => row,
    };
    visitor_message_limits(&mut tx, org, vid).await?;

    let prev = row.last_seq;
    let question_seq = prev + 1;
    let answer_seq = prev + 2;
    let question = NewMessage {
        org,
        conversation: row.id,
        seq: question_seq,
        author_kind: "visitor",
        author_user: None,
        body: &answer.question,
        bot_answer: None,
        client_id: Some(input.client_id),
    };
    repo::insert_message(&mut *tx, &question).await?;
    let reply = NewMessage {
        org,
        conversation: row.id,
        seq: answer_seq,
        author_kind: "bot",
        author_user: None,
        body: &answer.answer,
        bot_answer: Some(answer.id),
        client_id: None,
    };
    repo::insert_message(&mut *tx, &reply).await?;
    repo::advance(&mut *tx, org, row.id, answer_seq).await?;
    repo::notify(&mut tx, org, row.id, Some(answer_seq)).await?;
    let view = visitor_write(&mut tx, org, row.id, prev).await?;
    tx.commit().await?;
    Ok(Written {
        created: true,
        body: ConversationWrite { conversation: view },
    })
}

async fn replay_view(
    conn: &mut PgConnection,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
) -> Result<VisitorConversation, AppError> {
    visitor_write(conn, org, conversation, seq - 1).await
}

pub async fn contact(
    db: &PgPool,
    visitor: &Visitor,
    input: ContactInput,
) -> Result<ConversationWrite, AppError> {
    let name = text(&input.name, "name", 1, 120)?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;

    let (email, phone) = match visitor.guest.as_ref() {
        Some(guest) => {
            if input.email.is_some() || input.phone.is_some() {
                return Err(error::invalid(
                    "email",
                    "signed-in visitors use their verified email and phone",
                ));
            }
            let email = match guest.email_verified {
                true => repo::normalise_email(&mut *tx, &guest.email).await?,
                false => None,
            };
            let phone = match (guest.phone_verified, guest.phone.as_deref()) {
                (true, Some(raw)) => repo::normalise_phone(&mut *tx, raw)
                    .await?
                    .filter(|value| validate::phone_e164(value)),
                _ => None,
            };
            if email.is_none() && phone.is_none() {
                return Err(error::invalid(
                    "contact",
                    "verify an email or phone on your account first",
                ));
            }
            (email, phone)
        }
        None => {
            if input.email.is_none() && input.phone.is_none() {
                return Err(error::invalid("email", "enter an email or a phone number"));
            }
            let email = match input.email.as_deref() {
                None => None,
                Some(raw) => {
                    let lowered = raw.trim().to_lowercase();
                    if !validate::email(&lowered) {
                        return Err(error::invalid("email", "must be a valid email address"));
                    }
                    Some(lowered)
                }
            };
            let phone = match input.phone.as_deref() {
                None => None,
                Some(raw) => {
                    let trimmed = raw.trim();
                    if !(3..=40).contains(&trimmed.chars().count()) {
                        return Err(error::invalid("phone", "use 3-40 characters"));
                    }
                    let normal = repo::normalise_phone(&mut *tx, trimmed)
                        .await?
                        .filter(|value| validate::phone_e164(value));
                    match normal {
                        Some(value) => Some(value),
                        None => return Err(error::invalid("phone", "invalid_phone")),
                    }
                }
            };
            (email, phone)
        }
    };

    let vid = visitor_id(&mut tx, org, visitor).await?;
    // Read after visitor_id took the browser's lock, so concurrent forms count each other.
    let window = repo::contacts_in(&mut *tx, org, vid, HOUR).await?;
    if window.n >= CONTACTS_PER_HOUR {
        return Err(error::contact_too_many(window.retry.unwrap_or(HOUR)));
    }
    let row = match target(&mut tx, org, visitor, vid, None, None).await? {
        Target::Locked(row) => row,
        Target::Replay { .. } => {
            return Err(AppError::internal(
                "a contact write replayed without a clientId",
            ));
        }
    };

    let was_waiting = row.awaiting_since.is_some();
    let prev = row.last_seq;
    let seq = prev + 1;
    let line = texts::contact_line(&name);
    let message = NewMessage {
        org,
        conversation: row.id,
        seq,
        author_kind: "system",
        author_user: None,
        body: &line,
        bot_answer: None,
        client_id: None,
    };
    repo::insert_message(&mut *tx, &message).await?;
    let waiting = repo::touch_contact(
        &mut *tx,
        org,
        row.id,
        seq,
        &name,
        email.as_deref(),
        phone.as_deref(),
    )
    .await?;
    let last = acknowledge(&mut tx, org, row.id, was_waiting, seq, &waiting).await?;
    repo::notify(&mut tx, org, row.id, Some(last)).await?;
    let view = visitor_write(&mut tx, org, row.id, prev).await?;
    tx.commit().await?;
    Ok(ConversationWrite { conversation: view })
}

pub async fn read(db: &PgPool, visitor: &Visitor, input: ReadInput) -> Result<(), AppError> {
    let seq = i32::try_from(input.seq)
        .ok()
        .filter(|value| *value >= 0)
        .ok_or_else(|| error::invalid("seq", "0 or more"))?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let guest = person(visitor);
    let row = match current_or_link(&mut tx, org, vid, guest).await? {
        Some(row) => Some(row),
        None => repo::recent_closed(&mut *tx, org, vid, guest).await?,
    };
    if let Some(row) = row {
        repo::set_read(&mut *tx, org, row.id, seq).await?;
        repo::notify(&mut tx, org, row.id, None).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub fn new_ticket_token() -> String {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

pub async fn visitor_ticket(
    db: &PgPool,
    visitor: &Visitor,
    socket_url: Option<&str>,
) -> Result<TicketView, AppError> {
    let socket = socket_url.ok_or_else(error::socket_unavailable)?;
    let org = storefront(db).await?;
    let mut tx = db.begin().await?;
    let vid = visitor_id(&mut tx, org, visitor).await?;
    let window = repo::visitor_tickets_in(&mut *tx, org, vid, TEN_MINUTES).await?;
    if window.n >= TICKETS_PER_TEN_MINUTES {
        return Err(error::tickets_too_many(window.retry.unwrap_or(TEN_MINUTES)));
    }
    let token = new_ticket_token();
    let expires_at = repo::insert_ticket(
        &mut *tx,
        &token,
        &NewTicket {
            org,
            kind: "visitor",
            visitor: Some(vid),
            guest: person(visitor),
            user: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(TicketView {
        ticket: token,
        socket_url: socket.to_owned(),
        expires_at,
    })
}

// ---------------------------------------------------------------------------------------------
// Staff routes (`api.md` §23.3)
// ---------------------------------------------------------------------------------------------

async fn staff_views(
    conn: &mut PgConnection,
    org: Uuid,
    rows: Vec<ConvRow>,
) -> Result<Vec<StaffConversation>, AppError> {
    let owned: Vec<(Option<Uuid>, Option<String>, Option<String>)> = rows
        .iter()
        .map(|row| {
            (
                row.guest_user_id,
                row.contact_email.clone(),
                row.contact_phone.clone(),
            )
        })
        .collect();
    let matches: Vec<ContactMatch<'_>> = owned
        .iter()
        .map(|(user_id, email, phone)| ContactMatch {
            user_id: *user_id,
            email: email.as_deref(),
            phone: phone.as_deref(),
        })
        .collect();
    let restrictions = guests::active_restriction_kinds(&mut *conn, org, &matches).await?;

    let mut views = Vec::with_capacity(rows.len());
    for (row, restriction) in rows.into_iter().zip(restrictions) {
        let guest = match row.guest_user_id {
            Some(user_id) => guests::guest_key_for_user(&mut *conn, org, user_id)
                .await?
                .map(|key| GuestRef {
                    id: key,
                    name: row.guest_name.clone().unwrap_or_default(),
                }),
            None => None,
        };
        views.push(staff_view(
            &row,
            guest,
            restriction.map(|kind| kind.as_str()),
        ));
    }
    Ok(views)
}

fn staff_view(
    row: &ConvRow,
    guest: Option<GuestRef>,
    restriction: Option<&'static str>,
) -> StaffConversation {
    StaffConversation {
        id: row.id,
        status: row.status.clone(),
        created_at: row.created_at,
        last_message_at: row.last_message_at,
        last_seq: row.last_seq,
        awaiting_since: row.awaiting_since,
        first_staff_reply_at: row.first_staff_reply_at,
        first_page: row.first_page.clone(),
        contact: row.contact_name.as_ref().map(|name| StaffContact {
            name: name.clone(),
            email: row.contact_email.clone(),
            phone: row.contact_phone.clone(),
        }),
        guest,
        guest_restriction: restriction,
        preview: row.preview.clone(),
        closed_at: row.closed_at,
        closed_by: row.closed_by.map(|user_id| UserRef {
            user_id,
            name: row.closed_by_name.clone().unwrap_or_default(),
        }),
    }
}

async fn staff_view_of(
    conn: &mut PgConnection,
    org: Uuid,
    id: Uuid,
) -> Result<StaffConversation, AppError> {
    let row = repo::conv_by_id(&mut *conn, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    staff_views(conn, org, vec![row])
        .await?
        .pop()
        .ok_or_else(|| AppError::internal("one conversation produced no view"))
}

pub async fn summary(db: &PgPool, actor: &Actor) -> Result<StaffSummary, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let row = repo::summary(db, actor.org_id).await?;
    Ok(StaffSummary {
        waiting: row.waiting,
        open: row.open,
        oldest_waiting_since: row.oldest,
    })
}

pub async fn conversations(
    db: &PgPool,
    actor: &Actor,
    query: ConversationsQuery,
) -> Result<Page<StaffConversation>, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let status = query.status.as_deref().unwrap_or("open");
    match status {
        "waiting" | "open" | "closed" | "all" => {}
        _ => return Err(error::invalid("status", "waiting, open, closed or all")),
    }
    let q = match query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => None,
        Some(raw) => {
            if raw.contains('\0') || raw.chars().count() > 120 {
                return Err(error::invalid("q", "1-120 characters"));
            }
            Some(raw.to_lowercase())
        }
    };
    let limit = clamp_limit(query.limit);
    let waiting = status == "waiting";
    let cursor: Option<(OffsetDateTime, Uuid)> = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let rows = if waiting {
        repo::list_waiting(db, actor.org_id, q.as_deref(), cursor, limit + 1).await?
    } else {
        repo::list_recent(db, actor.org_id, status, q.as_deref(), cursor, limit + 1).await?
    };
    let page = page_from_rows(rows, limit, |row: &ConvRow| SortKey {
        t: if waiting {
            row.awaiting_since.unwrap_or(row.last_message_at)
        } else {
            row.last_message_at
        },
        i: row.id,
    });
    let mut conn = db.acquire().await?;
    let data = staff_views(&mut conn, actor.org_id, page.data).await?;
    Ok(Page {
        data,
        next_cursor: page.next_cursor,
    })
}

pub async fn conversation(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    query: DetailQuery,
) -> Result<StaffDetail, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let limit = query.limit.unwrap_or(STAFF_DEFAULT_LIMIT);
    if !(1..=STAFF_MAX_LIMIT).contains(&limit) {
        return Err(error::invalid("limit", "1-200"));
    }
    let after = query.after_seq.unwrap_or(0);
    if after < 0 {
        return Err(error::invalid("afterSeq", "0 or more"));
    }
    let after = i32::try_from(after).map_err(|_| error::invalid("afterSeq", "0 or more"))?;
    let mut conn = db.acquire().await?;
    let row = repo::conv_by_id(&mut *conn, actor.org_id, id)
        .await?
        .ok_or_else(error::not_found)?;
    let rows = if after == 0 {
        repo::messages_last(&mut *conn, actor.org_id, id, limit).await?
    } else {
        repo::messages_after(&mut *conn, actor.org_id, id, after, limit).await?
    };
    let conversation = staff_views(&mut conn, actor.org_id, vec![row])
        .await?
        .pop()
        .ok_or_else(|| AppError::internal("one conversation produced no view"))?;
    Ok(StaffDetail {
        conversation,
        messages: rows.into_iter().map(message_view).collect(),
    })
}

pub async fn staff_message(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: StaffMessageInput,
) -> Result<Written<StaffMessageWrite>, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let body = text(&input.body, "body", 1, MESSAGE_MAX_CHARS)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let row = repo::conv_by_id_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;

    if let Some(seq) = repo::seq_by_client(&mut *tx, org, id, input.client_id).await? {
        let message = repo::message_by_seq(&mut *tx, org, id, seq)
            .await?
            .ok_or_else(error::not_found)?;
        let conversation = staff_view_of(&mut tx, org, id).await?;
        tx.commit().await?;
        return Ok(Written {
            created: false,
            body: StaffMessageWrite {
                message: message_view(message),
                conversation,
            },
        });
    }
    if row.status == "closed" {
        return Err(error::conversation_closed());
    }
    let window = repo::staff_messages_in(&mut *tx, org, actor.user_id, MINUTE).await?;
    if window.n >= STAFF_PER_MINUTE {
        return Err(error::staff_too_fast(window.retry.unwrap_or(MINUTE)));
    }

    let seq = row.last_seq + 1;
    let message = NewMessage {
        org,
        conversation: id,
        seq,
        author_kind: "staff",
        author_user: Some(actor.user_id),
        body: &body,
        bot_answer: None,
        client_id: Some(input.client_id),
    };
    repo::insert_message(&mut *tx, &message).await?;
    repo::staff_reply_fields(&mut *tx, org, id, seq).await?;
    repo::notify(&mut tx, org, id, Some(seq)).await?;
    let message = repo::message_by_seq(&mut *tx, org, id, seq)
        .await?
        .ok_or_else(|| AppError::internal("a message written in this transaction is missing"))?;
    let conversation = staff_view_of(&mut tx, org, id).await?;
    tx.commit().await?;
    Ok(Written {
        created: true,
        body: StaffMessageWrite {
            message: message_view(message),
            conversation,
        },
    })
}

pub async fn close(db: &PgPool, actor: &Actor, id: Uuid) -> Result<StaffConversation, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let row = repo::conv_by_id_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    if row.status == "closed" {
        return Err(error::invalid_transition());
    }
    repo::close(&mut *tx, org, id, actor.user_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat.close",
            entity_type: "chat_conversation",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "status": "open" })),
            after: Some(serde_json::json!({ "status": "closed" })),
        },
    )
    .await?;
    repo::notify(&mut tx, org, id, None).await?;
    let view = staff_view_of(&mut tx, org, id).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn reopen(db: &PgPool, actor: &Actor, id: Uuid) -> Result<StaffConversation, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let row = repo::conv_by_id_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    if row.status == "open" {
        return Err(error::invalid_transition());
    }
    if repo::other_open_for_person(&mut *tx, org, row.visitor_id, row.guest_user_id, id).await? {
        return Err(error::reopen_conflict());
    }
    repo::reopen(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat.reopen",
            entity_type: "chat_conversation",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "status": "closed" })),
            after: Some(serde_json::json!({ "status": "open" })),
        },
    )
    .await?;
    repo::notify(&mut tx, org, id, None).await?;
    let view = staff_view_of(&mut tx, org, id).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn staff_ticket(
    db: &PgPool,
    actor: &Actor,
    socket_url: Option<&str>,
) -> Result<TicketView, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let socket = socket_url.ok_or_else(error::socket_unavailable)?;
    let mut tx = db.begin().await?;
    let window = repo::staff_tickets_in(&mut *tx, actor.org_id, actor.user_id, TEN_MINUTES).await?;
    if window.n >= TICKETS_PER_TEN_MINUTES {
        return Err(error::tickets_too_many(window.retry.unwrap_or(TEN_MINUTES)));
    }
    let token = new_ticket_token();
    let expires_at = repo::insert_ticket(
        &mut *tx,
        &token,
        &NewTicket {
            org: actor.org_id,
            kind: "staff",
            visitor: None,
            guest: None,
            user: Some(actor.user_id),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(TicketView {
        ticket: token,
        socket_url: socket.to_owned(),
        expires_at,
    })
}
