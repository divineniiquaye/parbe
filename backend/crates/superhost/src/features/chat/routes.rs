use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use superhost_domain::pagination::Page;
use uuid::Uuid;

use super::catalogue;
use super::dto::{
    BotAnswerInput, BotAnswerPatch, BotAnswerView, CannedInput, CannedPatch, CannedView,
    ContactInput, ConversationEnvelope, ConversationWrite, ConversationsQuery, DetailQuery,
    EmptyInput, MessageInput, PollQuery, QuickReplyInput, ReadInput, SessionInput, SessionView,
    StaffConversation, StaffDetail, StaffMessageInput, StaffMessageWrite, StaffSummary, TicketView,
};
use super::error::ChatError;
use super::headers::Visitor;
use super::service::{self, Written};
use super::socket;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery, parse_optional_body};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/chat/visitor/session", post(visitor_session))
        .route("/chat/visitor/conversation", get(visitor_poll))
        .route("/chat/visitor/messages", post(visitor_message))
        .route(
            "/chat/visitor/quick-replies/{id}",
            post(visitor_quick_reply),
        )
        .route("/chat/visitor/contact", post(visitor_contact))
        .route("/chat/visitor/read", post(visitor_read))
        .route("/chat/visitor/ticket", post(visitor_ticket))
        .route("/chat/summary", get(staff_summary))
        .route("/chat/conversations", get(staff_conversations))
        .route("/chat/conversations/{id}", get(staff_conversation))
        .route("/chat/conversations/{id}/messages", post(staff_message))
        .route("/chat/conversations/{id}/close", post(staff_close))
        .route("/chat/conversations/{id}/reopen", post(staff_reopen))
        .route("/chat/ticket", post(staff_ticket))
        .route("/chat/socket", get(socket::upgrade))
        .route("/chat/bot-answers", get(bot_list).post(bot_create))
        .route(
            "/chat/bot-answers/{id}",
            patch(bot_update).delete(bot_delete),
        )
        .route("/chat/canned-replies", get(canned_list).post(canned_create))
        .route(
            "/chat/canned-replies/{id}",
            patch(canned_update).delete(canned_delete),
        )
}

fn socket_url(state: &AppState) -> Option<&str> {
    state.chat_socket_url.as_deref()
}

fn written<T: serde::Serialize>(outcome: Written<T>) -> Response {
    let status = if outcome.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    (status, Json(outcome.body)).into_response()
}

fn empty_body(bytes: &Bytes) -> Result<(), AppError> {
    parse_optional_body::<EmptyInput>(bytes).map(|_| ())
}

// ---------------------------------------------------------------------------------------------
// Visitor routes
// ---------------------------------------------------------------------------------------------

async fn visitor_session(
    State(state): State<AppState>,
    visitor: Visitor,
    ApiJson(input): ApiJson<SessionInput>,
) -> Result<Json<SessionView>, ChatError> {
    let view =
        service::session(state.pool()?, &visitor, input, socket_url(&state).is_some()).await?;
    Ok(Json(view))
}

async fn visitor_poll(
    State(state): State<AppState>,
    visitor: Visitor,
    ApiQuery(query): ApiQuery<PollQuery>,
) -> Result<Json<ConversationEnvelope>, ChatError> {
    let after = query.after_seq.unwrap_or(0);
    Ok(Json(service::poll(state.pool()?, &visitor, after).await?))
}

async fn visitor_message(
    State(state): State<AppState>,
    visitor: Visitor,
    ApiJson(input): ApiJson<MessageInput>,
) -> Result<Response, ChatError> {
    let outcome = service::send(state.pool()?, &visitor, input).await?;
    Ok(written(outcome))
}

async fn visitor_quick_reply(
    State(state): State<AppState>,
    visitor: Visitor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<QuickReplyInput>,
) -> Result<Response, ChatError> {
    let outcome = service::quick_reply(state.pool()?, &visitor, id, input).await?;
    Ok(written(outcome))
}

async fn visitor_contact(
    State(state): State<AppState>,
    visitor: Visitor,
    ApiJson(input): ApiJson<ContactInput>,
) -> Result<Json<ConversationWrite>, ChatError> {
    Ok(Json(
        service::contact(state.pool()?, &visitor, input).await?,
    ))
}

async fn visitor_read(
    State(state): State<AppState>,
    visitor: Visitor,
    ApiJson(input): ApiJson<ReadInput>,
) -> Result<StatusCode, ChatError> {
    service::read(state.pool()?, &visitor, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn visitor_ticket(
    State(state): State<AppState>,
    visitor: Visitor,
    body: Bytes,
) -> Result<Json<TicketView>, ChatError> {
    empty_body(&body)?;
    let view = service::visitor_ticket(state.pool()?, &visitor, socket_url(&state)).await?;
    Ok(Json(view))
}

// ---------------------------------------------------------------------------------------------
// Staff routes
// ---------------------------------------------------------------------------------------------

async fn staff_summary(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<StaffSummary>, ChatError> {
    Ok(Json(service::summary(state.pool()?, &actor).await?))
}

async fn staff_conversations(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<ConversationsQuery>,
) -> Result<Json<Page<StaffConversation>>, ChatError> {
    Ok(Json(
        service::conversations(state.pool()?, &actor, query).await?,
    ))
}

async fn staff_conversation(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiQuery(query): ApiQuery<DetailQuery>,
) -> Result<Json<StaffDetail>, ChatError> {
    Ok(Json(
        service::conversation(state.pool()?, &actor, id, query).await?,
    ))
}

async fn staff_message(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(input): ApiJson<StaffMessageInput>,
) -> Result<Response, ChatError> {
    let outcome = service::staff_message(state.pool()?, &actor, id, input).await?;
    Ok(written::<StaffMessageWrite>(outcome))
}

async fn staff_close(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Json<StaffConversation>, ChatError> {
    empty_body(&body)?;
    Ok(Json(service::close(state.pool()?, &actor, id).await?))
}

async fn staff_reopen(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Json<StaffConversation>, ChatError> {
    empty_body(&body)?;
    Ok(Json(service::reopen(state.pool()?, &actor, id).await?))
}

async fn staff_ticket(
    State(state): State<AppState>,
    actor: Actor,
    body: Bytes,
) -> Result<Json<TicketView>, ChatError> {
    empty_body(&body)?;
    let view = service::staff_ticket(state.pool()?, &actor, socket_url(&state)).await?;
    Ok(Json(view))
}

async fn bot_list(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<Page<BotAnswerView>>, ChatError> {
    Ok(Json(
        catalogue::list_bot_answers(state.pool()?, &actor).await?,
    ))
}

async fn bot_create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<BotAnswerInput>,
) -> Result<(StatusCode, Json<BotAnswerView>), ChatError> {
    let view = catalogue::create_bot_answer(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn bot_update(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(patch): ApiJson<BotAnswerPatch>,
) -> Result<Json<BotAnswerView>, ChatError> {
    Ok(Json(
        catalogue::update_bot_answer(state.pool()?, &actor, id, patch).await?,
    ))
}

async fn bot_delete(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ChatError> {
    catalogue::delete_bot_answer(state.pool()?, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn canned_list(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<Page<CannedView>>, ChatError> {
    Ok(Json(catalogue::list_canned(state.pool()?, &actor).await?))
}

async fn canned_create(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<CannedInput>,
) -> Result<(StatusCode, Json<CannedView>), ChatError> {
    let view = catalogue::create_canned(state.pool()?, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn canned_update(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    ApiJson(patch): ApiJson<CannedPatch>,
) -> Result<Json<CannedView>, ChatError> {
    Ok(Json(
        catalogue::update_canned(state.pool()?, &actor, id, patch).await?,
    ))
}

async fn canned_delete(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ChatError> {
    catalogue::delete_canned(state.pool()?, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
