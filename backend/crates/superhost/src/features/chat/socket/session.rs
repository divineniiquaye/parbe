use std::collections::VecDeque;
use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::protocol::{
    CLOSE_AUTH_TIMEOUT, CLOSE_BAD_FRAME, CLOSE_NOT_ALLOWED, CLOSE_RATE_LIMITED, CLOSE_RECONNECT,
    CLOSE_TICKET_INVALID, ClientFrame, ServerFrame, VisitorConversationEvent, error_frame,
    parse_auth_frame, parse_client_frame,
};
use super::store::{self, TicketRow};
use super::{ChatLimits, IdentityKey};
use crate::auth::Actor;
use crate::auth::repo::storefront_role;
use crate::enums::MemberRole;
use crate::features::chat::dto::{ChatMessage, VisitorContact};
use crate::features::chat::repo::{ConvRow, MessageRow};
use crate::features::chat::service::{self, STAFF_ROLES};
use crate::state::AppState;

enum End {
    Closed,
    Reconnect,
    BadFrame,
    RateLimited,
}

impl From<crate::error::AppError> for End {
    fn from(_: crate::error::AppError) -> Self {
        Self::Reconnect
    }
}

impl From<sqlx::Error> for End {
    fn from(_: sqlx::Error) -> Self {
        Self::Reconnect
    }
}

#[derive(Debug, Clone, Copy)]
struct VisitorSocket {
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
}

#[derive(Debug, Clone, Copy)]
struct StaffSocket {
    org: Uuid,
    user: Uuid,
    role: MemberRole,
}

#[derive(Debug, Clone, Copy)]
enum Role {
    Visitor(VisitorSocket),
    Staff(StaffSocket),
}

impl Role {
    fn identity(self) -> IdentityKey {
        match self {
            Self::Visitor(visitor) => IdentityKey::Visitor(visitor.visitor),
            Self::Staff(staff) => IdentityKey::Staff(staff.user),
        }
    }

    fn org(self) -> Uuid {
        match self {
            Self::Visitor(visitor) => visitor.org,
            Self::Staff(staff) => staff.org,
        }
    }

    fn cap(self, limits: ChatLimits) -> usize {
        match self {
            Self::Visitor(_) => limits.visitor_sockets,
            Self::Staff(_) => limits.staff_sockets,
        }
    }

    fn is_visitor(self) -> bool {
        matches!(self, Self::Visitor(_))
    }

    fn is_staff(self) -> bool {
        matches!(self, Self::Staff(_))
    }
}

pub async fn run(state: AppState, mut socket: WebSocket) {
    let limits = state.chat_limits;
    let Some(role) = authenticate(&state, &mut socket, limits).await else {
        return;
    };

    let events = state.chat.subscribe();
    let (socket_id, mut control) = state.chat.register(role.identity(), role.cap(limits)).await;

    let ready = ServerFrame::Ready {
        role: if role.is_visitor() {
            "visitor"
        } else {
            "staff"
        },
        heartbeat_seconds: limits.heartbeat.as_secs().max(1),
        max_lifetime_seconds: limits.lifetime.as_secs().max(1),
    };
    if socket
        .send(Message::Text(ready.text().into()))
        .await
        .is_err()
    {
        state.chat.closed(socket_id);
        return;
    }

    let mut session = Session {
        state: state.clone(),
        role,
        socket,
        events,
        control: &mut control,
        last_seq: None,
        watched: None,
        frames: VecDeque::new(),
        last_pong: Instant::now(),
    };
    let end = session.serve(limits).await;
    session.finish(end).await;
    state.chat.closed(socket_id);
}

async fn authenticate(
    state: &AppState,
    socket: &mut WebSocket,
    limits: ChatLimits,
) -> Option<Role> {
    let first = tokio::time::timeout(limits.auth_timeout, first_frame(socket)).await;
    match first {
        Err(_) => {
            close(socket, CLOSE_AUTH_TIMEOUT, "auth_timeout").await;
            None
        }
        Ok(First::Closed) => None,
        Ok(First::Binary) => {
            close(socket, CLOSE_BAD_FRAME, "bad_frame").await;
            None
        }
        Ok(First::Text(text)) => {
            if text.len() > limits.max_frame_bytes {
                close(socket, CLOSE_BAD_FRAME, "bad_frame").await;
                return None;
            }
            let Some(token) = parse_auth_frame(&text) else {
                close(socket, CLOSE_BAD_FRAME, "bad_frame").await;
                return None;
            };
            match resolve_ticket(state, &token).await {
                TicketOutcome::Allowed(role) => Some(role),
                TicketOutcome::Invalid => {
                    close(socket, CLOSE_TICKET_INVALID, "ticket_invalid").await;
                    None
                }
                TicketOutcome::NotAllowed => {
                    close(socket, CLOSE_NOT_ALLOWED, "not_allowed").await;
                    None
                }
                TicketOutcome::Unavailable => {
                    close(socket, CLOSE_RECONNECT, "reconnect").await;
                    None
                }
            }
        }
    }
}

enum First {
    Text(String),
    Binary,
    Closed,
}

async fn first_frame(socket: &mut WebSocket) -> First {
    loop {
        match socket.recv().await {
            None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return First::Closed,
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            Some(Ok(Message::Binary(_))) => return First::Binary,
            Some(Ok(Message::Text(text))) => return First::Text(text.to_string()),
        }
    }
}

enum TicketOutcome {
    Allowed(Role),
    Invalid,
    NotAllowed,
    Unavailable,
}

async fn resolve_ticket(state: &AppState, token: &str) -> TicketOutcome {
    let Ok(pool) = state.pool() else {
        return TicketOutcome::Unavailable;
    };
    let row: TicketRow = match store::consume_ticket(pool, token).await {
        Ok(Some(row)) => row,
        Ok(None) => return TicketOutcome::Invalid,
        Err(err) => {
            tracing::warn!(error = %err, "chat ticket lookup failed");
            return TicketOutcome::Unavailable;
        }
    };
    let storefront = match crate::features::orgs::service::storefront_org_id(pool).await {
        Ok(Some(org)) => org,
        Ok(None) => return TicketOutcome::NotAllowed,
        Err(err) => {
            tracing::warn!(error = %err, "chat storefront lookup failed");
            return TicketOutcome::Unavailable;
        }
    };
    if row.org_id != storefront {
        return TicketOutcome::NotAllowed;
    }
    match row.kind.as_str() {
        "visitor" => match row.visitor_id {
            Some(visitor) => TicketOutcome::Allowed(Role::Visitor(VisitorSocket {
                org: storefront,
                visitor,
                guest: row.guest_user_id,
            })),
            None => TicketOutcome::Invalid,
        },
        "staff" => {
            let Some(user) = row.user_id else {
                return TicketOutcome::Invalid;
            };
            match storefront_role(pool, storefront, user).await {
                Ok(Some(role)) if STAFF_ROLES.contains(&role) => {
                    TicketOutcome::Allowed(Role::Staff(StaffSocket {
                        org: storefront,
                        user,
                        role,
                    }))
                }
                Ok(_) => TicketOutcome::NotAllowed,
                Err(err) => {
                    tracing::warn!(error = %err, "chat staff role lookup failed");
                    TicketOutcome::Unavailable
                }
            }
        }
        _ => TicketOutcome::Invalid,
    }
}

struct Session<'a> {
    state: AppState,
    role: Role,
    socket: WebSocket,
    events: tokio::sync::broadcast::Receiver<super::listener::ChatEvent>,
    control: &'a mut mpsc::UnboundedReceiver<u16>,
    last_seq: Option<i32>,
    watched: Option<Uuid>,
    frames: VecDeque<Instant>,
    last_pong: Instant,
}

impl Session<'_> {
    async fn serve(&mut self, limits: ChatLimits) -> End {
        let lifetime = tokio::time::Instant::now() + limits.lifetime.max(Duration::from_millis(1));
        let mut heartbeat = tokio::time::interval_at(
            tokio::time::Instant::now() + limits.heartbeat.max(Duration::from_millis(1)),
            limits.heartbeat.max(Duration::from_millis(1)),
        );
        heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                biased;
                Some(_) = self.control.recv() => return End::Reconnect,
                () = tokio::time::sleep_until(lifetime) => return End::Reconnect,
                _ = heartbeat.tick() => {
                    if self.last_pong.elapsed() > limits.pong_timeout {
                        return End::Reconnect;
                    }
                    if self.socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                        return End::Closed;
                    }
                }
                event = self.events.recv() => match event {
                    Ok(event) => {
                        if self.on_event(event).await.is_err() {
                            return End::Reconnect;
                        }
                    }
                    Err(RecvError::Lagged(_)) => return End::Reconnect,
                    Err(RecvError::Closed) => return End::Reconnect,
                },
                frame = self.socket.recv() => match frame {
                    None | Some(Err(_)) => return End::Closed,
                    Some(Ok(Message::Close(_))) => return End::Closed,
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                        self.last_pong = Instant::now();
                    }
                    Some(Ok(Message::Binary(_))) => {
                        if self.hit_rate_limit(limits) {
                            return End::RateLimited;
                        }
                        return End::BadFrame;
                    }
                    Some(Ok(Message::Text(text))) => {
                        if text.len() > limits.max_frame_bytes {
                            return End::BadFrame;
                        }
                        if self.hit_rate_limit(limits) {
                            return End::RateLimited;
                        }
                        match self.on_frame(text.as_str()).await {
                            Ok(()) => {}
                            Err(end) => return end,
                        }
                    }
                },
            }
        }
    }

    async fn finish(&mut self, end: End) {
        let (code, reason, error) = match end {
            End::Closed => return,
            End::Reconnect => (CLOSE_RECONNECT, "reconnect", None),
            End::BadFrame => (
                CLOSE_BAD_FRAME,
                "bad_frame",
                Some(error_frame("bad_frame", "That frame is not valid.")),
            ),
            End::RateLimited => (
                CLOSE_RATE_LIMITED,
                "rate_limited",
                Some(error_frame(
                    "rate_limited",
                    "Too many frames. Reconnect to continue.",
                )),
            ),
        };
        if let Some(error) = error {
            let _ = self.socket.send(Message::Text(error.text().into())).await;
        }
        let _ = self
            .socket
            .send(Message::Close(Some(CloseFrame {
                code,
                reason: reason.into(),
            })))
            .await;
    }

    fn hit_rate_limit(&mut self, limits: ChatLimits) -> bool {
        let now = Instant::now();
        while self
            .frames
            .front()
            .is_some_and(|at| now.duration_since(*at) > limits.frame_window)
        {
            self.frames.pop_front();
        }
        self.frames.push_back(now);
        self.frames.len() > limits.max_frames
    }

    async fn on_frame(&mut self, text: &str) -> Result<(), End> {
        let frame = parse_client_frame(text).map_err(|_| End::BadFrame)?;
        match frame {
            ClientFrame::Resume { after_seq } => {
                if !self.role.is_visitor() || after_seq < 0 {
                    return Err(End::BadFrame);
                }
                let after = i32::try_from(after_seq).map_err(|_| End::BadFrame)?;
                self.last_seq = Some(after);
                if let Role::Visitor(visitor) = self.role {
                    let pool = self.state.pool()?;
                    if let Some(row) = store::visitor_conversation(
                        pool,
                        visitor.org,
                        visitor.visitor,
                        visitor.guest,
                    )
                    .await?
                    {
                        self.deliver_messages(row.id, after).await?;
                    }
                }
                Ok(())
            }
            ClientFrame::Watch {
                conversation_id,
                after_seq,
            } => {
                if !self.role.is_staff() || after_seq < 0 {
                    return Err(End::BadFrame);
                }
                let after = i32::try_from(after_seq).map_err(|_| End::BadFrame)?;
                let pool = self.state.pool()?;
                let Some(row) = store::conversation(pool, self.role.org(), conversation_id).await?
                else {
                    // A failed watch replaces the old one too: the socket must not keep delivering
                    // a conversation the client no longer asked for.
                    self.watched = None;
                    self.last_seq = None;
                    let _ = self
                        .socket
                        .send(Message::Text(
                            error_frame("not_found", "That conversation does not exist.")
                                .text()
                                .into(),
                        ))
                        .await;
                    return Ok(());
                };
                self.watched = Some(conversation_id);
                self.last_seq = Some(after);
                self.deliver_messages(row.id, after).await?;
                Ok(())
            }
            ClientFrame::Unwatch => {
                if !self.role.is_staff() {
                    return Err(End::BadFrame);
                }
                self.watched = None;
                self.last_seq = None;
                Ok(())
            }
            ClientFrame::Ping => {
                let frame = ServerFrame::Pong;
                self.send(frame).await?;
                Ok(())
            }
        }
    }

    async fn on_event(&mut self, event: super::listener::ChatEvent) -> Result<(), End> {
        let (org, conversation) = match &event {
            super::listener::ChatEvent::Message {
                org, conversation, ..
            }
            | super::listener::ChatEvent::Conversation { org, conversation } => {
                (*org, *conversation)
            }
        };
        if org != self.role.org() {
            return Ok(());
        }
        match self.role {
            Role::Visitor(visitor) => {
                let pool = self.state.pool()?;
                let Some(row) =
                    store::visitor_conversation(pool, visitor.org, visitor.visitor, visitor.guest)
                        .await?
                else {
                    return Ok(());
                };
                if row.id != conversation {
                    return Ok(());
                }
                match event {
                    super::listener::ChatEvent::Message { .. } => {
                        if let Some(after) = self.last_seq {
                            self.deliver_messages(conversation, after).await?;
                        }
                    }
                    super::listener::ChatEvent::Conversation { .. } => {
                        let frame = ServerFrame::Conversation {
                            conversation: visitor_conversation(&row),
                        };
                        self.send(frame).await?;
                    }
                }
            }
            Role::Staff(staff) => {
                match event {
                    super::listener::ChatEvent::Message { .. } => {
                        if self.watched == Some(conversation)
                            && let Some(after) = self.last_seq
                        {
                            self.deliver_messages(conversation, after).await?;
                        }
                    }
                    super::listener::ChatEvent::Conversation { .. } => {
                        if let Some(frame) =
                            staff_conversation(&self.state, staff, conversation).await
                        {
                            self.send(frame).await?;
                        }
                    }
                }
                // Every inbox change updates the badge (`api.md` §24.2 `summary`).
                let summary = store::summary(self.state.pool()?, staff.org).await?;
                self.send(ServerFrame::Summary {
                    waiting: summary.waiting,
                    open: summary.open,
                })
                .await?;
            }
        }
        Ok(())
    }

    async fn deliver_messages(&mut self, conversation: Uuid, after: i32) -> Result<(), End> {
        let rows = store::messages_after(
            self.state.pool()?,
            self.role.org(),
            conversation,
            after,
            self.state.chat_limits.resume_limit,
        )
        .await?;
        let mut last = after;
        for row in rows {
            last = row.seq;
            let frame = ServerFrame::Message {
                conversation_id: conversation,
                message: message_view(row),
            };
            self.send(frame).await?;
        }
        self.last_seq = Some(last);
        Ok(())
    }

    async fn send(&mut self, frame: ServerFrame) -> Result<(), End> {
        self.socket
            .send(Message::Text(frame.text().into()))
            .await
            .map_err(|_| End::Closed)
    }
}

async fn staff_conversation(
    state: &AppState,
    staff: StaffSocket,
    conversation: Uuid,
) -> Option<ServerFrame> {
    let actor = Actor {
        user_id: staff.user,
        org_id: staff.org,
        role: staff.role,
    };
    let detail = service::conversation(
        state.pool().ok()?,
        &actor,
        conversation,
        crate::features::chat::dto::DetailQuery {
            after_seq: Some(i32::MAX as i64),
            limit: Some(1),
        },
    )
    .await
    .ok()?;
    Some(ServerFrame::Conversation {
        conversation: serde_json::to_value(detail.conversation).ok()?,
    })
}

fn visitor_conversation(row: &ConvRow) -> serde_json::Value {
    json!(VisitorConversationEvent {
        id: row.id,
        status: row.status.clone(),
        contact: row.contact_name.as_ref().map(|name| VisitorContact {
            name: name.clone(),
            has_email: row.contact_email.is_some(),
            has_phone: row.contact_phone.is_some(),
        }),
        waiting: row.awaiting_since.is_some(),
        last_seq: row.last_seq,
    })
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

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })))
        .await;
}
