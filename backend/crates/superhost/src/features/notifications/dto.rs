use serde::{Deserialize, Serialize};
use superhost_connectors::{appstract_sms, plunk};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use super::recipient::{is_e164, is_placeholder};
use super::repo::LogRow;
use super::templates::Purpose;
use crate::enums::{NotificationChannel, NotificationStatus};
use crate::error::AppError;

pub struct OtpRequest {
    pub channel: NotificationChannel,
    pub to: String,
    pub code: String,
    pub purpose: Purpose,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOtp {
    channel: String,
    to: String,
    code: String,
    purpose: String,
}

impl OtpRequest {
    pub fn parse(body: &[u8]) -> Result<Self, AppError> {
        let raw: RawOtp = serde_json::from_slice(body).map_err(|_| {
            let mut fields = FieldErrors::new();
            fields.add(
                "body",
                "must be a JSON object with channel, to, code and purpose",
            );
            AppError::from(ApiError::fields(fields))
        })?;

        let mut fields = FieldErrors::new();
        let channel = match raw.channel.as_str() {
            "email" => Some(NotificationChannel::Email),
            "sms" => Some(NotificationChannel::Sms),
            _ => {
                fields.add("channel", "must be email or sms");
                None
            }
        };
        if !((4..=8).contains(&raw.code.len()) && raw.code.bytes().all(|b| b.is_ascii_digit())) {
            fields.add("code", "must be 4 to 8 digits");
        }
        let purpose = Purpose::parse(&raw.purpose);
        if purpose.is_none() {
            fields.add("purpose", "unknown purpose");
        }
        let to = match channel {
            Some(NotificationChannel::Email) => {
                let address = raw.to.trim();
                if is_placeholder(address) {
                    fields.add("to", "placeholder_address");
                } else if !plunk::is_valid_address(address) {
                    fields.add("to", "must be an email address");
                }
                address.to_owned()
            }
            Some(NotificationChannel::Sms) => {
                if !is_e164(&raw.to) {
                    fields.add("to", "must be an E.164 number");
                    String::new()
                } else if raw.to.starts_with("+233") {
                    appstract_sms::normalise_mobile_number(&raw.to).unwrap_or_else(|_| {
                        fields.add("to", "sms_country_unsupported");
                        String::new()
                    })
                } else {
                    // Any other country is decided by dispatch: the owner's switches and caps answer
                    // `sms_country_unsupported` for every reason (`api.md` §32.9).
                    raw.to.clone()
                }
            }
            // Push is not an OTP channel: the raw match above never yields it.
            Some(NotificationChannel::Push) | None => String::new(),
        };

        match (channel, purpose) {
            (Some(channel), Some(purpose)) if fields.is_empty() => Ok(Self {
                channel,
                to,
                code: raw.code,
                purpose,
            }),
            (Some(_), Some(_)) | (None, _) | (Some(_), None) => {
                Err(ApiError::fields(fields).into())
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct OtpResponse {
    pub status: NotificationStatus,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogQuery {
    pub channel: Option<NotificationChannel>,
    pub status: Option<NotificationStatus>,
    pub template: Option<String>,
    pub reservation_id: Option<Uuid>,
    pub provider: Option<String>,
    pub event: Option<String>,
    pub route: Option<LogRoute>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogRoute {
    Email,
    GhanaSms,
    InternationalSms,
    Push,
}

impl LogRoute {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::GhanaSms => "ghana_sms",
            Self::InternationalSms => "international_sms",
            Self::Push => "push",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogView {
    pub id: Uuid,
    pub channel: NotificationChannel,
    pub provider: String,
    pub template: String,
    pub recipient: String,
    pub status: NotificationStatus,
    pub provider_message_id: Option<String>,
    pub error: Option<String>,
    pub test: bool,
    pub reservation_id: Option<Uuid>,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
    pub event: Option<String>,
    pub route: Option<String>,
    pub delivered_via: Option<String>,
    pub attempt_count: i16,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub final_at: Option<OffsetDateTime>,
}

impl From<LogRow> for LogView {
    fn from(row: LogRow) -> Self {
        Self {
            id: row.id,
            channel: row.channel,
            provider: row.provider,
            template: row.template,
            recipient: row.recipient_masked,
            status: row.status,
            provider_message_id: row.provider_message_id,
            error: row.error,
            test: row.test,
            reservation_id: row.reservation_id,
            created_at: row.created_at,
            event: row.event,
            route: row.route,
            delivered_via: row.delivered_via,
            attempt_count: row.attempt_count,
            final_at: row.final_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogDetailView {
    #[serde(flatten)]
    pub entry: LogView,
    pub attempts: Vec<AttemptView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptView {
    pub seq: i16,
    pub provider: String,
    pub status: NotificationStatus,
    pub provider_message_id: Option<String>,
    pub delivered_via: Option<String>,
    pub error_code: Option<String>,
    pub error: Option<String>,
    pub segments: Option<i16>,
    pub encoding: Option<String>,
    pub cost: Option<CostView>,
    pub refunded: Option<bool>,
    pub test: bool,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub sent_at: Option<OffsetDateTime>,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub delivered_at: Option<OffsetDateTime>,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub final_at: Option<OffsetDateTime>,
    pub events: Vec<EventView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostView {
    pub amount_minor: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventView {
    pub source: String,
    pub status: NotificationStatus,
    pub error_code: Option<String>,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub occurred_at: OffsetDateTime,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    pub from: String,
    pub to: String,
    pub timezone: &'static str,
    pub by_channel: Vec<StatsGroup>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsGroup {
    pub channel: String,
    pub provider: String,
    pub total: i64,
    pub delivered: i64,
    pub failed: i64,
    pub suppressed: i64,
    pub pending: i64,
    pub skipped: i64,
    pub delivered_via_rcs: i64,
    pub delivered_via_sms: i64,
    pub cost: Vec<CostAmount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostAmount {
    pub currency: String,
    pub amount_minor: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_err_fields(body: &str) -> serde_json::Value {
        let err = OtpRequest::parse(body.as_bytes()).err().expect("refused");
        match err {
            AppError::Api(api) => api.details.expect("details"),
            AppError::Internal(_) => panic!("expected a validation error"),
        }
    }

    #[test]
    fn a_valid_email_body_is_accepted_and_trimmed() {
        let request = OtpRequest::parse(
            br#"{"channel":"email","to":" guest@example.com ","code":"102028","purpose":"sign-in"}"#,
        )
        .expect("valid");

        assert_eq!(request.to, "guest@example.com");
        assert_eq!(request.purpose, Purpose::SignIn);
    }

    #[test]
    fn a_ghana_number_is_normalised_and_a_foreign_one_is_passed_on_to_dispatch() {
        let ok = OtpRequest::parse(
            br#"{"channel":"sms","to":"+233241234567","code":"1234","purpose":"sign-in"}"#,
        )
        .expect("valid");
        assert_eq!(ok.to, "+233241234567");

        let foreign = OtpRequest::parse(
            br#"{"channel":"sms","to":"+14155550123","code":"1234","purpose":"sign-in"}"#,
        )
        .expect("dispatch decides whether the country is open");
        assert_eq!(foreign.to, "+14155550123");

        let malformed_ghana = parse_err_fields(
            r#"{"channel":"sms","to":"+2331234567","code":"1234","purpose":"sign-in"}"#,
        );
        assert_eq!(malformed_ghana["fields"]["to"], "sms_country_unsupported");
    }

    #[test]
    fn a_placeholder_email_is_refused_as_a_placeholder() {
        let fields = parse_err_fields(
            r#"{"channel":"email","to":"phone-3f2a9c@phone.ebaar.invalid","code":"1234","purpose":"sign-in"}"#,
        );
        assert_eq!(fields["fields"]["to"], "placeholder_address");
    }

    #[test]
    fn codes_must_be_four_to_eight_digits() {
        for code in ["123", "123456789", "12a4", ""] {
            let body = format!(
                r#"{{"channel":"email","to":"a@example.com","code":"{code}","purpose":"sign-in"}}"#
            );
            let fields = parse_err_fields(&body);
            assert_eq!(
                fields["fields"]["code"], "must be 4 to 8 digits",
                "code {code:?}"
            );
        }
    }

    #[test]
    fn unknown_fields_and_wrong_shapes_are_refused_without_echoing_values() {
        let unknown = parse_err_fields(
            r#"{"channel":"email","to":"a@example.com","code":"1234","purpose":"sign-in","extra":"S3CRET"}"#,
        );
        assert_eq!(
            unknown["fields"]["body"],
            "must be a JSON object with channel, to, code and purpose"
        );
        let text = unknown.to_string();
        assert!(!text.contains("S3CRET"), "{text}");

        let not_object = parse_err_fields("[1,2]");
        assert!(not_object["fields"]["body"].is_string());
    }

    #[test]
    fn an_unknown_channel_or_purpose_is_named_by_field() {
        let fields = parse_err_fields(
            r#"{"channel":"carrier-pigeon","to":"a@example.com","code":"1234","purpose":"login"}"#,
        );
        assert_eq!(fields["fields"]["channel"], "must be email or sms");
        assert_eq!(fields["fields"]["purpose"], "unknown purpose");
    }
}
