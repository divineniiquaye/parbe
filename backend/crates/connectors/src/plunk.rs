// The secret arrives already decrypted from the registry and is never logged, printed or returned.

use std::fmt;
use std::time::Duration;

use reqwest::header::ACCEPT;
use reqwest::{Client, Method, redirect::Policy};
use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

pub const DEFAULT_BASE_URL: &str = "https://next-api.useplunk.com";

pub const TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_SUBJECT_CHARS: usize = 200;
pub const MAX_BODY_BYTES: usize = 100_000;
pub const MAX_NAME_CHARS: usize = 100;
const MAX_ADDRESS_CHARS: usize = 254;
const MAX_MESSAGE_CHARS: usize = 200;

#[derive(Debug, Error)]
pub enum PlunkError {
    #[error("the Plunk secret is missing")]
    MissingSecret,
    #[error("invalid email: {0}")]
    Invalid(&'static str),
    #[error("plunk could not be reached")]
    Transport,
    #[error("plunk refused the send (HTTP {status}): {message}")]
    Rejected { status: u16, message: String },
    #[error("plunk sent a response this client does not understand")]
    Malformed,
}

#[derive(Clone, Copy)]
pub struct Email<'a> {
    pub to: &'a str,
    pub from: &'a str,
    pub from_name: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlunkSent {
    pub contact: Option<String>,
    pub event: Option<String>,
}

#[derive(Clone)]
pub struct PlunkClient {
    http: Client,
    base_url: String,
    secret: String,
}

impl fmt::Debug for PlunkClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlunkClient")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl PlunkClient {
    pub fn new(secret: &str) -> Result<Self, PlunkError> {
        Self::with_base_url(secret, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(secret: &str, base_url: &str) -> Result<Self, PlunkError> {
        Self::with_timeout(secret, base_url, TIMEOUT)
    }

    pub fn with_timeout(
        secret: &str,
        base_url: &str,
        timeout: Duration,
    ) -> Result<Self, PlunkError> {
        if secret.trim().is_empty() {
            return Err(PlunkError::MissingSecret);
        }
        let http = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|_| PlunkError::Transport)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            secret: secret.to_owned(),
        })
    }

    pub async fn send(&self, email: Email<'_>) -> Result<PlunkSent, PlunkError> {
        validate(&email)?;
        let payload = json!({
            "to": email.to.trim(),
            "from": email.from.trim(),
            "name": email.from_name,
            "subject": email.subject,
            "body": email.html,
        });
        let response = self
            .http
            .request(Method::POST, format!("{}/v1/send", self.base_url))
            .bearer_auth(&self.secret)
            .header(ACCEPT, "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|_| PlunkError::Transport)?;
        let status = response.status();
        let text = response.text().await.map_err(|_| PlunkError::Transport)?;
        let answer: Value = match serde_json::from_str(&text) {
            Ok(answer) => answer,
            Err(_) if status.is_success() => return Err(PlunkError::Malformed),
            Err(_) => {
                return Err(PlunkError::Rejected {
                    status: status.as_u16(),
                    message: "no message".to_owned(),
                });
            }
        };
        parse_send(status.as_u16(), &answer)
    }
}

#[must_use]
pub fn is_valid_address(address: &str) -> bool {
    let trimmed = address.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_ADDRESS_CHARS || trimmed.matches('@').count() != 1
    {
        return false;
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match trimmed.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.')
        }
        None => false,
    }
}

fn validate(email: &Email<'_>) -> Result<(), PlunkError> {
    if !is_valid_address(email.to) {
        return Err(PlunkError::Invalid("the recipient is not an email address"));
    }
    if !is_valid_address(email.from) {
        return Err(PlunkError::Invalid("the sender is not an email address"));
    }
    let name = email.from_name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(PlunkError::Invalid(
            "the sender name must be 1 to 100 characters",
        ));
    }
    if email.subject.trim().is_empty()
        || email.subject.chars().count() > MAX_SUBJECT_CHARS
        || email.subject.contains(['\r', '\n'])
    {
        return Err(PlunkError::Invalid(
            "the subject must be one line of 1 to 200 characters",
        ));
    }
    if email.html.is_empty() || email.html.len() > MAX_BODY_BYTES {
        return Err(PlunkError::Invalid("the body must be 1 to 100000 bytes"));
    }
    Ok(())
}

#[derive(Deserialize)]
struct SentData {
    contact: Option<String>,
    event: Option<String>,
}

fn parse_send(status: u16, answer: &Value) -> Result<PlunkSent, PlunkError> {
    let success = answer
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !(200..300).contains(&status) || !success {
        let message = answer
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("no message");
        return Err(PlunkError::Rejected {
            status,
            message: message.chars().take(MAX_MESSAGE_CHARS).collect(),
        });
    }
    let data = answer.get("data").cloned().unwrap_or(Value::Null);
    let parsed: SentData = serde_json::from_value(data).map_err(|_| PlunkError::Malformed)?;
    Ok(PlunkSent {
        contact: parsed.contact,
        event: parsed.event,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::stand_in::StandIn;

    const SECRET: &str = "plunk_secret_example_only";
    const FROM: &str = "bookings@ebaarhomes.com";

    fn email<'a>(to: &'a str, html: &'a str) -> Email<'a> {
        Email {
            to,
            from: FROM,
            from_name: "Ebaar Homes",
            subject: "Your Ebaar Homes code",
            html,
        }
    }

    #[test]
    fn an_empty_secret_is_refused_and_debug_hides_it() {
        assert!(matches!(
            PlunkClient::new("  "),
            Err(PlunkError::MissingSecret)
        ));
        let client = PlunkClient::new(SECRET).unwrap();

        assert!(!format!("{client:?}").contains(SECRET));
    }

    #[test]
    fn a_recipient_must_be_one_plain_address() {
        assert!(is_valid_address("guest@example.com"));
        assert!(!is_valid_address("two@@example.com"));
        assert!(!is_valid_address("no-at-sign"));
        assert!(!is_valid_address("kofi mensah@example.com"));
        assert!(!is_valid_address("@example.com"));
        assert!(!is_valid_address("guest@localhost"));
        assert!(!is_valid_address(""));
    }

    #[test]
    fn an_accepted_send_is_read_with_its_contact() {
        let answer = json!({ "success": true, "data": { "contact": "cnt_1", "event": "evt_1", "timestamp": "t" } });

        let sent = parse_send(200, &answer).unwrap();

        assert_eq!(sent.contact.as_deref(), Some("cnt_1"));
        assert_eq!(sent.event.as_deref(), Some("evt_1"));
    }

    #[test]
    fn a_false_success_or_a_non_2xx_is_a_refusal_with_a_truncated_message() {
        let refused = json!({ "success": false, "error": { "message": "x".repeat(900) } });

        match parse_send(422, &refused) {
            Err(PlunkError::Rejected { status, message }) => {
                assert_eq!(status, 422);
                assert_eq!(message.chars().count(), 200);
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
        assert!(matches!(
            parse_send(500, &json!({ "success": true, "data": {} })),
            Err(PlunkError::Rejected { status: 500, .. })
        ));
    }

    #[test]
    fn invalid_input_is_refused_before_any_call() {
        assert!(validate(&email("guest@example.com", "<p>hi</p>")).is_ok());
        assert!(validate(&email("not-an-address", "<p>hi</p>")).is_err());
        assert!(validate(&email("guest@example.com", "")).is_err());
        let two_lines = Email {
            subject: "Hello\nthere",
            ..email("guest@example.com", "<p>hi</p>")
        };
        assert!(validate(&two_lines).is_err());
        let long_name = Email {
            from_name: &"n".repeat(101),
            ..email("guest@example.com", "<p>hi</p>")
        };
        assert!(validate(&long_name).is_err());
    }

    #[tokio::test]
    async fn a_send_posts_the_contract_payload_with_the_bearer_secret() {
        let stand_in = StandIn::serve(
            200,
            r#"{"success":true,"data":{"contact":"cnt_1","event":"evt_1"}}"#,
        )
        .await;
        let client = PlunkClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let sent = client
            .send(email("guest@example.com", "<p>Your code is 102028.</p>"))
            .await
            .unwrap();

        assert_eq!(sent.event.as_deref(), Some("evt_1"));
        let requests = stand_in.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].head.lines().next(),
            Some("POST /v1/send HTTP/1.1")
        );
        assert_eq!(
            requests[0].header("authorization").as_deref(),
            Some(format!("Bearer {SECRET}").as_str())
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["to"], "guest@example.com");
        assert_eq!(body["from"], FROM);
        assert_eq!(body["name"], "Ebaar Homes");
        assert_eq!(body["subject"], "Your Ebaar Homes code");
        assert_eq!(body["body"], "<p>Your code is 102028.</p>");
    }

    #[tokio::test]
    async fn a_refusal_carries_plunks_message_and_never_the_secret_or_body() {
        let stand_in = StandIn::serve(
            422,
            r#"{"success":false,"error":{"code":"BAD","message":"sender not verified"}}"#,
        )
        .await;
        let client = PlunkClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let error = client
            .send(email("guest@example.com", "<p>secret body text</p>"))
            .await
            .unwrap_err();

        let shown = error.to_string();
        assert!(shown.contains("sender not verified"), "{shown}");
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(!shown.contains("secret body text"), "{shown}");
    }

    #[tokio::test]
    async fn invalid_input_makes_no_request() {
        let stand_in = StandIn::serve(200, r#"{"success":true,"data":{}}"#).await;
        let client = PlunkClient::with_base_url(SECRET, &stand_in.base_url).unwrap();

        let result = client.send(email("bad address", "<p>x</p>")).await;

        assert!(matches!(result, Err(PlunkError::Invalid(_))));
        assert!(stand_in.requests().is_empty());
    }

    #[tokio::test]
    async fn a_server_that_never_answers_times_out_as_transport() {
        let stand_in = StandIn::silent().await;
        let client =
            PlunkClient::with_timeout(SECRET, &stand_in.base_url, Duration::from_millis(200))
                .unwrap();

        let result = client.send(email("guest@example.com", "<p>x</p>")).await;

        assert!(matches!(result, Err(PlunkError::Transport)));
    }
}
