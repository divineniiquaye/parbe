// The secret key arrives already decrypted from the integrations registry and is never logged,
// printed or returned.

use std::fmt;
use std::time::Duration;

use reqwest::header::ACCEPT;
use reqwest::{Client, Method, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

pub const DEFAULT_BASE_URL: &str = "https://api.paystack.co";

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REFERENCE_LEN: usize = 100;
const MAX_MESSAGE_LEN: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Test,
    Live,
}

impl Environment {
    const fn key_prefix(self) -> &'static str {
        match self {
            Self::Test => "sk_test_",
            Self::Live => "sk_live_",
        }
    }
}

#[derive(Debug, Error)]
pub enum PaystackError {
    #[error("the secret key does not match the environment")]
    KeyMismatch,
    #[error("invalid request: {0}")]
    Invalid(&'static str),
    #[error("paystack could not be reached")]
    Transport,
    #[error("paystack refused the request (HTTP {status}): {message}")]
    Rejected { status: u16, message: String },
    #[error("paystack sent a response this adapter does not understand")]
    Malformed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus {
    Success,
    Failed,
    Abandoned,
    Pending,
}

impl TransactionStatus {
    fn from_provider(raw: &str) -> Self {
        match raw {
            "success" => Self::Success,
            "failed" | "reversed" => Self::Failed,
            "abandoned" => Self::Abandoned,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundStatus {
    Pending,
    Processed,
    Failed,
}

impl RefundStatus {
    fn from_provider(raw: &str) -> Self {
        match raw {
            "processed" => Self::Processed,
            "failed" => Self::Failed,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initialized {
    pub reference: String,
    pub authorization_url: String,
    pub access_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verification {
    pub provider_id: i64,
    pub reference: String,
    pub status: TransactionStatus,
    pub amount_minor: i64,
    pub currency: String,
    pub fee_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refund {
    pub id: i64,
    pub status: RefundStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefundRecord {
    pub id: i64,
    pub transaction_id: Option<i64>,
    pub transaction_reference: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub status: RefundStatus,
}

#[derive(Clone)]
pub struct PaystackClient {
    http: Client,
    base_url: String,
    key: String,
    environment: Environment,
}

impl fmt::Debug for PaystackClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaystackClient")
            .field("environment", &self.environment)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl PaystackClient {
    pub fn new(environment: Environment, secret_key: &str) -> Result<Self, PaystackError> {
        Self::with_base_url(environment, secret_key, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(
        environment: Environment,
        secret_key: &str,
        base_url: &str,
    ) -> Result<Self, PaystackError> {
        let prefix = environment.key_prefix();
        if !secret_key.starts_with(prefix) || secret_key.len() <= prefix.len() {
            return Err(PaystackError::KeyMismatch);
        }
        let http = Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|_| PaystackError::Transport)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            key: secret_key.to_owned(),
            environment,
        })
    }

    #[must_use]
    pub const fn environment(&self) -> Environment {
        self.environment
    }

    pub async fn initialize(
        &self,
        reference: &str,
        amount_minor: i64,
        currency: &str,
        email: &str,
        callback_url: Option<&str>,
    ) -> Result<Initialized, PaystackError> {
        validate_reference(reference)?;
        validate_amount(amount_minor)?;
        validate_currency(currency)?;
        let email = email.trim();
        validate_email(email)?;
        let body = initialize_body(reference, amount_minor, currency, email, callback_url);
        let data = self
            .send(Method::POST, "/transaction/initialize", Some(body))
            .await?;
        let started = parse_initialized(&data)?;
        // Paystack must echo the reference we sent; anything else is not the transaction we asked for.
        if started.reference != reference {
            return Err(PaystackError::Malformed);
        }
        Ok(started)
    }

    pub async fn check_connection(&self) -> Result<(), PaystackError> {
        self.send(Method::GET, "/balance", None).await.map(|_| ())
    }

    // The caller must check the amount and currency against the intent before it trusts the status.
    pub async fn verify(&self, reference: &str) -> Result<Verification, PaystackError> {
        validate_reference(reference)?;
        let path = format!("/transaction/verify/{reference}");
        let data = self.send(Method::GET, &path, None).await?;
        let verification = parse_verification(&data)?;
        if verification.reference != reference {
            return Err(PaystackError::Malformed);
        }
        Ok(verification)
    }

    pub async fn refund(
        &self,
        reference: &str,
        amount_minor: i64,
    ) -> Result<Refund, PaystackError> {
        validate_reference(reference)?;
        validate_amount(amount_minor)?;
        let body = refund_body(reference, amount_minor);
        let data = self.send(Method::POST, "/refund", Some(body)).await?;
        parse_refund(&data)
    }

    // The caller must check that the answer belongs to the payment attempt before it trusts it.
    pub async fn fetch_refund(&self, refund_id: i64) -> Result<RefundRecord, PaystackError> {
        if refund_id <= 0 {
            return Err(PaystackError::Invalid("the refund id must be positive"));
        }
        let path = format!("/refund/{refund_id}");
        let data = self.send(Method::GET, &path, None).await?;
        parse_refund_record(&data)
    }

    pub async fn list_refunds_page(
        &self,
        from: &str,
        page: u32,
    ) -> Result<Vec<RefundRecord>, PaystackError> {
        let from = from.trim();
        if from.is_empty() {
            return Err(PaystackError::Invalid(
                "the refund list needs a start instant",
            ));
        }
        if page == 0 {
            return Err(PaystackError::Invalid("the page starts at one"));
        }
        let path = format!(
            "/refund?from={}&perPage=100&page={page}",
            encode_query_value(from)
        );
        let data = self.send(Method::GET, &path, None).await?;
        let items = data.as_array().ok_or(PaystackError::Malformed)?;
        items.iter().map(parse_refund_record).collect()
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, PaystackError> {
        let url = format!("{}{path}", self.base_url);
        let mut request = self
            .http
            .request(method, url)
            .bearer_auth(&self.key)
            .header(ACCEPT, "application/json");
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(|_| PaystackError::Transport)?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|_| PaystackError::Transport)?;
        match serde_json::from_str::<Value>(&text) {
            Ok(payload) => unwrap_envelope(status, payload),
            // A non-2xx answer keeps its status even when the body is not JSON.
            Err(_) if !status.is_success() => Err(PaystackError::Rejected {
                status: status.as_u16(),
                message: "no message".to_owned(),
            }),
            Err(_) => Err(PaystackError::Malformed),
        }
    }
}

#[must_use]
pub fn webhook_signature(secret_key: &[u8], raw_body: &[u8]) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha512;

    let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(secret_key) else {
        return String::new();
    };
    mac.update(raw_body);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

// An empty key or an empty header never matches.
// The comparison looks at every byte, so timing does not reveal how much of the signature matched.
#[must_use]
pub fn verify_webhook_signature(secret_key: &[u8], raw_body: &[u8], header: &str) -> bool {
    if secret_key.is_empty() {
        return false;
    }
    let expected = webhook_signature(secret_key, raw_body);
    let provided = header.trim().to_ascii_lowercase();
    if provided.is_empty() || expected.len() != provided.len() {
        return false;
    }
    expected
        .bytes()
        .zip(provided.bytes())
        .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

#[must_use]
pub fn initialize_body(
    reference: &str,
    amount_minor: i64,
    currency: &str,
    email: &str,
    callback_url: Option<&str>,
) -> Value {
    let mut body = json!({
        "reference": reference,
        "amount": amount_minor,
        "currency": currency,
        "email": email,
    });
    if let Some(callback_url) = callback_url {
        body["callback_url"] = Value::from(callback_url);
    }
    body
}

#[must_use]
pub fn refund_body(reference: &str, amount_minor: i64) -> Value {
    json!({ "transaction": reference, "amount": amount_minor })
}

pub fn validate_reference(reference: &str) -> Result<(), PaystackError> {
    if reference.is_empty() || reference.len() > MAX_REFERENCE_LEN {
        return Err(PaystackError::Invalid(
            "the reference must be 1 to 100 characters",
        ));
    }
    if !reference
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(PaystackError::Invalid(
            "the reference may contain only letters, digits, '-' and '_'",
        ));
    }
    Ok(())
}

pub fn validate_amount(amount_minor: i64) -> Result<(), PaystackError> {
    if amount_minor <= 0 {
        return Err(PaystackError::Invalid("the amount must be positive"));
    }
    Ok(())
}

pub fn validate_currency(currency: &str) -> Result<(), PaystackError> {
    if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(PaystackError::Invalid(
            "the currency must be a three-letter code",
        ));
    }
    Ok(())
}

pub fn validate_email(email: &str) -> Result<(), PaystackError> {
    let trimmed = email.trim();
    if trimmed.is_empty() || trimmed.matches('@').count() != 1 || trimmed.len() > 254 {
        return Err(PaystackError::Invalid("the email is not usable"));
    }
    Ok(())
}

fn unwrap_envelope(status: StatusCode, payload: Value) -> Result<Value, PaystackError> {
    let accepted = payload
        .get("status")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !status.is_success() || !accepted {
        let message = payload
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("no message");
        return Err(PaystackError::Rejected {
            status: status.as_u16(),
            message: message.chars().take(MAX_MESSAGE_LEN).collect(),
        });
    }
    payload.get("data").cloned().ok_or(PaystackError::Malformed)
}

#[derive(Deserialize)]
struct InitializedData {
    authorization_url: String,
    access_code: String,
    reference: String,
}

fn parse_initialized(data: &Value) -> Result<Initialized, PaystackError> {
    let parsed: InitializedData =
        serde_json::from_value(data.clone()).map_err(|_| PaystackError::Malformed)?;
    Ok(Initialized {
        reference: parsed.reference,
        authorization_url: parsed.authorization_url,
        access_code: parsed.access_code,
    })
}

#[derive(Deserialize)]
struct VerificationData {
    id: i64,
    reference: String,
    status: String,
    amount: i64,
    currency: String,
    #[serde(default)]
    fees: Option<i64>,
}

fn parse_verification(data: &Value) -> Result<Verification, PaystackError> {
    let parsed: VerificationData =
        serde_json::from_value(data.clone()).map_err(|_| PaystackError::Malformed)?;
    Ok(Verification {
        provider_id: parsed.id,
        reference: parsed.reference,
        status: TransactionStatus::from_provider(&parsed.status),
        amount_minor: parsed.amount,
        currency: parsed.currency,
        fee_minor: parsed.fees,
    })
}

#[derive(Deserialize)]
struct RefundData {
    id: i64,
    status: String,
}

fn parse_refund(data: &Value) -> Result<Refund, PaystackError> {
    let parsed: RefundData =
        serde_json::from_value(data.clone()).map_err(|_| PaystackError::Malformed)?;
    Ok(Refund {
        id: parsed.id,
        status: RefundStatus::from_provider(&parsed.status),
    })
}

#[must_use]
pub fn parse_provider_id(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

#[must_use]
pub fn parse_minor_units(value: &Value) -> Option<i64> {
    let parsed = match value {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|raw| raw.fract() == 0.0)
                .map(|raw| raw as i64)
        }),
        Value::String(text) => {
            let text = text.trim();
            text.parse::<i64>().ok().or_else(|| {
                text.parse::<f64>()
                    .ok()
                    .filter(|raw| raw.fract() == 0.0)
                    .map(|raw| raw as i64)
            })
        }
        _ => None,
    }?;
    (parsed > 0).then_some(parsed)
}

fn text_field(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn parse_refund_record(data: &Value) -> Result<RefundRecord, PaystackError> {
    let object = data.as_object().ok_or(PaystackError::Malformed)?;
    let id = object
        .get("id")
        .and_then(parse_provider_id)
        .ok_or(PaystackError::Malformed)?;
    let amount_minor = object
        .get("amount")
        .and_then(parse_minor_units)
        .ok_or(PaystackError::Malformed)?;
    let currency = text_field(object.get("currency")).ok_or(PaystackError::Malformed)?;
    if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(PaystackError::Malformed);
    }
    let status = text_field(object.get("status")).ok_or(PaystackError::Malformed)?;
    let (transaction_id, transaction_reference) = match object.get("transaction") {
        Some(Value::Object(transaction)) => (
            transaction.get("id").and_then(parse_provider_id),
            text_field(transaction.get("reference")),
        ),
        Some(value) => (parse_provider_id(value), None),
        None => (None, None),
    };
    Ok(RefundRecord {
        id,
        transaction_id,
        transaction_reference: text_field(object.get("transaction_reference"))
            .or(transaction_reference),
        amount_minor,
        currency,
        status: RefundStatus::from_provider(&status),
    })
}

fn encode_query_value(raw: &str) -> String {
    let mut encoded = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b':' | b'_') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &str = "sk_test_0000000000000000example";
    const LIVE_KEY: &str = "sk_live_0000000000000000example";

    fn client() -> PaystackClient {
        PaystackClient::new(Environment::Test, TEST_KEY).unwrap()
    }

    #[test]
    fn a_test_environment_refuses_a_live_key_and_the_reverse() {
        assert!(matches!(
            PaystackClient::new(Environment::Test, LIVE_KEY),
            Err(PaystackError::KeyMismatch)
        ));
        assert!(matches!(
            PaystackClient::new(Environment::Live, TEST_KEY),
            Err(PaystackError::KeyMismatch)
        ));
    }

    #[test]
    fn an_empty_or_prefix_only_key_is_refused() {
        assert!(matches!(
            PaystackClient::new(Environment::Test, ""),
            Err(PaystackError::KeyMismatch)
        ));
        assert!(matches!(
            PaystackClient::new(Environment::Test, "sk_test_"),
            Err(PaystackError::KeyMismatch)
        ));
    }

    #[test]
    fn debug_output_never_contains_the_key() {
        let rendered = format!("{:?}", client());

        assert!(!rendered.contains("example"));
        assert!(!rendered.contains(TEST_KEY));
        assert!(rendered.contains("Test"));
    }

    #[test]
    fn the_initialize_body_sends_minor_units_and_the_reference_as_given() {
        // GHS 10.00 is 1000 pesewas. The amount goes out as given, never as a decimal.
        let body = initialize_body("c-7f3a_01", 1000, "GHS", "payer@example.com", None);

        assert_eq!(body["amount"], 1000);
        assert_eq!(body["currency"], "GHS");
        assert_eq!(body["reference"], "c-7f3a_01");
        assert_eq!(body["email"], "payer@example.com");
        assert!(body.get("callback_url").is_none());
    }

    #[test]
    fn a_callback_url_is_sent_when_given() {
        let body = initialize_body(
            "ref-1",
            500,
            "GHS",
            "a@b.co",
            Some("https://x.example/done"),
        );

        assert_eq!(body["callback_url"], "https://x.example/done");
    }

    #[tokio::test]
    async fn initialize_refuses_bad_input_locally() {
        let client = client();

        assert!(matches!(
            client.initialize("", 1000, "GHS", "a@b.co", None).await,
            Err(PaystackError::Invalid(_))
        ));
        assert!(matches!(
            client
                .initialize("has space", 1000, "GHS", "a@b.co", None)
                .await,
            Err(PaystackError::Invalid(_))
        ));
        assert!(matches!(
            client.initialize("ref-1", 0, "GHS", "a@b.co", None).await,
            Err(PaystackError::Invalid(_))
        ));
        assert!(matches!(
            client.initialize("ref-1", -5, "GHS", "a@b.co", None).await,
            Err(PaystackError::Invalid(_))
        ));
        assert!(matches!(
            client
                .initialize("ref-1", 1000, "ghs", "a@b.co", None)
                .await,
            Err(PaystackError::Invalid(_))
        ));
        assert!(matches!(
            client
                .initialize("ref-1", 1000, "GHS", "not-an-email", None)
                .await,
            Err(PaystackError::Invalid(_))
        ));
    }

    #[test]
    fn a_reference_is_limited_to_100_safe_characters() {
        assert!(validate_reference(&"a".repeat(100)).is_ok());
        assert!(validate_reference(&"a".repeat(101)).is_err());
        assert!(validate_reference("a/b").is_err());
        assert!(validate_reference("a?b").is_err());
    }

    #[test]
    fn the_status_map_matches_the_outcomes() {
        assert_eq!(
            TransactionStatus::from_provider("success"),
            TransactionStatus::Success
        );
        assert_eq!(
            TransactionStatus::from_provider("failed"),
            TransactionStatus::Failed
        );
        assert_eq!(
            TransactionStatus::from_provider("abandoned"),
            TransactionStatus::Abandoned
        );
        assert_eq!(
            TransactionStatus::from_provider("reversed"),
            TransactionStatus::Failed
        );
        assert_eq!(
            TransactionStatus::from_provider("ongoing"),
            TransactionStatus::Pending
        );
        assert_eq!(
            TransactionStatus::from_provider("pending"),
            TransactionStatus::Pending
        );
        assert_eq!(
            TransactionStatus::from_provider("unheard-of"),
            TransactionStatus::Pending
        );
    }

    #[test]
    fn a_verify_answer_is_parsed_with_its_fee_when_present() {
        let data = json!({
            "id": 4099260516_i64,
            "reference": "ref-1",
            "status": "success",
            "amount": 20000,
            "currency": "GHS",
            "fees": 390
        });

        let parsed = parse_verification(&data).unwrap();

        assert_eq!(parsed.provider_id, 4099260516);
        assert_eq!(parsed.status, TransactionStatus::Success);
        assert_eq!(parsed.amount_minor, 20000);
        assert_eq!(parsed.fee_minor, Some(390));
    }

    #[test]
    fn a_verify_answer_with_a_null_fee_has_no_fee() {
        let data = json!({
            "id": 1, "reference": "ref-1", "status": "pending",
            "amount": 500, "currency": "GHS", "fees": null
        });

        assert_eq!(parse_verification(&data).unwrap().fee_minor, None);
    }

    #[test]
    fn a_verify_answer_missing_its_amount_is_malformed() {
        let data = json!({ "id": 1, "reference": "ref-1", "status": "success", "currency": "GHS" });

        assert!(matches!(
            parse_verification(&data),
            Err(PaystackError::Malformed)
        ));
    }

    #[test]
    fn a_false_envelope_is_a_rejection_even_with_http_200() {
        let payload = json!({ "status": false, "message": "Transaction reference not found" });

        match unwrap_envelope(StatusCode::OK, payload) {
            Err(PaystackError::Rejected { status, message }) => {
                assert_eq!(status, 200);
                assert_eq!(message, "Transaction reference not found");
            }
            other => panic!("expected a rejection, got {other:?}"),
        }
    }

    #[test]
    fn a_non_2xx_status_is_a_rejection_even_with_a_true_envelope() {
        let payload = json!({ "status": true, "message": "ok", "data": {} });

        assert!(matches!(
            unwrap_envelope(StatusCode::BAD_GATEWAY, payload),
            Err(PaystackError::Rejected { status: 502, .. })
        ));
    }

    #[test]
    fn a_long_rejection_message_is_truncated() {
        let payload = json!({ "status": false, "message": "x".repeat(900) });

        match unwrap_envelope(StatusCode::BAD_REQUEST, payload) {
            Err(PaystackError::Rejected { message, .. }) => assert_eq!(message.len(), 200),
            other => panic!("expected a rejection, got {other:?}"),
        }
    }

    #[test]
    fn a_refund_answer_maps_its_status() {
        let data = json!({ "id": 77, "status": "processed" });

        let parsed = parse_refund(&data).unwrap();

        assert_eq!(
            parsed,
            Refund {
                id: 77,
                status: RefundStatus::Processed
            }
        );
        assert_eq!(
            RefundStatus::from_provider("pending"),
            RefundStatus::Pending
        );
        assert_eq!(RefundStatus::from_provider("failed"), RefundStatus::Failed);
    }

    #[test]
    fn a_refund_record_is_parsed_with_an_object_transaction_and_integer_amount() {
        let data = json!({
            "id": 7001,
            "transaction": { "id": 4099260516_i64, "reference": "PAY-EB-0001-ABC" },
            "amount": 120000,
            "currency": "GHS",
            "status": "processed"
        });

        let parsed = parse_refund_record(&data).unwrap();

        assert_eq!(
            parsed,
            RefundRecord {
                id: 7001,
                transaction_id: Some(4099260516),
                transaction_reference: Some("PAY-EB-0001-ABC".to_owned()),
                amount_minor: 120000,
                currency: "GHS".to_owned(),
                status: RefundStatus::Processed,
            }
        );
    }

    #[test]
    fn a_refund_record_accepts_numeric_strings_and_an_integer_transaction() {
        let data = json!({
            "id": "7002",
            "transaction": 4099260517_i64,
            "transaction_reference": "PAY-EB-0002-XYZ",
            "amount": "45000",
            "currency": "GHS",
            "status": "pending"
        });

        let parsed = parse_refund_record(&data).unwrap();

        assert_eq!(parsed.id, 7002);
        assert_eq!(parsed.transaction_id, Some(4099260517));
        assert_eq!(
            parsed.transaction_reference.as_deref(),
            Some("PAY-EB-0002-XYZ")
        );
        assert_eq!(parsed.amount_minor, 45000);
        assert_eq!(parsed.status, RefundStatus::Pending);
    }

    #[test]
    fn a_refund_record_without_a_transaction_is_still_parsed() {
        let data = json!({
            "id": 7003,
            "amount": 500,
            "currency": "USD",
            "status": "failed"
        });

        let parsed = parse_refund_record(&data).unwrap();

        assert_eq!(parsed.id, 7003);
        assert_eq!(parsed.transaction_id, None);
        assert_eq!(parsed.transaction_reference, None);
        assert_eq!(parsed.status, RefundStatus::Failed);
    }

    #[test]
    fn a_refund_record_missing_its_amount_currency_or_status_is_malformed() {
        let no_amount = json!({ "id": 1, "currency": "GHS", "status": "pending" });
        let no_currency = json!({ "id": 1, "amount": 100, "status": "pending" });
        let no_status = json!({ "id": 1, "amount": 100, "currency": "GHS" });
        let zero_amount = json!({ "id": 1, "amount": 0, "currency": "GHS", "status": "pending" });
        let lowercase = json!({ "id": 1, "amount": 100, "currency": "ghs", "status": "pending" });

        for data in [no_amount, no_currency, no_status, zero_amount, lowercase] {
            assert!(
                matches!(parse_refund_record(&data), Err(PaystackError::Malformed)),
                "{data}"
            );
        }
    }

    #[test]
    fn a_minor_unit_amount_is_an_integer_or_a_numeric_string_only() {
        assert_eq!(parse_minor_units(&json!(120000)), Some(120000));
        assert_eq!(parse_minor_units(&json!("120000")), Some(120000));
        assert_eq!(parse_minor_units(&json!(" 45000 ")), Some(45000));
        assert_eq!(parse_minor_units(&json!("120000.00")), Some(120000));
        assert_eq!(parse_minor_units(&json!(0)), None);
        assert_eq!(parse_minor_units(&json!("-5")), None);
        assert_eq!(parse_minor_units(&json!("12.5")), None);
        assert_eq!(parse_minor_units(&json!("not-a-number")), None);
        assert_eq!(parse_minor_units(&Value::Null), None);
    }

    #[test]
    fn a_provider_id_is_an_integer_or_a_numeric_string_only() {
        assert_eq!(parse_provider_id(&json!(7001)), Some(7001));
        assert_eq!(parse_provider_id(&json!("7001")), Some(7001));
        assert_eq!(parse_provider_id(&json!(" 7001 ")), Some(7001));
        assert_eq!(parse_provider_id(&json!("")), None);
        assert_eq!(parse_provider_id(&json!("abc")), None);
        assert_eq!(parse_provider_id(&Value::Null), None);
    }

    #[test]
    fn an_initialize_answer_parses_its_fields() {
        let data = json!({
            "authorization_url": "https://checkout.paystack.com/abc",
            "access_code": "abc",
            "reference": "ref-1"
        });

        let parsed = parse_initialized(&data).unwrap();

        assert_eq!(parsed.reference, "ref-1");
        assert_eq!(
            parsed.authorization_url,
            "https://checkout.paystack.com/abc"
        );
    }

    #[test]
    fn the_refund_body_carries_the_reference_and_minor_units() {
        let body = refund_body("c-7f3a_01", 1000);

        assert_eq!(body["transaction"], "c-7f3a_01");
        assert_eq!(body["amount"], 1000);
    }

    async fn stand_in(
        status: &'static str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0u8; 1024];
            // Read until the headers end, then until the declared body has arrived.
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                received.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&received).into_owned();
                if let Some(end) = text.find("\r\n\r\n") {
                    let declared = text
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(str::to_owned)
                        })
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if received.len() >= end + 4 + declared || read == 0 {
                        break;
                    }
                }
                if read == 0 {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&received).into_owned()
        });
        (format!("http://{address}"), handle)
    }

    #[tokio::test]
    async fn verify_sends_the_bearer_key_to_the_verify_path_and_reads_the_answer() {
        let answer = r#"{"status":true,"message":"ok","data":{"id":9,"reference":"ref-1","status":"success","amount":500,"currency":"GHS","fees":null}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let verification = client.verify("ref-1").await.unwrap();
        let request = server.await.unwrap();

        assert!(
            request.starts_with("GET /transaction/verify/ref-1 "),
            "{request}"
        );
        assert!(
            request.to_ascii_lowercase().contains(&format!(
                "authorization: bearer {}",
                TEST_KEY.to_ascii_lowercase()
            )),
            "the key goes in the Bearer header: {request}"
        );
        assert_eq!(verification.status, TransactionStatus::Success);
        assert_eq!(verification.amount_minor, 500);
    }

    #[tokio::test]
    async fn refund_posts_the_transaction_and_amount() {
        let answer = r#"{"status":true,"message":"ok","data":{"id":77,"status":"pending"}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let refund = client.refund("ref-1", 500).await.unwrap();
        let request = server.await.unwrap();

        assert!(request.starts_with("POST /refund "), "{request}");
        assert!(
            request.to_ascii_lowercase().contains(&format!(
                "authorization: bearer {}",
                TEST_KEY.to_ascii_lowercase()
            )),
            "the refund carries the Bearer key: {request}"
        );
        assert!(request.contains(r#""transaction":"ref-1""#), "{request}");
        assert!(request.contains(r#""amount":500"#), "{request}");
        assert_eq!(refund.id, 77);
        assert_eq!(refund.status, RefundStatus::Pending);
    }

    #[tokio::test]
    async fn a_non_json_error_answer_keeps_its_http_status() {
        let (base, server) = stand_in("502 Bad Gateway", "<html>bad gateway</html>").await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client.verify("ref-1").await;
        server.await.unwrap();

        assert!(matches!(
            result,
            Err(PaystackError::Rejected { status: 502, .. })
        ));
    }

    #[tokio::test]
    async fn a_non_json_success_answer_is_malformed() {
        let (base, server) = stand_in("200 OK", "<html>not json</html>").await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client.verify("ref-1").await;
        server.await.unwrap();

        assert!(matches!(result, Err(PaystackError::Malformed)));
    }

    #[tokio::test]
    async fn initialize_sends_the_trimmed_email() {
        let answer = r#"{"status":true,"message":"ok","data":{"authorization_url":"https://checkout.paystack.com/x","access_code":"x","reference":"ref-1"}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        client
            .initialize("ref-1", 1000, "GHS", "  payer@example.com  ", None)
            .await
            .unwrap();
        let request = server.await.unwrap();

        assert!(
            request.contains(r#""email":"payer@example.com""#),
            "{request}"
        );
        assert!(!request.contains("  payer"), "{request}");
    }

    #[tokio::test]
    async fn verify_refuses_an_answer_for_another_reference() {
        let answer = r#"{"status":true,"message":"ok","data":{"id":9,"reference":"other-ref","status":"success","amount":500,"currency":"GHS","fees":null}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client.verify("ref-1").await;
        server.await.unwrap();

        assert!(matches!(result, Err(PaystackError::Malformed)));
    }

    #[tokio::test]
    async fn initialize_refuses_an_answer_for_another_reference() {
        let answer = r#"{"status":true,"message":"ok","data":{"authorization_url":"https://checkout.paystack.com/x","access_code":"x","reference":"other-ref"}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client
            .initialize("ref-1", 1000, "GHS", "payer@example.com", None)
            .await;
        server.await.unwrap();

        assert!(matches!(result, Err(PaystackError::Malformed)));
    }

    #[tokio::test]
    async fn fetch_refund_sends_the_bearer_key_to_the_refund_path_and_reads_the_answer() {
        let answer = r#"{"status":true,"message":"ok","data":{"id":77,"transaction":{"id":9,"reference":"ref-1"},"amount":"120000","currency":"GHS","status":"processed"}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let refund = client.fetch_refund(77).await.unwrap();
        let request = server.await.unwrap();

        assert!(request.starts_with("GET /refund/77 "), "{request}");
        assert!(
            request.to_ascii_lowercase().contains(&format!(
                "authorization: bearer {}",
                TEST_KEY.to_ascii_lowercase()
            )),
            "the lookup carries the Bearer key: {request}"
        );
        assert_eq!(refund.id, 77);
        assert_eq!(refund.amount_minor, 120000);
        assert_eq!(refund.transaction_id, Some(9));
        assert_eq!(refund.transaction_reference.as_deref(), Some("ref-1"));
        assert_eq!(refund.status, RefundStatus::Processed);
    }

    #[tokio::test]
    async fn list_refunds_page_sends_from_perpage_and_page() {
        let answer = r#"{"status":true,"message":"ok","data":[{"id":11,"transaction":9,"amount":500,"currency":"GHS","status":"pending"}]}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let page = client
            .list_refunds_page("2026-12-01T15:04:05Z", 2)
            .await
            .unwrap();
        let request = server.await.unwrap();

        assert!(
            request.starts_with("GET /refund?from=2026-12-01T15:04:05Z&perPage=100&page=2 "),
            "{request}"
        );
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id, 11);
        assert_eq!(page[0].transaction_id, Some(9));
    }

    #[tokio::test]
    async fn a_refund_the_provider_does_not_know_keeps_its_404() {
        let answer = r#"{"status":false,"message":"Refund not found"}"#;
        let (base, server) = stand_in("404 Not Found", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client.fetch_refund(4040).await;
        server.await.unwrap();

        assert!(matches!(
            result,
            Err(PaystackError::Rejected { status: 404, .. })
        ));
    }

    #[tokio::test]
    async fn a_refund_list_answer_that_is_not_an_array_is_malformed() {
        let answer = r#"{"status":true,"message":"ok","data":{"id":1}}"#;
        let (base, server) = stand_in("200 OK", answer).await;
        let client = PaystackClient::with_base_url(Environment::Test, TEST_KEY, &base).unwrap();

        let result = client.list_refunds_page("2026-12-01T15:04:05Z", 1).await;
        server.await.unwrap();

        assert!(matches!(result, Err(PaystackError::Malformed)));
    }

    #[test]
    fn the_signature_matches_the_rfc_4231_hmac_sha512_vector() {
        // RFC 4231, test case 1: key of twenty 0x0b bytes, data "Hi There".
        let key = [0x0b_u8; 20];
        let expected = "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854";

        assert_eq!(webhook_signature(&key, b"Hi There"), expected);
    }

    #[test]
    fn a_webhook_verifies_only_with_the_right_key_body_and_signature() {
        let secret = b"sk_test_webhook_example";
        let body = br#"{"event":"charge.success"}"#;
        let signature = webhook_signature(secret, body);

        assert!(verify_webhook_signature(secret, body, &signature));
        assert!(
            !verify_webhook_signature(secret, br#"{"event":"charge.failed"}"#, &signature),
            "a changed body"
        );
        assert!(
            !verify_webhook_signature(b"sk_test_other", body, &signature),
            "another key"
        );
        assert!(!verify_webhook_signature(secret, body, ""), "no header");
        assert!(
            !verify_webhook_signature(b"", body, &webhook_signature(b"", body)),
            "an empty key never verifies"
        );
        assert!(
            !verify_webhook_signature(secret, body, "not-hex"),
            "a malformed header"
        );
    }
}
