// The secret arrives already decrypted from the registry and is never logged, printed or returned.

use std::fmt;
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use reqwest::header::{ACCEPT, HeaderValue};
use reqwest::{Client, Method, redirect::Policy};
use serde_json::{Value, json};
use sha2::Sha256;
use thiserror::Error;

use crate::sanitise_provider_text;

pub const DEFAULT_BASE_URL: &str = "https://api.appstractone.com";

pub const TIMEOUT: Duration = Duration::from_secs(15);
pub const COVERED_CALLING_CODE: &str = "233";
pub const MAX_TEXT_CHARS: usize = 480;
pub const MAX_REFERENCE_BYTES: usize = 100;
pub const MAX_SENDER_CHARS: usize = 11;
pub const WEBHOOK_TOLERANCE_SECONDS: u64 = 300;

const MAX_MESSAGE_CHARS: usize = 200;
const MAX_CODE_CHARS: usize = 64;
const MAX_MESSAGE_ID_CHARS: usize = 100;
const MAX_CURRENCY_CHARS: usize = 8;

#[derive(Debug, Error)]
pub enum SmsError {
    #[error("the AppStract secret is missing")]
    MissingSecret,
    #[error("the sender ID is missing or not usable")]
    MissingSender,
    #[error("invalid SMS: {0}")]
    Invalid(&'static str),
    #[error("appstract could not be reached")]
    Transport,
    #[error("appstract refused the request (HTTP {status})")]
    Rejected {
        status: u16,
        code: String,
        message: String,
    },
    #[error("appstract sent a response this client does not understand")]
    Malformed,
}

impl SmsError {
    #[must_use]
    pub fn is_definite(&self) -> bool {
        match self {
            Self::MissingSecret | Self::MissingSender | Self::Invalid(_) => true,
            Self::Rejected { status, .. } => matches!(status, 400 | 401 | 402 | 403 | 409 | 429),
            Self::Transport | Self::Malformed => false,
        }
    }

    #[must_use]
    pub fn stored_text(&self) -> String {
        match self {
            Self::Rejected { code, message, .. } if message.is_empty() => {
                format!("appstract.{code}")
            }
            Self::Rejected { code, message, .. } => format!("appstract.{code}: {message}"),
            Self::Invalid(reason) => format!("appstract.invalid: {reason}"),
            Self::MissingSender => "appstract.invalid_sender".to_owned(),
            Self::MissingSecret => "appstract.missing_secret".to_owned(),
            Self::Transport => "appstract.transport".to_owned(),
            Self::Malformed => "appstract.malformed".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsCost {
    pub amount: String,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsAccepted {
    pub id: String,
    pub status: String,
    pub test: bool,
    pub segments: Option<u32>,
    pub encoding: Option<String>,
    pub cost: Option<SmsCost>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRecord {
    pub status: String,
    pub segments: Option<u32>,
    pub cost: Option<SmsCost>,
    pub error_code: Option<String>,
    pub sent_at: Option<String>,
    pub delivered_at: Option<String>,
    pub test: bool,
}

#[derive(Clone)]
pub struct AppstractSmsClient {
    http: Client,
    base_url: String,
    secret: String,
}

impl fmt::Debug for AppstractSmsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppstractSmsClient")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl AppstractSmsClient {
    pub fn new(secret: &str) -> Result<Self, SmsError> {
        Self::with_base_url(secret, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(secret: &str, base_url: &str) -> Result<Self, SmsError> {
        Self::with_timeout(secret, base_url, TIMEOUT)
    }

    pub fn with_timeout(secret: &str, base_url: &str, timeout: Duration) -> Result<Self, SmsError> {
        if secret.trim().is_empty() {
            return Err(SmsError::MissingSecret);
        }
        let http = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|_| SmsError::Transport)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            secret: secret.to_owned(),
        })
    }

    pub async fn send(
        &self,
        to: &str,
        from: &str,
        text: &str,
        reference: &str,
        idempotency_key: &str,
    ) -> Result<SmsAccepted, SmsError> {
        let number = normalise_mobile_number(to)?;
        if !is_valid_sender(from) {
            return Err(SmsError::MissingSender);
        }
        if text.trim().is_empty() || text.chars().count() > MAX_TEXT_CHARS {
            return Err(SmsError::Invalid("the text must be 1 to 480 characters"));
        }
        if reference.is_empty() || reference.len() > MAX_REFERENCE_BYTES {
            return Err(SmsError::Invalid(
                "the reference must be 1 to 100 characters",
            ));
        }
        let key = HeaderValue::from_str(idempotency_key)
            .map_err(|_| SmsError::Invalid("the idempotency key is not a header value"))?;
        let payload = json!({ "to": number, "from": from, "text": text, "reference": reference });
        let response = self
            .http
            .request(Method::POST, format!("{}/v1/messages", self.base_url))
            .bearer_auth(&self.secret)
            .header("Idempotency-Key", key)
            .header(ACCEPT, "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|_| SmsError::Transport)?;
        let status = response.status().as_u16();
        let body = response.text().await.map_err(|_| SmsError::Transport)?;
        parse_accepted(status, read_json(&body).as_ref())
    }

    pub async fn get_message(&self, id: &str) -> Result<MessageRecord, SmsError> {
        if !is_message_id(id) {
            return Err(SmsError::Invalid("the message id is not usable"));
        }
        let response = self
            .http
            .get(format!("{}/v1/messages/{id}", self.base_url))
            .bearer_auth(&self.secret)
            .header(ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| SmsError::Transport)?;
        let status = response.status().as_u16();
        let body = response.text().await.map_err(|_| SmsError::Transport)?;
        let answer = read_json(&body);
        if status != 200 {
            return Err(refusal(status, answer.as_ref()));
        }
        parse_message(answer.as_ref().ok_or(SmsError::Malformed)?, id)
    }
}

pub fn normalise_mobile_number(raw: &str) -> Result<String, SmsError> {
    let refused = || SmsError::Invalid("the number is not a Ghana mobile number");
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let national = if let Some(rest) = compact.strip_prefix('+') {
        rest.strip_prefix(COVERED_CALLING_CODE)
            .ok_or_else(refused)?
    } else if let Some(rest) = compact.strip_prefix(COVERED_CALLING_CODE) {
        rest
    } else {
        compact.strip_prefix('0').ok_or_else(refused)?
    };
    let valid = national.len() == 9
        && national.bytes().all(|byte| byte.is_ascii_digit())
        && matches!(national.as_bytes().first(), Some(b'2' | b'5'));
    if !valid {
        return Err(refused());
    }
    Ok(format!("+{COVERED_CALLING_CODE}{national}"))
}

#[must_use]
pub fn is_valid_sender(from: &str) -> bool {
    !from.is_empty()
        && from.chars().count() <= MAX_SENDER_CHARS
        && from.chars().all(|c| c.is_ascii_alphanumeric())
}

#[must_use]
pub fn parse_cost_minor(amount: &str) -> Option<i64> {
    let (whole, fraction) = match amount.split_once('.') {
        Some((whole, fraction)) => {
            if fraction.is_empty() || fraction.len() > 2 {
                return None;
            }
            (whole, Some(fraction))
        }
        None => (amount, None),
    };
    if whole.is_empty() || !whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let units: i64 = whole.parse().ok()?;
    let cents: i64 = match fraction {
        None => 0,
        Some(digits) => {
            if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let value: i64 = digits.parse().ok()?;
            if digits.len() == 1 { value * 10 } else { value }
        }
    };
    units.checked_mul(100)?.checked_add(cents)
}

#[must_use]
pub fn verify_webhook_signature(
    secret: &[u8],
    header: &str,
    raw_body: &[u8],
    now_unix: i64,
) -> bool {
    if secret.is_empty() {
        return false;
    }
    let Some((timestamp, signature)) = parse_signature_header(header) else {
        return false;
    };
    let Ok(sent_at) = timestamp.parse::<i64>() else {
        return false;
    };
    if now_unix.abs_diff(sent_at) > WEBHOOK_TOLERANCE_SECONDS {
        return false;
    }
    let Some(expected) = decode_hex(signature) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret) else {
        return false;
    };
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    mac.verify_slice(&expected).is_ok()
}

fn parse_signature_header(header: &str) -> Option<(&str, &str)> {
    let mut timestamp = None;
    let mut signature = None;
    for part in header.split(',') {
        let (key, value) = part.split_once('=')?;
        let repeated = match key {
            "t" => timestamp.replace(value).is_some(),
            "v1" => signature.replace(value).is_some(),
            _ => false,
        };
        if repeated {
            return None;
        }
    }
    let timestamp = timestamp?;
    let signature = signature?;
    let timestamp_ok = !timestamp.is_empty() && timestamp.bytes().all(|byte| byte.is_ascii_digit());
    let signature_ok = signature.len() == 64
        && signature
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    (timestamp_ok && signature_ok).then_some((timestamp, signature))
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(hex.get(index..index + 2)?, 16).ok())
        .collect()
}

fn read_json(body: &str) -> Option<Value> {
    serde_json::from_str(body).ok()
}

fn parse_accepted(status: u16, answer: Option<&Value>) -> Result<SmsAccepted, SmsError> {
    if status != 202 {
        return Err(refusal(status, answer));
    }
    let answer = answer.ok_or(SmsError::Malformed)?;
    let id = answer
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or(SmsError::Malformed)?;
    let state = answer
        .get("status")
        .and_then(Value::as_str)
        .ok_or(SmsError::Malformed)?;
    Ok(SmsAccepted {
        id: id.to_owned(),
        status: state.to_owned(),
        test: answer.get("test").and_then(Value::as_bool).unwrap_or(false),
        segments: segments_of(answer),
        encoding: answer
            .get("encoding")
            .and_then(Value::as_str)
            .map(str::to_owned),
        cost: parse_cost(answer.get("cost")),
    })
}

fn parse_message(answer: &Value, requested_id: &str) -> Result<MessageRecord, SmsError> {
    let names_another_message = answer
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(|returned| returned != requested_id);
    if names_another_message {
        return Err(SmsError::Malformed);
    }
    let state = answer
        .get("status")
        .and_then(Value::as_str)
        .filter(|state| !state.is_empty())
        .ok_or(SmsError::Malformed)?;
    Ok(MessageRecord {
        status: state.to_owned(),
        segments: segments_of(answer),
        cost: parse_cost(answer.get("cost")),
        error_code: answer
            .get("errorCode")
            .and_then(Value::as_str)
            .filter(|code| !code.is_empty())
            .map(sanitise_code),
        sent_at: answer
            .get("sentAt")
            .and_then(Value::as_str)
            .map(str::to_owned),
        delivered_at: answer
            .get("deliveredAt")
            .and_then(Value::as_str)
            .map(str::to_owned),
        test: answer.get("test").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn refusal(status: u16, answer: Option<&Value>) -> SmsError {
    let code = answer
        .and_then(|answer| answer.pointer("/error/code").or_else(|| answer.get("code")))
        .and_then(Value::as_str)
        .map_or_else(|| "unknown".to_owned(), sanitise_code);
    let message = answer
        .and_then(|answer| {
            answer
                .get("message")
                .or_else(|| answer.pointer("/error/message"))
        })
        .and_then(Value::as_str)
        .map(|text| sanitise_provider_text(text, MAX_MESSAGE_CHARS))
        .unwrap_or_default();
    SmsError::Rejected {
        status,
        code,
        message,
    }
}

fn sanitise_code(raw: &str) -> String {
    let safe = !raw.is_empty()
        && raw.len() <= MAX_CODE_CHARS
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if safe {
        raw.to_owned()
    } else {
        "unknown".to_owned()
    }
}

fn is_message_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_MESSAGE_ID_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn segments_of(answer: &Value) -> Option<u32> {
    answer
        .get("segments")
        .and_then(Value::as_u64)
        .and_then(|count| u32::try_from(count).ok())
}

fn parse_cost(value: Option<&Value>) -> Option<SmsCost> {
    let cost = value?;
    let amount = match cost.get("amount")? {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let currency = cost.get("currency")?.as_str()?;
    let currency_ok = !currency.is_empty()
        && currency.len() <= MAX_CURRENCY_CHARS
        && currency.bytes().all(|byte| byte.is_ascii_alphabetic());
    currency_ok.then(|| SmsCost {
        amount,
        currency: currency.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::stand_in::StandIn;

    const SECRET: &str = "appstract_secret_example_only";

    const WEBHOOK_SECRET: &[u8] = b"whsec_testsecret0000000000";
    const FIXTURE_BODY: &[u8] = br#"{"id":"evt_test_1","type":"message.delivered","createdAt":"2026-12-02T10:00:00Z","data":{"id":"msg_test_1","to":"+233241234567","from":"EbaarHomes","status":"delivered","segments":1,"reference":"otp-abc123","batchId":null,"errorCode":null,"refunded":false}}"#;
    const FIXTURE_T: i64 = 1_796_205_600;
    const FIXTURE_V1: &str = "acbcb06e75573288f5278598023e0e7f00a05cd52d320e86a5fd338b38e5c87a";

    fn fixture_header() -> String {
        format!("t={FIXTURE_T},v1={FIXTURE_V1}")
    }

    #[test]
    fn ghana_numbers_are_normalised_in_every_accepted_form() {
        assert_eq!(
            normalise_mobile_number("0241234567").unwrap(),
            "+233241234567"
        );
        assert_eq!(
            normalise_mobile_number("233241234567").unwrap(),
            "+233241234567"
        );
        assert_eq!(
            normalise_mobile_number("+233241234567").unwrap(),
            "+233241234567"
        );
        assert_eq!(
            normalise_mobile_number("+233 24 123 4567").unwrap(),
            "+233241234567"
        );
        assert_eq!(
            normalise_mobile_number("024-123-4567").unwrap(),
            "+233241234567"
        );
        assert_eq!(
            normalise_mobile_number("0551234567").unwrap(),
            "+233551234567"
        );
    }

    #[test]
    fn other_numbers_and_shapes_are_refused() {
        assert!(
            normalise_mobile_number("+2330241234567").is_err(),
            "national part starts with 0"
        );
        assert!(normalise_mobile_number("+447700900123").is_err());
        assert!(normalise_mobile_number("024123456").is_err(), "too short");
        assert!(normalise_mobile_number("02412345x7").is_err());
        assert!(
            normalise_mobile_number("0141234567").is_err(),
            "prefix 1 is not a mobile range"
        );
        assert!(normalise_mobile_number("").is_err());
    }

    #[test]
    fn the_sender_id_is_alphanumeric_and_at_most_eleven_characters() {
        assert!(is_valid_sender("EbaarHomes"));
        assert!(is_valid_sender("EbaarHome1"));
        assert!(!is_valid_sender("EbaarHomes12"));
        assert!(!is_valid_sender("Ebaar Homes"));
        assert!(!is_valid_sender(""));
    }

    #[test]
    fn debug_hides_the_secret_and_a_blank_secret_is_refused() {
        assert!(matches!(
            AppstractSmsClient::new(" "),
            Err(SmsError::MissingSecret)
        ));
        let client = AppstractSmsClient::new(SECRET).unwrap();

        assert!(!format!("{client:?}").contains(SECRET));
    }

    #[test]
    fn a_202_is_accepted_with_its_id_status_and_lenient_extras() {
        let answer = json!({
            "id": "msg_1", "to": "+233241234567", "status": "queued", "test": false,
            "encoding": "GSM-7", "segments": 2, "cost": { "amount": "0.04", "currency": "GHS" }
        });

        let accepted = parse_accepted(202, Some(&answer)).unwrap();

        assert_eq!(
            accepted,
            SmsAccepted {
                id: "msg_1".to_owned(),
                status: "queued".to_owned(),
                test: false,
                segments: Some(2),
                encoding: Some("GSM-7".to_owned()),
                cost: Some(SmsCost {
                    amount: "0.04".to_owned(),
                    currency: "GHS".to_owned(),
                }),
            }
        );
    }

    #[test]
    fn a_malformed_cost_is_dropped_and_the_id_is_kept() {
        let answer = json!({
            "id": "msg_2", "status": "queued", "segments": "two",
            "cost": { "amount": "0.04", "currency": "GH$" }
        });

        let accepted = parse_accepted(202, Some(&answer)).unwrap();

        assert_eq!(accepted.id, "msg_2");
        assert_eq!(accepted.segments, None);
        assert_eq!(accepted.cost, None);
    }

    #[test]
    fn a_202_without_an_id_or_a_body_is_malformed_and_ambiguous() {
        let no_id = json!({ "status": "queued" });

        let malformed = parse_accepted(202, Some(&no_id)).unwrap_err();
        let no_body = parse_accepted(202, None).unwrap_err();

        assert!(matches!(malformed, SmsError::Malformed));
        assert!(matches!(no_body, SmsError::Malformed));
        assert!(!malformed.is_definite());
    }

    #[test]
    fn any_other_status_is_a_refusal_with_a_truncated_message() {
        let refused = json!({ "error": { "message": "x".repeat(900) } });

        match parse_accepted(402, Some(&refused)) {
            Err(SmsError::Rejected {
                status, message, ..
            }) => {
                assert_eq!(status, 402);
                assert_eq!(message.chars().count(), 200);
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn the_cost_is_converted_to_minor_units_with_at_most_two_decimals() {
        assert_eq!(parse_cost_minor("0.04"), Some(4));
        assert_eq!(parse_cost_minor("1.5"), Some(150));
        assert_eq!(parse_cost_minor("12"), Some(1_200));
        assert_eq!(parse_cost_minor("0.123"), None, "three decimals");
        assert_eq!(parse_cost_minor("-1.00"), None, "a sign");
        assert_eq!(parse_cost_minor("1."), None, "no decimals after the point");
        assert_eq!(parse_cost_minor(".50"), None, "no whole part");
        assert_eq!(parse_cost_minor(""), None);
        assert_eq!(parse_cost_minor("1 0.04"), None);
        assert_eq!(parse_cost_minor("99999999999999999999"), None, "overflow");
    }

    #[test]
    fn the_definiteness_table_matches_the_contract() {
        for status in [400, 401, 402, 403, 409, 429] {
            let error = SmsError::Rejected {
                status,
                code: "unknown".to_owned(),
                message: String::new(),
            };
            assert!(error.is_definite(), "status {status}");
        }
        for status in [404, 500, 502, 503] {
            let error = SmsError::Rejected {
                status,
                code: "unknown".to_owned(),
                message: String::new(),
            };
            assert!(!error.is_definite(), "status {status}");
        }
        assert!(SmsError::Invalid("x").is_definite());
        assert!(SmsError::MissingSender.is_definite());
        assert!(!SmsError::Transport.is_definite());
        assert!(!SmsError::Malformed.is_definite());
    }

    #[test]
    fn an_unknown_error_code_is_sanitised_to_unknown() {
        assert_eq!(
            sanitise_code("insufficient_balance"),
            "insufficient_balance"
        );
        assert_eq!(sanitise_code("Bad Code!"), "unknown");
        assert_eq!(sanitise_code(""), "unknown");
        assert_eq!(sanitise_code(&"a".repeat(65)), "unknown");
    }

    #[test]
    fn the_signature_vector_is_accepted_at_its_own_time() {
        assert!(verify_webhook_signature(
            WEBHOOK_SECRET,
            &fixture_header(),
            FIXTURE_BODY,
            FIXTURE_T
        ));
    }

    #[test]
    fn a_wrong_secret_is_refused() {
        assert!(!verify_webhook_signature(
            b"whsec_wrongsecret00000000",
            &fixture_header(),
            FIXTURE_BODY,
            FIXTURE_T
        ));
        assert!(
            !verify_webhook_signature(
                b"testsecret0000000000",
                &fixture_header(),
                FIXTURE_BODY,
                FIXTURE_T
            ),
            "the prefix is part of the key"
        );
        assert!(!verify_webhook_signature(
            b"",
            &fixture_header(),
            FIXTURE_BODY,
            FIXTURE_T
        ));
    }

    #[test]
    fn a_flipped_byte_in_the_body_is_refused() {
        let mut tampered = FIXTURE_BODY.to_vec();
        let last = tampered.len() - 2;
        tampered[last] ^= 0x01;

        assert!(!verify_webhook_signature(
            WEBHOOK_SECRET,
            &fixture_header(),
            &tampered,
            FIXTURE_T
        ));
    }

    #[test]
    fn a_header_without_t_or_v1_is_refused() {
        assert!(!verify_webhook_signature(
            WEBHOOK_SECRET,
            &format!("v1={FIXTURE_V1}"),
            FIXTURE_BODY,
            FIXTURE_T
        ));
        assert!(!verify_webhook_signature(
            WEBHOOK_SECRET,
            &format!("t={FIXTURE_T}"),
            FIXTURE_BODY,
            FIXTURE_T
        ));
        assert!(
            !verify_webhook_signature(
                WEBHOOK_SECRET,
                &format!("t{FIXTURE_T},v1={FIXTURE_V1}"),
                FIXTURE_BODY,
                FIXTURE_T
            ),
            "a part without an equals sign"
        );
    }

    #[test]
    fn a_repeated_t_or_v1_is_refused() {
        assert!(!verify_webhook_signature(
            WEBHOOK_SECRET,
            &format!("{},v1={FIXTURE_V1}", fixture_header()),
            FIXTURE_BODY,
            FIXTURE_T
        ));
    }

    #[test]
    fn a_non_hex_or_uppercase_or_short_v1_is_refused() {
        let mut not_hex = FIXTURE_V1.to_owned();
        not_hex.replace_range(63.., "g");
        let upper = FIXTURE_V1.to_ascii_uppercase();
        let short = &FIXTURE_V1[..62];

        for signature in [not_hex.as_str(), upper.as_str(), short] {
            assert!(
                !verify_webhook_signature(
                    WEBHOOK_SECRET,
                    &format!("t={FIXTURE_T},v1={signature}"),
                    FIXTURE_BODY,
                    FIXTURE_T
                ),
                "signature {signature}"
            );
        }
    }

    #[test]
    fn a_malformed_timestamp_is_refused() {
        for timestamp in ["+1796205600", "1796205600.5", "", " 1796205600"] {
            assert!(
                !verify_webhook_signature(
                    WEBHOOK_SECRET,
                    &format!("t={timestamp},v1={FIXTURE_V1}"),
                    FIXTURE_BODY,
                    FIXTURE_T
                ),
                "timestamp {timestamp:?}"
            );
        }
    }

    #[test]
    fn a_timestamp_301_seconds_old_or_ahead_is_refused_and_300_is_accepted() {
        assert!(
            !verify_webhook_signature(
                WEBHOOK_SECRET,
                &fixture_header(),
                FIXTURE_BODY,
                FIXTURE_T + 301
            ),
            "301 s old"
        );
        assert!(
            !verify_webhook_signature(
                WEBHOOK_SECRET,
                &fixture_header(),
                FIXTURE_BODY,
                FIXTURE_T - 301
            ),
            "301 s ahead"
        );
        assert!(
            verify_webhook_signature(
                WEBHOOK_SECRET,
                &fixture_header(),
                FIXTURE_BODY,
                FIXTURE_T + 300
            ),
            "300 s old is inside the window"
        );
        assert!(
            verify_webhook_signature(
                WEBHOOK_SECRET,
                &fixture_header(),
                FIXTURE_BODY,
                FIXTURE_T - 300
            ),
            "300 s ahead is inside the window"
        );
    }

    #[test]
    fn a_replayed_signature_after_the_window_is_refused() {
        // The same header and body, delivered again an hour later.
        assert!(!verify_webhook_signature(
            WEBHOOK_SECRET,
            &fixture_header(),
            FIXTURE_BODY,
            FIXTURE_T + 3_600
        ));
    }

    #[tokio::test]
    async fn a_lookup_reads_status_segments_cost_and_a_safe_error_code() {
        let stand_in = StandIn::serve(
            200,
            r#"{"id":"msg_test_1","status":"undelivered","segments":1,"encoding":"GSM-7","cost":{"amount":"0.04","currency":"GHS"},"errorCode":"Network Error","sentAt":"2026-12-02T10:00:01Z","deliveredAt":null,"test":false}"#,
        )
        .await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let record = client.get_message("msg_test_1").await.unwrap();

        assert_eq!(record.status, "undelivered");
        assert_eq!(record.segments, Some(1));
        assert_eq!(
            record.cost,
            Some(SmsCost {
                amount: "0.04".to_owned(),
                currency: "GHS".to_owned(),
            })
        );
        assert_eq!(record.error_code.as_deref(), Some("unknown"));
        assert_eq!(record.sent_at.as_deref(), Some("2026-12-02T10:00:01Z"));
        assert_eq!(record.delivered_at, None);
        let requests = stand_in.requests();
        assert_eq!(
            requests[0].head.lines().next(),
            Some("GET /v1/messages/msg_test_1 HTTP/1.1")
        );
        assert_eq!(
            requests[0].header("authorization").as_deref(),
            Some(format!("Bearer {SECRET}").as_str())
        );
    }

    #[tokio::test]
    async fn an_unknown_message_is_an_error_and_not_a_record() {
        let stand_in = StandIn::serve(404, r#"{"message":"message not found"}"#).await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let error = client.get_message("msg_missing").await.unwrap_err();

        assert!(
            matches!(error, SmsError::Rejected { status: 404, .. }),
            "{error:?}"
        );
        assert!(!error.is_definite());
    }

    #[tokio::test]
    async fn a_server_error_on_lookup_is_ambiguous() {
        let stand_in = StandIn::serve(500, r#"{"message":"boom"}"#).await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let error = client.get_message("msg_test_1").await.unwrap_err();

        assert!(matches!(error, SmsError::Rejected { status: 500, .. }));
        assert!(!error.is_definite());
    }

    #[tokio::test]
    async fn a_lookup_for_another_message_or_without_a_status_is_malformed() {
        let other = StandIn::serve(200, r#"{"id":"msg_other","status":"sent"}"#).await;
        let no_status = StandIn::serve(200, r#"{"id":"msg_test_1"}"#).await;

        let other_error = AppstractSmsClient::with_base_url(SECRET, &other.base_url)
            .unwrap()
            .get_message("msg_test_1")
            .await
            .unwrap_err();
        let status_error = AppstractSmsClient::with_base_url(SECRET, &no_status.base_url)
            .unwrap()
            .get_message("msg_test_1")
            .await
            .unwrap_err();

        assert!(matches!(other_error, SmsError::Malformed));
        assert!(matches!(status_error, SmsError::Malformed));
    }

    #[tokio::test]
    async fn an_unusable_message_id_makes_no_request() {
        let stand_in = StandIn::serve(200, r#"{"status":"sent"}"#).await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let long = "a".repeat(101);
        for id in ["", "../v1/messages", "msg test", long.as_str()] {
            assert!(
                matches!(client.get_message(id).await, Err(SmsError::Invalid(_))),
                "id {id:?}"
            );
        }
        assert!(stand_in.requests().is_empty());
    }

    #[tokio::test]
    async fn a_send_posts_the_contract_payload_with_key_and_idempotency_header() {
        let stand_in = StandIn::serve(
            202,
            r#"{"id":"msg_1","to":"+233241234567","status":"queued","test":true}"#,
        )
        .await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let accepted = client
            .send(
                "0241234567",
                "EbaarHomes",
                "Your Ebaar Homes code is 102028.",
                "otp-3f2a9c",
                "idem-key-1",
            )
            .await
            .unwrap();

        assert_eq!(accepted.id, "msg_1");
        assert!(accepted.test);
        let requests = stand_in.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].head.lines().next(),
            Some("POST /v1/messages HTTP/1.1")
        );
        assert_eq!(
            requests[0].header("authorization").as_deref(),
            Some(format!("Bearer {SECRET}").as_str())
        );
        assert_eq!(
            requests[0].header("idempotency-key").as_deref(),
            Some("idem-key-1")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["to"], "+233241234567");
        assert_eq!(body["from"], "EbaarHomes", "the sender is sent as given");
        assert_eq!(body["reference"], "otp-3f2a9c");
    }

    #[tokio::test]
    async fn invalid_input_makes_no_request() {
        let stand_in = StandIn::serve(202, r#"{"id":"x","status":"queued"}"#).await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let foreign = client
            .send("+447700900123", "EbaarHomes", "hi", "r", "k")
            .await;
        let bad_sender = client
            .send("0241234567", "Ebaar Homes", "hi", "r", "k")
            .await;
        let empty_text = client
            .send("0241234567", "EbaarHomes", "  ", "r", "k")
            .await;

        assert!(matches!(foreign, Err(SmsError::Invalid(_))));
        assert!(matches!(bad_sender, Err(SmsError::MissingSender)));
        assert!(matches!(empty_text, Err(SmsError::Invalid(_))));
        assert!(stand_in.requests().is_empty());
    }

    #[tokio::test]
    async fn a_refusal_never_carries_the_secret_and_the_text_is_the_stored_text() {
        let stand_in = StandIn::serve(402, r#"{"message":"wallet is empty"}"#).await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let error = client
            .send("0241234567", "EbaarHomes", "hi", "r", "k")
            .await
            .unwrap_err();

        assert!(!error.to_string().contains(SECRET));
        assert!(
            !error.to_string().contains("wallet"),
            "Display carries no provider text"
        );
        assert_eq!(error.stored_text(), "appstract.unknown: wallet is empty");
        assert!(!format!("{error:?}").contains(SECRET));
    }

    #[tokio::test]
    async fn a_refusal_keeps_a_safe_code_and_redacts_numbers_and_addresses() {
        let stand_in = StandIn::serve(
            400,
            r#"{"error":{"code":"invalid_recipient","message":"bad number 0241234567 for guest@example.com"}}"#,
        )
        .await;
        let client = AppstractSmsClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let error = client
            .send("0241234567", "EbaarHomes", "hi", "r", "k")
            .await
            .unwrap_err();

        assert_eq!(
            error.stored_text(),
            "appstract.invalid_recipient: bad number [redacted] for [redacted]"
        );
        assert!(error.is_definite());
        assert!(!format!("{error} {error:?}").contains("0241234567"));
        assert!(!format!("{error} {error:?}").contains("guest@example.com"));
    }

    #[tokio::test]
    async fn a_server_that_never_answers_times_out_as_transport() {
        let stand_in = StandIn::silent().await;
        let client = AppstractSmsClient::with_timeout(
            SECRET,
            &stand_in.base_url,
            Duration::from_millis(200),
        )
        .unwrap();

        let result = client
            .send("0241234567", "EbaarHomes", "hi", "r", "k")
            .await;

        assert!(matches!(result, Err(SmsError::Transport)));
        assert!(!SmsError::Transport.is_definite());
    }
}
