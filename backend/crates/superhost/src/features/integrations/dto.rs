use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};
use superhost_connectors::{appstract_sms, plunk};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use super::error;
use crate::enums::{MemberRole, NotificationStatus, Provider};
use crate::error::AppError;

pub const READERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
pub const WRITERS: &[MemberRole] = &[MemberRole::Owner];

pub const DEFAULT_FROM_NAME: &str = "Ebaar Homes";
pub const API_KEY_MIN: usize = 8;
pub const API_KEY_MAX: usize = 512;

pub const PROVIDERS: [Provider; 4] = [
    Provider::Plunk,
    Provider::AppstractSms,
    Provider::Onesignal,
    Provider::Paystack,
];

pub const API_PUBLIC_ORIGIN: &str = "https://api.ebaarhomes.com";
pub const ADMIN_ORIGIN: &str = "https://app.ebaarhomes.com";

#[must_use]
pub fn label(provider: Provider) -> &'static str {
    super::registry::label(provider)
}

pub fn parse_provider(raw: &str) -> Result<Provider, AppError> {
    match raw {
        "plunk" => Ok(Provider::Plunk),
        "appstract_sms" => Ok(Provider::AppstractSms),
        "onesignal" => Ok(Provider::Onesignal),
        "paystack" => Ok(Provider::Paystack),
        _ => Err(error::unknown_provider()),
    }
}

#[must_use]
pub fn config_keys(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Plunk => &["fromEmail", "fromName", "replyTo"],
        Provider::AppstractSms => &["senderId"],
        Provider::Paystack => &["mode"],
        Provider::Onesignal => &[
            "appId",
            "adminAppId",
            "emailFromAddress",
            "emailFromName",
            "emailReplyTo",
            "smsFrom",
            "smsFromOtp",
        ],
    }
}

#[must_use]
pub fn webhook_url(provider: Provider) -> Option<String> {
    match provider {
        Provider::AppstractSms => Some(format!(
            "{API_PUBLIC_ORIGIN}/v1/public/webhooks/appstract-sms"
        )),
        Provider::Onesignal => Some(format!("{API_PUBLIC_ORIGIN}/v1/public/webhooks/onesignal")),
        Provider::Plunk | Provider::Paystack => None,
    }
}

#[must_use]
pub fn webhook_secret_field(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::AppstractSms => Some("webhookSecret"),
        Provider::Onesignal => Some("eventStreamToken"),
        Provider::Plunk | Provider::Paystack => None,
    }
}

// No `Debug`: `api_key` must never be printed.
pub struct UpsertInput {
    pub config: Value,
    pub secrets: Option<BTreeMap<String, String>>,
    pub enabled: bool,
}

impl UpsertInput {
    pub fn parse(provider: Provider, body: &[u8]) -> Result<Self, AppError> {
        let object = object_body(body)?;
        let mut fields = FieldErrors::new();
        reject_unknown(
            &object,
            &["config", "secrets", "enabled"],
            &mut fields,
            "body",
        );

        let config = match object.get("config") {
            Some(Value::Object(raw)) => normalise_config(provider, raw, &mut fields),
            Some(_) => {
                fields.add("config", "must be an object");
                Map::new()
            }
            None => {
                fields.add("config", "is required");
                Map::new()
            }
        };

        let secrets = match object.get("secrets") {
            None | Some(Value::Null) => None,
            Some(Value::Object(secrets)) => Some(read_secrets(provider, secrets, &mut fields)),
            Some(_) => {
                fields.add("secrets", "must be an object");
                None
            }
        };

        let enabled = match object.get("enabled") {
            Some(Value::Bool(flag)) => *flag,
            _ => {
                fields.add("enabled", "must be true or false");
                false
            }
        };

        fields.into_result()?;

        if enabled {
            // The config field each provider needs before it can be switched on, and its message.
            let required_field = match provider {
                Provider::Plunk => Some(("fromEmail", "is required to enable this provider")),
                Provider::AppstractSms => Some(("senderId", "is required to enable this provider")),
                Provider::Onesignal => Some(("appId", "required")),
                Provider::Paystack => None,
            };
            if let Some((field, message)) = required_field
                && config.get(field).is_some_and(Value::is_null)
            {
                let mut required = FieldErrors::new();
                required.add(&format!("config.{field}"), message);
                return Err(ApiError::fields(required).into());
            }
        }

        Ok(Self {
            config: Value::Object(config),
            secrets,
            enabled,
        })
    }
}

pub fn parse_test_recipient(provider: Provider, body: &[u8]) -> Result<String, AppError> {
    let object = object_body(body)?;
    let mut fields = FieldErrors::new();
    reject_unknown(&object, &["to"], &mut fields, "body");
    let recipient = match object.get("to") {
        Some(Value::String(to)) => to.trim().to_owned(),
        _ => {
            fields.add("to", "is required");
            String::new()
        }
    };
    fields.into_result()?;
    match provider {
        Provider::Plunk => {
            if !plunk::is_valid_address(&recipient) {
                let mut bad = FieldErrors::new();
                bad.add("to", "must be an email address");
                return Err(ApiError::fields(bad).into());
            }
            Ok(recipient)
        }
        Provider::AppstractSms => {
            appstract_sms::normalise_mobile_number(&recipient).map_err(|_| {
                let mut bad = FieldErrors::new();
                bad.add("to", "must be a Ghana mobile number");
                AppError::from(ApiError::fields(bad))
            })
        }
        // Paystack's test is a connection check; the service ignores the recipient.
        Provider::Paystack => Ok(recipient),
        // OneSignal's test body has a channel; it is read by `parse_onesignal_test`.
        Provider::Onesignal => Err(error::unknown_provider()),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OneSignalTest {
    Email(String),
    Sms(String),
    Push,
}

pub fn parse_onesignal_test(body: &[u8]) -> Result<OneSignalTest, AppError> {
    let object = object_body(body)?;
    let mut fields = FieldErrors::new();
    reject_unknown(&object, &["channel", "to"], &mut fields, "body");
    let channel = match object.get("channel") {
        Some(Value::String(channel)) if matches!(channel.as_str(), "email" | "sms" | "push") => {
            channel.as_str()
        }
        _ => {
            fields.add("channel", "must be email, sms or push");
            ""
        }
    };
    let to = match object.get("to") {
        None | Some(Value::Null) => None,
        Some(Value::String(to)) => Some(to.trim().to_owned()),
        Some(_) => {
            fields.add("to", "must be text");
            None
        }
    };
    let parsed = match (channel, to) {
        ("email", Some(to)) if plunk::is_valid_address(&to) => Some(OneSignalTest::Email(to)),
        ("email", _) => {
            fields.add("to", "must be an email address");
            None
        }
        ("sms", Some(to)) if is_e164(&to) => Some(OneSignalTest::Sms(to)),
        ("sms", _) => {
            fields.add("to", "must be an E.164 number, for example +447700900123");
            None
        }
        ("push", None) => Some(OneSignalTest::Push),
        ("push", Some(_)) => {
            fields.add("to", "is not used for push");
            None
        }
        _ => None,
    };
    fields.into_result()?;
    parsed.ok_or_else(|| AppError::from(ApiError::validation("the test body is not usable")))
}

#[must_use]
pub fn is_e164(raw: &str) -> bool {
    let Some(digits) = raw.strip_prefix('+') else {
        return false;
    };
    (8..=15).contains(&digits.len())
        && digits.as_bytes()[0] != b'0'
        && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn object_body(body: &[u8]) -> Result<Map<String, Value>, AppError> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(object)) => Ok(object),
        _ => {
            let mut fields = FieldErrors::new();
            fields.add("body", "must be a JSON object");
            Err(ApiError::fields(fields).into())
        }
    }
}

fn reject_unknown(
    object: &Map<String, Value>,
    allowed: &[&str],
    fields: &mut FieldErrors,
    field: &str,
) {
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        fields.add(field, "contains an unknown field");
    }
}

fn normalise_config(
    provider: Provider,
    raw: &Map<String, Value>,
    fields: &mut FieldErrors,
) -> Map<String, Value> {
    let allowed = config_keys(provider);
    if raw.keys().any(|key| !allowed.contains(&key.as_str())) {
        fields.add("config", "contains an unknown field");
    }
    let text = |field: &str, fields: &mut FieldErrors| -> Option<String> {
        match raw.get(field) {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) => {
                let trimmed = value.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            }
            Some(_) => {
                fields.add(&format!("config.{field}"), "must be text or null");
                None
            }
        }
    };
    let mut config = Map::new();
    match provider {
        Provider::Plunk => {
            let from_email = text("fromEmail", fields);
            if from_email
                .as_deref()
                .is_some_and(|v| !plunk::is_valid_address(v))
            {
                fields.add("config.fromEmail", "must be an email address");
            }
            let from_name =
                text("fromName", fields).unwrap_or_else(|| DEFAULT_FROM_NAME.to_owned());
            if from_name.chars().count() > 100 || from_name.chars().any(char::is_control) {
                fields.add("config.fromName", "must be 1 to 100 characters");
            }
            let reply_to = text("replyTo", fields);
            if reply_to
                .as_deref()
                .is_some_and(|v| !plunk::is_valid_address(v))
            {
                fields.add("config.replyTo", "must be an email address");
            }
            config.insert("fromEmail".into(), json!(from_email));
            config.insert("fromName".into(), json!(from_name));
            config.insert("replyTo".into(), json!(reply_to));
        }
        Provider::AppstractSms => {
            let sender = text("senderId", fields);
            if sender
                .as_deref()
                .is_some_and(|v| !appstract_sms::is_valid_sender(v))
            {
                fields.add("config.senderId", "must be 1 to 11 letters or digits");
            }
            config.insert("senderId".into(), json!(sender));
        }
        Provider::Paystack => {
            let mode = match raw.get("mode") {
                None | Some(Value::Null) => "test",
                Some(Value::String(value)) if value == "test" || value == "live" => value.as_str(),
                Some(Value::String(_)) => {
                    fields.add("config.mode", "must be test or live");
                    "test"
                }
                Some(_) => {
                    fields.add("config.mode", "must be test or live");
                    "test"
                }
            };
            config.insert("mode".into(), json!(mode));
        }
        Provider::Onesignal => {
            let app_id = text("appId", fields);
            let admin_app_id = text("adminAppId", fields);
            let email_from_address = text("emailFromAddress", fields);
            let email_from_name = text("emailFromName", fields);
            let email_reply_to = text("emailReplyTo", fields);
            let sms_from = text("smsFrom", fields);
            let sms_from_otp = text("smsFromOtp", fields);
            for (field, value) in [("appId", &app_id), ("adminAppId", &admin_app_id)] {
                if value.as_deref().is_some_and(|v| !is_uuid(v)) {
                    fields.add(&format!("config.{field}"), "must be a UUID");
                }
            }
            for (field, value) in [
                ("emailFromAddress", &email_from_address),
                ("emailReplyTo", &email_reply_to),
            ] {
                if value
                    .as_deref()
                    .is_some_and(|v| !plunk::is_valid_address(v))
                {
                    fields.add(&format!("config.{field}"), "must be an email address");
                }
            }
            if email_from_name
                .as_deref()
                .is_some_and(|v| v.chars().count() > 100 || v.chars().any(char::is_control))
            {
                fields.add("config.emailFromName", "must be 1 to 100 characters");
            }
            for (field, value) in [("smsFrom", &sms_from), ("smsFromOtp", &sms_from_otp)] {
                if value.as_deref().is_some_and(|v| !is_sms_sender(v)) {
                    fields.add(
                        &format!("config.{field}"),
                        "must be a OneSignal messaging service id (MG…) or an E.164 number",
                    );
                }
            }
            config.insert("appId".into(), json!(app_id));
            config.insert("adminAppId".into(), json!(admin_app_id));
            config.insert("emailFromAddress".into(), json!(email_from_address));
            config.insert("emailFromName".into(), json!(email_from_name));
            config.insert("emailReplyTo".into(), json!(email_reply_to));
            config.insert("smsFrom".into(), json!(sms_from));
            config.insert("smsFromOtp".into(), json!(sms_from_otp));
        }
    }
    config
}

fn is_uuid(raw: &str) -> bool {
    raw.len() == 36
        && raw.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn is_sms_sender(raw: &str) -> bool {
    let messaging = raw.strip_prefix("MG").is_some_and(|rest| {
        rest.len() == 32
            && rest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    });
    messaging || is_e164(raw)
}

fn secret_keys(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Plunk => &["apiKey"],
        Provider::AppstractSms => &["apiKey", "webhookSecret"],
        Provider::Paystack => &["apiKey", "testApiKey", "liveApiKey"],
        Provider::Onesignal => &["apiKey", "adminApiKey", "eventStreamToken"],
    }
}

fn secret_problem(provider: Provider, key: &str, value: &str) -> Option<&'static str> {
    match (provider, key) {
        (Provider::Onesignal, "apiKey" | "adminApiKey") => {
            if !value.starts_with("os_v2_app_") {
                return Some("must start with os_v2_app_");
            }
            (!(20..=API_KEY_MAX).contains(&value.chars().count()))
                .then_some("must be 20 to 512 characters")
        }
        (Provider::Onesignal, "eventStreamToken") => (!(32..=200).contains(&value.len())
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
        .then_some("must be 32 to 200 characters of letters, digits, _ and -"),
        (Provider::AppstractSms, "webhookSecret") => {
            let well_formed = value.strip_prefix("whsec_").is_some_and(|body| {
                (16..=200).contains(&body.len())
                    && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            });
            (!well_formed).then_some("must be whsec_ followed by 16 to 200 letters, digits or _")
        }
        _ => (!(API_KEY_MIN..=API_KEY_MAX).contains(&value.chars().count()))
            .then_some("must be 8 to 512 characters"),
    }
}

fn read_secrets(
    provider: Provider,
    secrets: &Map<String, Value>,
    fields: &mut FieldErrors,
) -> BTreeMap<String, String> {
    let allowed = secret_keys(provider);
    if secrets.keys().any(|key| !allowed.contains(&key.as_str())) {
        fields.add("secrets", "contains an unknown field");
    }
    let mut out = BTreeMap::new();
    for key in allowed {
        let Some(value) = secrets.get(*key) else {
            continue;
        };
        let Value::String(value) = value else {
            fields.add(&format!("secrets.{key}"), "must be text");
            continue;
        };
        let trimmed = value.trim();
        if let Some(problem) = secret_problem(provider, key, trimmed) {
            fields.add(&format!("secrets.{key}"), problem);
            continue;
        }
        if provider == Provider::Paystack {
            let (field, prefix) = match *key {
                "testApiKey" => ("secrets.testApiKey", "sk_test_"),
                "liveApiKey" => ("secrets.liveApiKey", "sk_live_"),
                _ => {
                    if trimmed.starts_with("sk_test_") {
                        ("secrets.apiKey", "sk_test_")
                    } else if trimmed.starts_with("sk_live_") {
                        ("secrets.apiKey", "sk_live_")
                    } else {
                        fields.add("secrets.apiKey", "must start with sk_test_ or sk_live_");
                        continue;
                    }
                }
            };
            if !trimmed.starts_with(prefix) {
                fields.add(field, format!("must start with {prefix}"));
                continue;
            }
            if trimmed.len() <= prefix.len() {
                fields.add(field, "must include the key after the prefix");
                continue;
            }
            let stored = if *key == "apiKey" {
                if trimmed.starts_with("sk_test_") {
                    "testApiKey"
                } else {
                    "liveApiKey"
                }
            } else {
                key
            };
            out.insert(stored.to_owned(), trimmed.to_owned());
        } else {
            out.insert((*key).to_owned(), trimmed.to_owned());
        }
    }
    out
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatedBy {
    pub user_id: Uuid,
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettingView {
    pub provider: &'static str,
    pub status: &'static str,
    pub mode: &'static str,
    pub config: Value,
    pub secret_last4: Value,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub last_tested_at: Option<OffsetDateTime>,
    pub last_test_error: Option<String>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub updated_at: Option<OffsetDateTime>,
    pub updated_by: Option<UpdatedBy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook: Option<WebhookView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookView {
    pub url: String,
    pub secret_set: bool,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub last_received_at: Option<OffsetDateTime>,
    pub last_result: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub status: NotificationStatus,
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_id: Option<Uuid>,
}

#[must_use]
pub fn config_view(provider: Provider, stored: Option<&Value>) -> Value {
    let mut out = Map::new();
    for key in config_keys(provider) {
        let mut value = stored
            .and_then(|config| config.get(*key))
            .cloned()
            .unwrap_or(Value::Null);
        if provider == Provider::Paystack && *key == "mode" && value.is_null() {
            value = json!("test");
        }
        out.insert((*key).to_owned(), value);
    }
    Value::Object(out)
}
