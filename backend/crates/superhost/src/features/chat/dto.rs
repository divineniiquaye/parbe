use serde::{Deserialize, Serialize};
use superhost_domain::dates;
use time::OffsetDateTime;
use uuid::Uuid;

// ---------------------------------------------------------------------------------------------
// Requests: visitor routes
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SessionInput {
    pub page: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MessageInput {
    pub client_id: Uuid,
    pub body: String,
    #[serde(default)]
    pub page: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct QuickReplyInput {
    pub client_id: Uuid,
    #[serde(default)]
    pub page: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ContactInput {
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReadInput {
    pub seq: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollQuery {
    pub after_seq: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyInput {}

// ---------------------------------------------------------------------------------------------
// Responses: visitor routes
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub greeting: &'static str,
    pub bot_answers: Vec<BotChip>,
    pub conversation: Option<VisitorConversation>,
    pub signed_in: bool,
    pub staff_online: bool,
    pub socket: SocketView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotChip {
    pub id: Uuid,
    pub question: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SocketView {
    pub available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitorConversation {
    pub id: Uuid,
    pub status: String,
    pub contact: Option<VisitorContact>,
    pub waiting: bool,
    pub last_seq: i32,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitorContact {
    pub name: String,
    pub has_email: bool,
    pub has_phone: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationEnvelope {
    pub conversation: Option<VisitorConversation>,
    pub staff_online: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationWrite {
    pub conversation: VisitorConversation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketView {
    pub ticket: String,
    pub socket_url: String,
    #[serde(with = "dates::ser::instant")]
    pub expires_at: OffsetDateTime,
}

// ---------------------------------------------------------------------------------------------
// Shared: a message as every caller sees it (`api.md` §23.1)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub seq: i32,
    pub author_kind: String,
    pub author_name: Option<String>,
    pub body: String,
    pub bot_answer_id: Option<Uuid>,
    pub client_id: Option<Uuid>,
    #[serde(with = "dates::ser::instant")]
    pub created_at: OffsetDateTime,
}

// ---------------------------------------------------------------------------------------------
// Requests and responses: staff routes
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationsQuery {
    pub status: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailQuery {
    pub after_seq: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StaffMessageInput {
    pub client_id: Uuid,
    pub body: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSummary {
    pub waiting: i64,
    pub open: i64,
    #[serde(with = "dates::ser::instant_opt")]
    pub oldest_waiting_since: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffConversation {
    pub id: Uuid,
    pub status: String,
    #[serde(with = "dates::ser::instant")]
    pub created_at: OffsetDateTime,
    #[serde(with = "dates::ser::instant")]
    pub last_message_at: OffsetDateTime,
    pub last_seq: i32,
    #[serde(with = "dates::ser::instant_opt")]
    pub awaiting_since: Option<OffsetDateTime>,
    #[serde(with = "dates::ser::instant_opt")]
    pub first_staff_reply_at: Option<OffsetDateTime>,
    pub first_page: Option<String>,
    pub contact: Option<StaffContact>,
    pub guest: Option<GuestRef>,
    pub guest_restriction: Option<&'static str>,
    pub preview: Option<String>,
    #[serde(with = "dates::ser::instant_opt")]
    pub closed_at: Option<OffsetDateTime>,
    pub closed_by: Option<UserRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffContact {
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffMessageWrite {
    pub message: ChatMessage,
    pub conversation: StaffConversation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffDetail {
    pub conversation: StaffConversation,
    pub messages: Vec<ChatMessage>,
}

// ---------------------------------------------------------------------------------------------
// Bot answers and canned replies (`api.md` §23.3)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotAnswerInput {
    pub question: String,
    pub answer: String,
    #[serde(default)]
    pub active: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotAnswerPatch {
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub position: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotAnswerView {
    pub id: Uuid,
    pub question: String,
    pub answer: String,
    pub position: i32,
    pub active: bool,
    #[serde(with = "dates::ser::instant")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CannedInput {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub position: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CannedPatch {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub position: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CannedView {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub position: i32,
    #[serde(with = "dates::ser::instant")]
    pub updated_at: OffsetDateTime,
}
