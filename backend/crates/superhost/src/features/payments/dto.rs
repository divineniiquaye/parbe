use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentStart {
    pub authorization_url: String,
    pub reference: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PaymentVerifyInput {
    pub reference: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentReceived {
    pub paid: bool,
    #[serde(rename = "ref")]
    pub booking_ref: String,
    pub reference: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookAck {
    pub received: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundView {
    pub id: Uuid,
    pub amount_minor: i64,
    pub currency: String,
    pub status: String,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub processed_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentAttemptView {
    pub reference: String,
    pub amount_minor: i64,
    pub currency: String,
    pub mode: String,
    pub status: String,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub paid_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationPayments {
    pub attempts: Vec<PaymentAttemptView>,
    pub refunds: Vec<RefundView>,
    pub paid_minor: Option<i64>,
    pub refunded_minor: i64,
    pub currency: Option<String>,
}
