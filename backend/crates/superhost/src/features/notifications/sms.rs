use std::future::Future;
use std::sync::{Mutex, PoisonError};

use superhost_connectors::appstract_sms::{
    AppstractSmsClient, SmsAccepted, SmsError, parse_cost_minor,
};

use super::sent::{SendError, SentMessage, SmsDetails};
use crate::enums::{NotificationStatus, Provider};
use crate::features::integrations::{ProviderEndpoints, Resolved};

#[derive(Debug, Clone, Copy)]
pub struct SmsMessage<'a> {
    pub to_e164: &'a str,
    pub text: &'a str,
    pub reference: &'a str,
    pub idempotency_key: &'a str,
}

pub trait SmsSender {
    fn send(
        &self,
        message: &SmsMessage<'_>,
        sender_id: &str,
    ) -> impl Future<Output = Result<SentMessage, SendError>> + Send;
}

pub struct AppstractSms {
    client: AppstractSmsClient,
}

impl AppstractSms {
    #[must_use]
    pub fn new(client: AppstractSmsClient) -> Self {
        Self { client }
    }
}

impl SmsSender for AppstractSms {
    async fn send(
        &self,
        message: &SmsMessage<'_>,
        sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        let accepted = self
            .client
            .send(
                message.to_e164,
                sender_id,
                message.text,
                message.reference,
                message.idempotency_key,
            )
            .await
            .map_err(|err| appstract_error(&err))?;
        let mut sent = SentMessage::accepted(
            Provider::AppstractSms,
            Some(accepted.id.clone()),
            NotificationStatus::Queued,
        );
        sent.test = accepted.test;
        sent.sms = sms_details(&accepted);
        Ok(sent)
    }
}

#[must_use]
pub fn appstract_error(err: &SmsError) -> SendError {
    let detail = err.stored_text();
    if !err.is_definite() {
        return SendError::ambiguous("appstract", detail);
    }
    let kind = match err {
        SmsError::Rejected { code, .. } => sanitise_code(code),
        SmsError::MissingSecret => "missing_secret".to_owned(),
        SmsError::MissingSender => "invalid_sender".to_owned(),
        _ => "invalid".to_owned(),
    };
    SendError::definite("appstract", &kind, detail)
}

fn sanitise_code(code: &str) -> String {
    let clean: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .map(|c| c.to_ascii_lowercase())
        .take(48)
        .collect();
    if clean.is_empty() {
        "unknown".to_owned()
    } else {
        clean
    }
}

fn sms_details(accepted: &SmsAccepted) -> SmsDetails {
    let (cost_minor, cost_currency) = match &accepted.cost {
        Some(cost)
            if cost.currency.len() == 3
                && cost.currency.bytes().all(|b| b.is_ascii_uppercase()) =>
        {
            match parse_cost_minor(&cost.amount) {
                Some(minor) => (Some(minor), Some(cost.currency.clone())),
                None => (None, None),
            }
        }
        _ => (None, None),
    };
    SmsDetails {
        segments: accepted
            .segments
            .and_then(|segments| i16::try_from(segments).ok())
            .filter(|segments| (0..=100).contains(segments)),
        encoding: match accepted.encoding.as_deref() {
            Some("GSM-7") => Some("GSM-7"),
            Some("UCS-2") => Some("UCS-2"),
            _ => None,
        },
        cost_minor,
        cost_currency,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LogSms {
    pub development: bool,
}

impl SmsSender for LogSms {
    async fn send(
        &self,
        _message: &SmsMessage<'_>,
        _sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        Ok(SentMessage::log(self.development))
    }
}

pub enum SmsTransport {
    AppstractSms(AppstractSms),
    Log(LogSms),
}

impl SmsSender for SmsTransport {
    async fn send(
        &self,
        message: &SmsMessage<'_>,
        sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        match self {
            Self::AppstractSms(sender) => sender.send(message, sender_id).await,
            Self::Log(sender) => sender.send(message, sender_id).await,
        }
    }
}

pub fn transport_for(
    resolved: &Resolved,
    endpoints: &ProviderEndpoints,
    development: bool,
) -> Result<(SmsTransport, Option<String>), SendError> {
    match resolved {
        Resolved::Log(_) => Ok((SmsTransport::Log(LogSms { development }), None)),
        Resolved::Live(live) => {
            let key = live.api_key().ok_or_else(|| {
                SendError::definite(
                    "appstract",
                    "missing_secret",
                    "the AppStract key is missing",
                )
            })?;
            let client = AppstractSmsClient::with_base_url(key, &endpoints.appstract_sms)
                .map_err(|err| SendError::definite("appstract", "invalid", err.to_string()))?;
            let sender = live.config_str("senderId").ok_or_else(|| {
                SendError::definite(
                    "appstract",
                    "invalid_sender",
                    "the AppStract sender ID is missing",
                )
            })?;
            Ok((
                SmsTransport::AppstractSms(AppstractSms::new(client)),
                Some(sender.to_owned()),
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedSms {
    pub to: String,
    pub text: String,
    pub reference: String,
}

#[derive(Debug, Default)]
pub struct RecordingSms {
    sent: Mutex<Vec<RecordedSms>>,
}

impl RecordingSms {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn sent(&self) -> Vec<RecordedSms> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl SmsSender for RecordingSms {
    async fn send(
        &self,
        message: &SmsMessage<'_>,
        _sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.push(RecordedSms {
            to: message.to_e164.to_owned(),
            text: message.text.to_owned(),
            reference: message.reference.to_owned(),
        });
        let mut answer = SentMessage::accepted(
            Provider::AppstractSms,
            Some(format!("recorded-{}", sent.len())),
            NotificationStatus::Queued,
        );
        answer.test = true;
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_log_sender_sends_nothing() {
        let message = SmsMessage {
            to_e164: "+233241234567",
            text: "x",
            reference: "otp-1",
            idempotency_key: "k",
        };

        let dev = LogSms { development: true }
            .send(&message, "EbaarHomes")
            .await
            .unwrap();
        let prod = LogSms { development: false }
            .send(&message, "EbaarHomes")
            .await
            .unwrap();

        assert_eq!(dev.status, NotificationStatus::Logged);
        assert_eq!(prod.status, NotificationStatus::Skipped);
    }

    #[tokio::test]
    async fn the_recorder_marks_its_messages_as_test_sends() {
        let recorder = RecordingSms::new();
        let message = SmsMessage {
            to_e164: "+233241234567",
            text: "hello",
            reference: "otp-2",
            idempotency_key: "k",
        };

        let sent = recorder.send(&message, "EbaarHomes").await.unwrap();

        assert!(sent.test);
        assert_eq!(recorder.sent()[0].reference, "otp-2");
    }
}
