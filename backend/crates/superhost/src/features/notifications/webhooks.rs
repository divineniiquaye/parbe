use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_connectors::appstract_sms;
use superhost_domain::ApiError;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::events::{self, Event, Vars};
use super::fanout::{self, Emit, Recipients};
use super::service::Context;
use super::status_repo::{self, Found, Transition};
use crate::enums::{NotificationStatus, Provider};
use crate::error::AppError;
use crate::features::integrations::ProviderRegistry;
use crate::features::orgs;
use crate::internal::constant_time_eq;

pub const MAX_BODY_BYTES: usize = 16 * 1024;
const MAX_STORED_TEXT: usize = 200;
const APPSTRACT_DATA_KEYS: [&str; 6] = [
    "id",
    "status",
    "segments",
    "errorCode",
    "refunded",
    "batchId",
];

pub async fn appstract(
    ctx: &Context<'_>,
    raw_body: &[u8],
    signature: Option<&str>,
) -> Result<(), AppError> {
    let (db, registry) = (ctx.db, ctx.registry);
    let org = storefront(db).await?;
    let Some(secret) = registry
        .webhook_secret(db, org, Provider::AppstractSms, "webhookSecret")
        .await?
    else {
        return Err(unauthorised());
    };
    let Some(header) = signature else {
        return Err(unauthorised());
    };
    let now = OffsetDateTime::now_utc().unix_timestamp();
    if !appstract_sms::verify_webhook_signature(secret.as_bytes(), header, raw_body, now) {
        return Err(unauthorised());
    }
    check_size(raw_body)?;
    let value: Value = serde_json::from_slice(raw_body)
        .map_err(|_| ApiError::validation("the webhook body is not JSON"))?;
    let event = read_appstract(&value)?;
    let mut tx = db.begin().await?;
    let mut owner = None;
    if status_repo::claim_event(
        &mut tx,
        "appstract_sms",
        &event.id,
        &appstract_payload(&value),
    )
    .await?
    {
        let outcome = decide_appstract(&mut tx, org, &event).await?;
        status_repo::mark_event(&mut tx, "appstract_sms", &event.id, outcome.stored()).await?;
        if outcome == Outcome::Ignored {
            owner = owner_event(&value, &event);
        }
    }
    tx.commit().await?;
    // The owners' warning is raised after the claim has committed, so a retried webhook raises nothing new.
    if let Some((kind, vars)) = owner {
        let emit = Emit {
            org_id: org,
            event: kind,
            entity: Uuid::new_v4(),
            reservation_id: None,
            vars,
        };
        fanout::emit(ctx, Recipients::Staff, &emit).await;
    }
    Ok(())
}

fn owner_event(value: &Value, event: &AppstractEvent) -> Option<(Event, Vars)> {
    let data = value.get("data").filter(|data| data.is_object())?;
    let text = |key: &str| data.get(key).and_then(scalar_text).unwrap_or_default();
    match event.kind.as_str() {
        "balance.low" => Some((
            Event::StaffSmsBalanceLow,
            Vars {
                balance: text("balance"),
                currency: text("currency"),
                ..Vars::default()
            },
        )),
        "sender_id.updated" => Some((
            Event::StaffSenderIdUpdated,
            Vars {
                sender_name: text("name"),
                sender_status: event.status.clone().unwrap_or_default(),
                rejection_reason: events::cut(&text("rejectionReason"), MAX_STORED_TEXT),
                ..Vars::default()
            },
        )),
        _ => None,
    }
}

fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub async fn onesignal(
    db: &PgPool,
    registry: &ProviderRegistry,
    raw_body: &[u8],
    authorization: Option<&str>,
) -> Result<(), AppError> {
    let org = storefront(db).await?;
    let Some(token) = registry
        .webhook_secret(db, org, Provider::Onesignal, "eventStreamToken")
        .await?
    else {
        return Err(unauthorised());
    };
    let expected = format!("Bearer {token}");
    let Some(presented) = authorization else {
        return Err(unauthorised());
    };
    if !constant_time_eq(presented.as_bytes(), expected.as_bytes()) {
        return Err(unauthorised());
    }
    check_size(raw_body)?;
    let value: Value = serde_json::from_slice(raw_body)
        .map_err(|_| ApiError::validation("the webhook body is not JSON"))?;
    let event = read_onesignal(&value)?;
    let mut tx = db.begin().await?;
    if status_repo::claim_event(&mut tx, "onesignal", &event.id, &onesignal_payload(&event)).await?
    {
        let outcome = decide_onesignal(&mut tx, org, &event).await?;
        status_repo::mark_event(&mut tx, "onesignal", &event.id, outcome.stored()).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Processed,
    Ignored,
}

impl Outcome {
    fn stored(self) -> &'static str {
        match self {
            Self::Processed => "processed",
            Self::Ignored => "ignored",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// AppStract (`providers.md` §12.3–§12.4)
// ---------------------------------------------------------------------------------------------

struct AppstractEvent {
    id: String,
    kind: String,
    at: OffsetDateTime,
    message: Option<String>,
    status: Option<String>,
    segments: Option<i64>,
    error_code: Option<String>,
    refunded: Option<bool>,
}

fn read_appstract(value: &Value) -> Result<AppstractEvent, AppError> {
    let id = required_text(value, "id")?;
    let kind = required_text(value, "type")?;
    let data = value.get("data").filter(|data| data.is_object());
    let field = |key: &str| data.and_then(|data| data.get(key));
    Ok(AppstractEvent {
        id,
        kind,
        at: event_time(value.get("createdAt")),
        message: field("id").and_then(Value::as_str).map(str::to_owned),
        status: field("status").and_then(Value::as_str).map(str::to_owned),
        segments: field("segments").and_then(Value::as_i64),
        error_code: field("errorCode")
            .and_then(Value::as_str)
            .map(str::to_owned),
        refunded: field("refunded").and_then(Value::as_bool),
    })
}

fn appstract_payload(value: &Value) -> Value {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut data = Map::new();
    if let Some(source) = value.get("data").and_then(Value::as_object) {
        let mut keys: Vec<&str> = APPSTRACT_DATA_KEYS.to_vec();
        match kind {
            "balance.low" => keys.extend(["balance", "threshold", "currency"]),
            "sender_id.updated" => keys.extend(["name", "rejectionReason"]),
            _ => {}
        }
        for key in keys {
            if let Some(kept) = source.get(key).and_then(stored_scalar) {
                data.insert(key.to_owned(), kept);
            }
        }
    }
    json!({
        "type": kind,
        "createdAt": value.get("createdAt").and_then(stored_scalar).unwrap_or(Value::Null),
        "data": Value::Object(data),
    })
}

async fn decide_appstract(
    conn: &mut PgConnection,
    org: Uuid,
    event: &AppstractEvent,
) -> Result<Outcome, AppError> {
    let Some(message) = event.message.as_deref() else {
        return Ok(Outcome::Ignored);
    };
    let (status, error_code, delivered_via) = match event.kind.as_str() {
        "message.sent" => (NotificationStatus::Sent, None, None),
        "message.delivered" => (NotificationStatus::Delivered, None, Some("sms")),
        "message.failed" => {
            let status = match event.status.as_deref() {
                Some("undelivered") => NotificationStatus::Undelivered,
                Some("failed") => NotificationStatus::Failed,
                Some("expired") => NotificationStatus::Expired,
                _ => return Ok(Outcome::Ignored),
            };
            (
                status,
                Some(appstract_error_code(event.error_code.as_deref())),
                None,
            )
        }
        // `balance.low` and `sender_id.updated` raise owner events in NT-12; `batch.completed` and the rest are ignored.
        _ => return Ok(Outcome::Ignored),
    };
    let Some(found) = status_repo::find_attempt(conn, org, "appstract_sms", message).await? else {
        return Ok(Outcome::Ignored);
    };
    apply(
        conn,
        org,
        &found,
        &Input {
            status,
            event_id: &event.id,
            error_code: error_code.as_deref(),
            delivered_via,
            at: event.at,
            segments: event.segments.and_then(|value| i16::try_from(value).ok()),
            refunded: event.refunded,
        },
    )
    .await?;
    Ok(Outcome::Processed)
}

pub(super) fn appstract_error_code(raw: Option<&str>) -> String {
    match raw {
        Some(code)
            if (1..=48).contains(&code.len())
                && code.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                }) =>
        {
            format!("appstract.{code}")
        }
        _ => "appstract.unknown".to_owned(),
    }
}

// ---------------------------------------------------------------------------------------------
// OneSignal (`providers.md` §11.6)
// ---------------------------------------------------------------------------------------------

struct OneSignalEvent {
    id: String,
    kind: String,
    at: OffsetDateTime,
    message: Option<String>,
    timestamp: Value,
    subscription: Option<String>,
}

fn read_onesignal(value: &Value) -> Result<OneSignalEvent, AppError> {
    Ok(OneSignalEvent {
        id: required_text(value, "id")?,
        kind: required_text(value, "kind")?,
        at: event_time(value.get("timestamp")),
        message: value
            .get("messageId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        timestamp: value
            .get("timestamp")
            .and_then(stored_scalar)
            .unwrap_or(Value::Null),
        subscription: value
            .get("subscriptionId")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

fn onesignal_payload(event: &OneSignalEvent) -> Value {
    json!({
        "kind": truncate(&event.kind),
        "messageId": event.message.as_deref().map(truncate),
        "timestamp": event.timestamp,
    })
}

async fn decide_onesignal(
    conn: &mut PgConnection,
    org: Uuid,
    event: &OneSignalEvent,
) -> Result<Outcome, AppError> {
    let (status, delivered_via) = match event.kind.as_str() {
        "message.sms.delivered" => (NotificationStatus::Delivered, None),
        "message.sms.undelivered" => (NotificationStatus::Undelivered, None),
        "message.sms.failed" => (NotificationStatus::Failed, None),
        "message.email.received" => (NotificationStatus::Delivered, Some("email")),
        "message.email.bounced" => (NotificationStatus::Bounced, None),
        "message.email.failed" => (NotificationStatus::Failed, None),
        "message.email.suppressed" => (NotificationStatus::Suppressed, None),
        "message.push.failed" => return push_failed(conn, org, event).await,
        "message.push.unsubscribed" => return push_unsubscribed(conn, org, event).await,
        _ => return Ok(Outcome::Ignored),
    };
    let Some(message) = event.message.as_deref() else {
        return Ok(Outcome::Ignored);
    };
    let Some(found) = status_repo::find_attempt(conn, org, "onesignal", message).await? else {
        return Ok(Outcome::Ignored);
    };
    apply(
        conn,
        org,
        &found,
        &Input {
            status,
            event_id: &event.id,
            error_code: None,
            delivered_via,
            at: event.at,
            segments: None,
            refunded: None,
        },
    )
    .await?;
    Ok(Outcome::Processed)
}

async fn push_failed(
    conn: &mut PgConnection,
    org: Uuid,
    event: &OneSignalEvent,
) -> Result<Outcome, AppError> {
    let Some(message) = event.message.as_deref() else {
        return Ok(Outcome::Ignored);
    };
    let Some(found) = status_repo::find_attempt(conn, org, "onesignal", message).await? else {
        return Ok(Outcome::Ignored);
    };
    status_repo::record_unchanged(
        conn,
        &Transition {
            org_id: org,
            attempt_id: found.id,
            log_id: found.log_id,
            source: "webhook",
            status: found.status,
            provider_event_id: Some(&event.id),
            error_code: Some("push.failed"),
            delivered_via: None,
            at: event.at,
            segments: None,
            refunded: None,
            cost: None,
        },
    )
    .await?;
    Ok(Outcome::Processed)
}

async fn push_unsubscribed(
    conn: &mut PgConnection,
    org: Uuid,
    event: &OneSignalEvent,
) -> Result<Outcome, AppError> {
    let Some(subscription) = event.subscription.as_deref() else {
        return Ok(Outcome::Ignored);
    };
    status_repo::revoke_web_push(conn, org, subscription).await?;
    Ok(Outcome::Processed)
}

// ---------------------------------------------------------------------------------------------
// Shared
// ---------------------------------------------------------------------------------------------

struct Input<'a> {
    status: NotificationStatus,
    event_id: &'a str,
    error_code: Option<&'a str>,
    delivered_via: Option<&'a str>,
    at: OffsetDateTime,
    segments: Option<i16>,
    refunded: Option<bool>,
}

async fn apply(
    conn: &mut PgConnection,
    org: Uuid,
    found: &Found,
    input: &Input<'_>,
) -> Result<bool, AppError> {
    let transition = Transition {
        org_id: org,
        attempt_id: found.id,
        log_id: found.log_id,
        source: "webhook",
        status: input.status,
        provider_event_id: Some(input.event_id),
        error_code: input.error_code,
        delivered_via: input.delivered_via,
        at: input.at,
        segments: input.segments,
        refunded: input.refunded,
        cost: None,
    };
    Ok(status_repo::transition(conn, &transition).await?)
}

async fn storefront(db: &PgPool) -> Result<Uuid, AppError> {
    // No storefront means no org to verify against: the same refusal as a bad signature.
    orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(unauthorised)
}

fn unauthorised() -> AppError {
    ApiError::new(
        401,
        "UNAUTHENTICATED",
        "The webhook signature is not valid.",
    )
    .into()
}

fn check_size(raw_body: &[u8]) -> Result<(), AppError> {
    if raw_body.len() > MAX_BODY_BYTES {
        return Err(ApiError::new(
            413,
            "PAYLOAD_TOO_LARGE",
            "The webhook body is larger than 16 KiB.",
        )
        .into());
    }
    Ok(())
}

fn required_text(value: &Value, key: &str) -> Result<String, AppError> {
    match value.get(key).and_then(Value::as_str) {
        Some(text) if !text.is_empty() && text.chars().count() <= 200 => Ok(text.to_owned()),
        _ => Err(ApiError::validation(format!("the webhook body needs a usable {key}")).into()),
    }
}

fn event_time(value: Option<&Value>) -> OffsetDateTime {
    let parsed = match value {
        Some(Value::String(text)) => OffsetDateTime::parse(text, &Rfc3339).ok().or_else(|| {
            text.parse::<i64>()
                .ok()
                .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
        }),
        Some(Value::Number(number)) => number
            .as_i64()
            .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok()),
        _ => None,
    };
    parsed.unwrap_or_else(OffsetDateTime::now_utc)
}

fn stored_scalar(value: &Value) -> Option<Value> {
    match value {
        Value::String(text) => Some(Value::String(truncate(text))),
        Value::Number(_) | Value::Bool(_) => Some(value.clone()),
        Value::Null => Some(Value::Null),
        Value::Array(_) | Value::Object(_) => None,
    }
}

fn truncate(text: &str) -> String {
    text.chars().take(MAX_STORED_TEXT).collect()
}
