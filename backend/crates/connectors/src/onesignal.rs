// The App API key arrives already decrypted from the registry and is never logged, printed or
// returned.

use std::fmt;
use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderValue};
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use thiserror::Error;

use crate::plunk::is_valid_address;
use crate::sanitise_provider_text;

pub const DEFAULT_BASE_URL: &str = "https://api.onesignal.com";
pub const TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_DETAIL_CHARS: usize = 200;
pub const MAX_SUBSCRIPTIONS: usize = 20;

const MAX_SUBJECT_CHARS: usize = 200;
const MAX_HTML_BYTES: usize = 100_000;
const MAX_FROM_NAME_CHARS: usize = 100;
const MAX_NAME_CHARS: usize = 128;
const MAX_SMS_CHARS: usize = 1_600;
const MAX_HEADING_CHARS: usize = 60;
const MAX_CONTENT_CHARS: usize = 140;
const MAX_URL_BYTES: usize = 2_048;

#[derive(Debug, Error)]
pub enum OneSignalError {
    #[error("onesignal.invalid")]
    Invalid(&'static str),
    #[error("onesignal.not_subscribed")]
    NotSubscribed,
    #[error("onesignal.bad_request")]
    BadRequest(String),
    #[error("onesignal.unauthorized")]
    Unauthorized(String),
    #[error("onesignal.rate_limited")]
    RateLimited(String),
    #[error("onesignal.server")]
    Server(String),
    #[error("onesignal.timeout")]
    Timeout,
    #[error("onesignal.network")]
    Network,
}

impl OneSignalError {
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::NotSubscribed => "not_subscribed",
            Self::BadRequest(_) => "bad_request",
            Self::Unauthorized(_) => "unauthorized",
            Self::RateLimited(_) => "rate_limited",
            Self::Server(_) => "server",
            Self::Timeout => "timeout",
            Self::Network => "network",
        }
    }

    #[must_use]
    pub fn is_definite(&self) -> bool {
        matches!(
            self,
            Self::Invalid(_)
                | Self::NotSubscribed
                | Self::BadRequest(_)
                | Self::Unauthorized(_)
                | Self::RateLimited(_)
        )
    }

    #[must_use]
    pub fn stored_text(&self) -> String {
        let detail = match self {
            Self::Invalid(reason) => *reason,
            Self::BadRequest(detail)
            | Self::Unauthorized(detail)
            | Self::RateLimited(detail)
            | Self::Server(detail) => detail.as_str(),
            Self::NotSubscribed | Self::Timeout | Self::Network => "",
        };
        if detail.is_empty() {
            format!("onesignal.{}", self.kind())
        } else {
            format!("onesignal.{}: {detail}", self.kind())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    pub id: String,
}

#[derive(Clone, Copy)]
pub struct EmailSend<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub from_name: &'a str,
    pub from_address: &'a str,
    pub reply_to: Option<&'a str>,
    pub include_unsubscribed: bool,
    pub idempotency_key: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Copy)]
pub struct SmsSend<'a> {
    pub to_e164: &'a str,
    pub text: &'a str,
    pub sms_from: &'a str,
    pub idempotency_key: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Copy)]
pub struct PushSend<'a> {
    pub subscription_ids: &'a [String],
    pub heading: &'a str,
    pub content: &'a str,
    pub url: &'a str,
    pub idempotency_key: &'a str,
    pub name: &'a str,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SmsCounts {
    pub provider_successful: u64,
    pub sms_delivered: u64,
    pub rcs_delivered: u64,
    pub failed: u64,
    pub errored: u64,
    pub provider_failed: u64,
    pub provider_errored: u64,
    pub provider_undelivered: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageReport {
    pub sms: Option<SmsCounts>,
}

#[derive(Clone)]
pub struct OneSignalClient {
    http: Client,
    base_url: String,
    authorization: HeaderValue,
}

impl fmt::Debug for OneSignalClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OneSignalClient")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl OneSignalClient {
    pub fn new(api_key: &str) -> Result<Self, OneSignalError> {
        Self::with_base_url(api_key, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(api_key: &str, base_url: &str) -> Result<Self, OneSignalError> {
        Self::with_timeout(api_key, base_url, TIMEOUT)
    }

    pub fn with_timeout(
        api_key: &str,
        base_url: &str,
        timeout: Duration,
    ) -> Result<Self, OneSignalError> {
        let key = api_key.trim();
        check(!key.is_empty(), "the App API key is missing")?;
        let mut authorization = HeaderValue::from_str(&format!("Key {key}"))
            .map_err(|_| OneSignalError::Invalid("the App API key is not a header value"))?;
        authorization.set_sensitive(true);
        let http = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|_| OneSignalError::Network)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            authorization,
        })
    }

    pub async fn send_email(
        &self,
        app_id: &str,
        email: EmailSend<'_>,
    ) -> Result<Accepted, OneSignalError> {
        check_app_id(app_id)?;
        check_email(&email)?;
        let mut body = json!({
            "app_id": app_id,
            "email_to": [email.to],
            "email_subject": email.subject,
            "email_body": email.html,
            "email_from_name": email.from_name,
            "email_from_address": email.from_address,
            "include_unsubscribed": email.include_unsubscribed,
            "disable_email_click_tracking": true,
            "idempotency_key": email.idempotency_key,
            "name": email.name,
        });
        if let (Some(reply_to), Some(object)) = (email.reply_to, body.as_object_mut()) {
            object.insert("email_reply_to_address".to_owned(), json!(reply_to));
        }
        self.post_notification("email", body).await
    }

    pub async fn send_sms(
        &self,
        app_id: &str,
        sms: SmsSend<'_>,
    ) -> Result<Accepted, OneSignalError> {
        check_app_id(app_id)?;
        check(is_e164(sms.to_e164), "the number is not in E.164 form")?;
        check(
            bounded(sms.text, MAX_SMS_CHARS),
            "the text must be 1 to 1600 characters",
        )?;
        check(
            is_sms_sender(sms.sms_from),
            "the SMS sender is not a messaging service or E.164 number",
        )?;
        check_idempotency(sms.idempotency_key)?;
        check_name(sms.name)?;
        let body = json!({
            "app_id": app_id,
            "include_phone_numbers": [sms.to_e164],
            "contents": { "en": sms.text },
            "sms_from": sms.sms_from,
            "idempotency_key": sms.idempotency_key,
            "name": sms.name,
        });
        self.post_notification("sms", body).await
    }

    pub async fn send_push(
        &self,
        app_id: &str,
        push: PushSend<'_>,
    ) -> Result<Accepted, OneSignalError> {
        check_app_id(app_id)?;
        check(
            (1..=MAX_SUBSCRIPTIONS).contains(&push.subscription_ids.len())
                && push.subscription_ids.iter().all(|id| is_uuid(id)),
            "the subscription ids must be 1 to 20 uuids",
        )?;
        check(
            bounded(push.heading, MAX_HEADING_CHARS),
            "the heading must be 1 to 60 characters",
        )?;
        check(
            bounded(push.content, MAX_CONTENT_CHARS),
            "the content must be 1 to 140 characters",
        )?;
        check(is_https_url(push.url), "the link must be an https URL")?;
        check_idempotency(push.idempotency_key)?;
        check_name(push.name)?;
        let body = json!({
            "app_id": app_id,
            "include_subscription_ids": push.subscription_ids,
            "headings": { "en": push.heading },
            "contents": { "en": push.content },
            "url": push.url,
            "idempotency_key": push.idempotency_key,
            "name": push.name,
        });
        self.post_notification("push", body).await
    }

    pub async fn view_message(
        &self,
        app_id: &str,
        message_id: &str,
    ) -> Result<MessageReport, OneSignalError> {
        check_app_id(app_id)?;
        check(is_message_id(message_id), "the message id is not usable")?;
        let response = self
            .http
            .get(format!(
                "{}/notifications/{message_id}?app_id={app_id}",
                self.base_url
            ))
            .header(AUTHORIZATION, self.authorization.clone())
            .header(ACCEPT, "application/json")
            .send()
            .await
            .map_err(|error| transport(&error))?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|error| transport(&error))?;
        if status != 200 {
            return Err(refusal(status, &text));
        }
        let answer: Value =
            serde_json::from_str(&text).map_err(|_| OneSignalError::Server(String::new()))?;
        Ok(report(&answer))
    }

    async fn post_notification(
        &self,
        channel: &str,
        body: Value,
    ) -> Result<Accepted, OneSignalError> {
        let response = self
            .http
            .post(format!("{}/notifications?c={channel}", self.base_url))
            .header(AUTHORIZATION, self.authorization.clone())
            .header(ACCEPT, "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|error| transport(&error))?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|error| transport(&error))?;
        accepted(status, &text)
    }
}

fn accepted(status: u16, text: &str) -> Result<Accepted, OneSignalError> {
    if status != 200 {
        return Err(refusal(status, text));
    }
    let answer: Value =
        serde_json::from_str(text).map_err(|_| OneSignalError::Server(String::new()))?;
    match answer.get("id").and_then(Value::as_str).map(str::trim) {
        Some(id) if !id.is_empty() => Ok(Accepted { id: id.to_owned() }),
        _ => Err(OneSignalError::NotSubscribed),
    }
}

fn refusal(status: u16, text: &str) -> OneSignalError {
    let detail = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|answer| {
            answer
                .get("errors")?
                .as_array()?
                .first()?
                .as_str()
                .map(|first| sanitise_provider_text(first, MAX_DETAIL_CHARS))
        })
        .unwrap_or_default();
    match status {
        400 => OneSignalError::BadRequest(detail),
        401 | 403 => OneSignalError::Unauthorized(detail),
        429 => OneSignalError::RateLimited(detail),
        // 5xx and every status the contract does not name: the outcome is unknown.
        _ => OneSignalError::Server(detail),
    }
}

fn report(answer: &Value) -> MessageReport {
    let sms = answer
        .pointer("/platform_delivery_stats/sms")
        .filter(|sms| sms.is_object())
        .map(|sms| SmsCounts {
            provider_successful: count(sms, "provider_successful"),
            sms_delivered: count(sms, "sms_delivered"),
            rcs_delivered: count(sms, "rcs_delivered"),
            failed: count(sms, "failed"),
            errored: count(sms, "errored"),
            provider_failed: count(sms, "provider_failed"),
            provider_errored: count(sms, "provider_errored"),
            provider_undelivered: count(sms, "provider_undelivered"),
        });
    MessageReport { sms }
}

fn count(object: &Value, key: &str) -> u64 {
    object
        .get(key)
        .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()))
        .unwrap_or(0)
}

fn transport(error: &reqwest::Error) -> OneSignalError {
    if error.is_timeout() {
        OneSignalError::Timeout
    } else {
        OneSignalError::Network
    }
}

fn check(ok: bool, reason: &'static str) -> Result<(), OneSignalError> {
    if ok {
        Ok(())
    } else {
        Err(OneSignalError::Invalid(reason))
    }
}

fn check_email(email: &EmailSend<'_>) -> Result<(), OneSignalError> {
    check(
        is_plain_address(email.to),
        "the recipient is not an email address",
    )?;
    check(
        bounded(email.subject, MAX_SUBJECT_CHARS),
        "the subject must be 1 to 200 characters",
    )?;
    check(
        !email.html.trim().is_empty() && email.html.len() <= MAX_HTML_BYTES,
        "the body must be 1 to 100000 bytes",
    )?;
    check(
        bounded(email.from_name, MAX_FROM_NAME_CHARS),
        "the sender name must be 1 to 100 characters",
    )?;
    check(
        is_plain_address(email.from_address),
        "the sender address is not an email address",
    )?;
    if let Some(reply_to) = email.reply_to {
        check(
            is_plain_address(reply_to),
            "the reply-to address is not an email address",
        )?;
    }
    check_idempotency(email.idempotency_key)?;
    check_name(email.name)
}

fn check_app_id(app_id: &str) -> Result<(), OneSignalError> {
    check(is_uuid(app_id), "the app id is not a uuid")
}

fn check_idempotency(key: &str) -> Result<(), OneSignalError> {
    check(is_uuid(key), "the idempotency key is not a uuid")
}

fn check_name(name: &str) -> Result<(), OneSignalError> {
    check(
        bounded(name, MAX_NAME_CHARS),
        "the template name must be 1 to 128 characters",
    )
}

fn bounded(text: &str, max_chars: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max_chars
}

fn is_plain_address(address: &str) -> bool {
    address == address.trim() && is_valid_address(address)
}

fn is_e164(number: &str) -> bool {
    number.strip_prefix('+').is_some_and(|digits| {
        (7..=15).contains(&digits.len())
            && !digits.starts_with('0')
            && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn is_sms_sender(from: &str) -> bool {
    is_e164(from)
        || from.strip_prefix("MG").is_some_and(|rest| {
            rest.len() == 32
                && rest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

fn is_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn is_message_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn is_https_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > "https://".len()
        && url.len() <= MAX_URL_BYTES
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::stand_in::StandIn;

    const KEY: &str = "os_v2_app_example_key_0000000000";
    const APP: &str = "11111111-2222-4333-8444-555555555555";
    const SUB: &str = "66666666-7777-4888-8999-aaaaaaaaaaaa";
    const IDEM: &str = "a1b2c3d4-e5f6-4789-8abc-def012345678";
    const MSG: &str = "9f8e7d6c-5b4a-4382-8170-605f4e3d2c1b";
    const PHONE: &str = "+233241234567";
    const EMAIL: &str = "guest@example.com";
    const SMS_FROM: &str = "MG0123456789abcdef0123456789abcdef";

    fn email() -> EmailSend<'static> {
        EmailSend {
            to: EMAIL,
            subject: "Your booking",
            html: "<p>Hi</p>",
            from_name: "Ebaar Homes",
            from_address: "bookings@ebaarhomes.com",
            reply_to: None,
            include_unsubscribed: false,
            idempotency_key: IDEM,
            name: "booking_confirmed",
        }
    }

    fn sms() -> SmsSend<'static> {
        SmsSend {
            to_e164: PHONE,
            text: "Your Ebaar Homes code is 102028.",
            sms_from: SMS_FROM,
            idempotency_key: IDEM,
            name: "otp_sms",
        }
    }

    fn subs() -> Vec<String> {
        vec![SUB.to_owned()]
    }

    fn client(base_url: &str) -> OneSignalClient {
        OneSignalClient::with_base_url(KEY, base_url).unwrap()
    }

    #[test]
    fn a_blank_key_is_refused_and_debug_hides_the_key() {
        assert!(matches!(
            OneSignalClient::new("  "),
            Err(OneSignalError::Invalid(_))
        ));
        assert!(matches!(
            OneSignalClient::new("bad\nkey"),
            Err(OneSignalError::Invalid(_))
        ));
        let shown = format!("{:?}", client("http://127.0.0.1:9"));
        assert!(!shown.contains(KEY), "{shown}");
    }

    #[test]
    fn kinds_and_definiteness_match_the_contract() {
        let definite = [
            OneSignalError::Invalid("x"),
            OneSignalError::NotSubscribed,
            OneSignalError::BadRequest(String::new()),
            OneSignalError::Unauthorized(String::new()),
            OneSignalError::RateLimited(String::new()),
        ];
        let ambiguous = [
            OneSignalError::Server(String::new()),
            OneSignalError::Timeout,
            OneSignalError::Network,
        ];
        assert!(definite.iter().all(OneSignalError::is_definite));
        assert!(ambiguous.iter().all(|error| !error.is_definite()));
        assert_eq!(OneSignalError::NotSubscribed.kind(), "not_subscribed");
        assert_eq!(OneSignalError::Timeout.stored_text(), "onesignal.timeout");
    }

    #[tokio::test]
    async fn invalid_input_makes_no_request() {
        let stand_in = StandIn::serve(200, r#"{"id":"n-1"}"#).await;
        let client = client(&stand_in.base_url);
        let many: Vec<String> = (0..21).map(|_| SUB.to_owned()).collect();
        let bad_html = EmailSend {
            html: "   ",
            ..email()
        };
        let bad_reply = EmailSend {
            reply_to: Some("not-an-address"),
            ..email()
        };
        let bad_sms_from = SmsSend {
            sms_from: "EbaarHomes",
            ..sms()
        };
        let bad_text = SmsSend {
            text: "  ",
            ..sms()
        };
        let http_link = PushSend {
            subscription_ids: &subs(),
            heading: "Hi",
            content: "Body",
            url: "http://ebaarhomes.com/x",
            idempotency_key: IDEM,
            name: "push",
        };
        let no_subs = PushSend {
            subscription_ids: &[],
            heading: "Hi",
            content: "Body",
            url: "https://ebaarhomes.com/x",
            idempotency_key: IDEM,
            name: "push",
        };
        let too_many = PushSend {
            subscription_ids: &many,
            heading: "Hi",
            content: "Body",
            url: "https://ebaarhomes.com/x",
            idempotency_key: IDEM,
            name: "push",
        };

        let results = [
            client.send_email("app", email()).await.err(),
            client
                .send_email(
                    APP,
                    EmailSend {
                        to: "bad",
                        ..email()
                    },
                )
                .await
                .err(),
            client
                .send_email(
                    APP,
                    EmailSend {
                        subject: "",
                        ..email()
                    },
                )
                .await
                .err(),
            client.send_email(APP, bad_html).await.err(),
            client.send_email(APP, bad_reply).await.err(),
            client
                .send_email(
                    APP,
                    EmailSend {
                        idempotency_key: "k",
                        ..email()
                    },
                )
                .await
                .err(),
            client
                .send_sms(
                    APP,
                    SmsSend {
                        to_e164: "0241234567",
                        ..sms()
                    },
                )
                .await
                .err(),
            client.send_sms(APP, bad_sms_from).await.err(),
            client.send_sms(APP, bad_text).await.err(),
            client.send_push(APP, no_subs).await.err(),
            client.send_push(APP, too_many).await.err(),
            client.send_push(APP, http_link).await.err(),
            client.view_message(APP, "../secret").await.err(),
        ];

        for result in results {
            assert!(
                matches!(result, Some(OneSignalError::Invalid(_))),
                "expected an invalid input, got {result:?}"
            );
        }
        assert!(stand_in.requests().is_empty());
    }

    #[tokio::test]
    async fn an_email_posts_the_contract_payload_with_key_and_no_click_tracking() {
        let stand_in = StandIn::serve(200, r#"{"id":"n-1"}"#).await;
        let client = client(&stand_in.base_url);

        let accepted = client.send_email(APP, email()).await.unwrap();

        assert_eq!(accepted.id, "n-1");
        let requests = stand_in.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].head.lines().next(),
            Some("POST /notifications?c=email HTTP/1.1")
        );
        assert_eq!(
            requests[0].header("authorization").as_deref(),
            Some(format!("Key {KEY}").as_str())
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["app_id"], APP);
        assert_eq!(body["email_to"], json!([EMAIL]));
        assert_eq!(body["email_subject"], "Your booking");
        assert_eq!(body["email_body"], "<p>Hi</p>");
        assert_eq!(body["email_from_name"], "Ebaar Homes");
        assert_eq!(body["email_from_address"], "bookings@ebaarhomes.com");
        assert_eq!(body["include_unsubscribed"], false);
        assert_eq!(body["disable_email_click_tracking"], true);
        assert_eq!(body["idempotency_key"], IDEM);
        assert_eq!(body["name"], "booking_confirmed");
        assert!(body.get("email_reply_to_address").is_none());
        assert!(body.get("track_link").is_none());
    }

    #[tokio::test]
    async fn a_reply_to_address_is_sent_when_given() {
        let stand_in = StandIn::serve(200, r#"{"id":"n-1"}"#).await;
        let client = client(&stand_in.base_url);

        client
            .send_email(
                APP,
                EmailSend {
                    reply_to: Some("help@ebaarhomes.com"),
                    ..email()
                },
            )
            .await
            .unwrap();

        let body: Value = serde_json::from_str(&stand_in.requests()[0].body).unwrap();
        assert_eq!(body["email_reply_to_address"], "help@ebaarhomes.com");
    }

    #[tokio::test]
    async fn an_sms_posts_one_recipient_with_no_track_link() {
        let stand_in = StandIn::serve(200, r#"{"id":"n-2"}"#).await;
        let client = client(&stand_in.base_url);

        let accepted = client.send_sms(APP, sms()).await.unwrap();

        assert_eq!(accepted.id, "n-2");
        let requests = stand_in.requests();
        assert_eq!(
            requests[0].head.lines().next(),
            Some("POST /notifications?c=sms HTTP/1.1")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["app_id"], APP);
        assert_eq!(body["include_phone_numbers"], json!([PHONE]));
        assert_eq!(body["contents"]["en"], "Your Ebaar Homes code is 102028.");
        assert_eq!(body["sms_from"], SMS_FROM);
        assert_eq!(body["idempotency_key"], IDEM);
        assert!(body.get("track_link").is_none());
        assert!(body.get("media").is_none());
    }

    #[tokio::test]
    async fn a_push_posts_its_subscriptions_headings_and_link() {
        let stand_in = StandIn::serve(200, r#"{"id":"n-3"}"#).await;
        let client = client(&stand_in.base_url);

        client
            .send_push(
                APP,
                PushSend {
                    subscription_ids: &subs(),
                    heading: "Your booking",
                    content: "It is confirmed.",
                    url: "https://ebaarhomes.com/account/bookings",
                    idempotency_key: IDEM,
                    name: "booking_confirmed",
                },
            )
            .await
            .unwrap();

        let requests = stand_in.requests();
        assert_eq!(
            requests[0].head.lines().next(),
            Some("POST /notifications?c=push HTTP/1.1")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["include_subscription_ids"], json!([SUB]));
        assert_eq!(body["headings"]["en"], "Your booking");
        assert_eq!(body["contents"]["en"], "It is confirmed.");
        assert_eq!(body["url"], "https://ebaarhomes.com/account/bookings");
    }

    #[tokio::test]
    async fn a_200_with_an_empty_or_missing_id_is_not_subscribed_and_definite() {
        for body in [r#"{"id":""}"#, "{}"] {
            let stand_in = StandIn::serve(200, body).await;
            let error = client(&stand_in.base_url)
                .send_email(APP, email())
                .await
                .unwrap_err();

            assert!(matches!(error, OneSignalError::NotSubscribed), "{error:?}");
            assert!(error.is_definite());
            assert_eq!(error.stored_text(), "onesignal.not_subscribed");
        }
    }

    #[tokio::test]
    async fn a_200_that_is_not_json_is_ambiguous_so_no_fallback_follows() {
        let stand_in = StandIn::serve(200, "not json").await;

        let error = client(&stand_in.base_url)
            .send_sms(APP, sms())
            .await
            .unwrap_err();

        assert!(matches!(error, OneSignalError::Server(_)), "{error:?}");
        assert!(!error.is_definite());
    }

    #[tokio::test]
    async fn refusals_map_to_the_contract_kinds_and_definiteness() {
        let cases = [
            (400, "bad_request", true),
            (401, "unauthorized", true),
            (403, "unauthorized", true),
            (429, "rate_limited", true),
            (500, "server", false),
            (503, "server", false),
            // Not named by the contract: ambiguous, so nothing falls back.
            (404, "server", false),
            (302, "server", false),
        ];
        for (status, kind, definite) in cases {
            let stand_in = StandIn::serve(status, r#"{"errors":["nope"]}"#).await;

            let error = client(&stand_in.base_url)
                .send_email(APP, email())
                .await
                .unwrap_err();

            assert_eq!(error.kind(), kind, "status {status}");
            assert_eq!(error.is_definite(), definite, "status {status}");
        }
    }

    #[tokio::test]
    async fn a_refusal_text_never_holds_the_key_the_recipient_or_the_body() {
        let stand_in = StandIn::serve(
            400,
            r#"{"errors":["Invalid recipient +233241234567 guest@example.com 5551234567"]}"#,
        )
        .await;

        let error = client(&stand_in.base_url)
            .send_sms(APP, sms())
            .await
            .unwrap_err();

        let shown = format!("{error} {error:?} {}", error.stored_text());
        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains(PHONE), "{shown}");
        assert!(!shown.contains(EMAIL), "{shown}");
        assert!(!shown.contains("5551234567"), "{shown}");
        assert!(
            !shown.contains("\"errors\""),
            "the raw body leaked: {shown}"
        );
        assert!(error.stored_text().starts_with("onesignal.bad_request: "));
        assert!(error.stored_text().contains("[redacted]"));
    }

    #[tokio::test]
    async fn a_500_with_a_body_holds_no_body_text() {
        let stand_in = StandIn::serve(500, r#"{"errors":["internal Idempotency failure"]}"#).await;

        let error = client(&stand_in.base_url)
            .send_push(
                APP,
                PushSend {
                    subscription_ids: &subs(),
                    heading: "Hi",
                    content: "Body",
                    url: "https://ebaarhomes.com/x",
                    idempotency_key: IDEM,
                    name: "push",
                },
            )
            .await
            .unwrap_err();

        assert!(matches!(error, OneSignalError::Server(_)));
        assert!(!error.is_definite());
        assert_eq!(error.to_string(), "onesignal.server");
    }

    #[tokio::test]
    async fn a_timeout_is_an_ambiguous_timeout() {
        let stand_in = StandIn::silent().await;
        let client =
            OneSignalClient::with_timeout(KEY, &stand_in.base_url, Duration::from_millis(200))
                .unwrap();

        let error = client.send_sms(APP, sms()).await.unwrap_err();

        assert!(matches!(error, OneSignalError::Timeout), "{error:?}");
        assert!(!error.is_definite());
    }

    #[tokio::test]
    async fn a_refused_connection_is_an_ambiguous_network_error() {
        // Port 1 is not served by anything in the test environment.
        let error = client("http://127.0.0.1:1")
            .send_email(APP, email())
            .await
            .unwrap_err();

        assert!(matches!(error, OneSignalError::Network), "{error:?}");
        assert!(!error.is_definite());
    }

    #[tokio::test]
    async fn a_view_reads_each_count_and_missing_counts_are_zero() {
        let stand_in = StandIn::serve(
            200,
            r#"{"id":"9f8e7d6c-5b4a-4382-8170-605f4e3d2c1b","platform_delivery_stats":{"sms":{"sms_delivered":1,"rcs_delivered":"0","provider_undelivered":2}}}"#,
        )
        .await;

        let report = client(&stand_in.base_url)
            .view_message(APP, MSG)
            .await
            .unwrap();

        assert_eq!(
            report.sms,
            Some(SmsCounts {
                sms_delivered: 1,
                provider_undelivered: 2,
                ..SmsCounts::default()
            })
        );
        let requests = stand_in.requests();
        assert_eq!(
            requests[0].head.lines().next(),
            Some(format!("GET /notifications/{MSG}?app_id={APP} HTTP/1.1").as_str())
        );
        assert_eq!(
            requests[0].header("authorization").as_deref(),
            Some(format!("Key {KEY}").as_str())
        );
    }

    #[tokio::test]
    async fn a_view_without_sms_statistics_has_no_sms_report() {
        let stand_in =
            StandIn::serve(200, r#"{"id":"9f8e7d6c-5b4a-4382-8170-605f4e3d2c1b"}"#).await;

        let report = client(&stand_in.base_url)
            .view_message(APP, MSG)
            .await
            .unwrap();

        assert_eq!(report.sms, None);
    }

    #[tokio::test]
    async fn an_unknown_message_is_an_error_not_a_report() {
        let stand_in = StandIn::serve(404, r#"{"errors":["Notification not found"]}"#).await;

        let result = client(&stand_in.base_url).view_message(APP, MSG).await;

        let error = result.unwrap_err();
        assert!(!error.is_definite());
        assert!(matches!(error, OneSignalError::Server(_)));
    }
}
