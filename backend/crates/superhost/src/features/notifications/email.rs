use std::future::Future;
use std::sync::{Mutex, PoisonError};

use superhost_connectors::plunk::{Email, PlunkClient, PlunkError};

use super::sent::{SendError, SentMessage};
use crate::enums::{NotificationStatus, Provider};
use crate::features::integrations::{ProviderEndpoints, Resolved};

pub const DEFAULT_FROM_NAME: &str = "Ebaar Homes";

#[derive(Debug, Clone, Copy)]
pub struct EmailMessage<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: &'a str,
}

pub trait EmailSender {
    fn send(
        &self,
        message: &EmailMessage<'_>,
    ) -> impl Future<Output = Result<SentMessage, SendError>> + Send;
}

pub struct PlunkEmail {
    client: PlunkClient,
    from: String,
    from_name: String,
}

impl PlunkEmail {
    #[must_use]
    pub fn new(client: PlunkClient, from: &str, from_name: &str) -> Self {
        Self {
            client,
            from: from.to_owned(),
            from_name: from_name.to_owned(),
        }
    }
}

impl EmailSender for PlunkEmail {
    async fn send(&self, message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        let sent = self
            .client
            .send(Email {
                to: message.to,
                from: &self.from,
                from_name: &self.from_name,
                subject: message.subject,
                html: message.html,
            })
            .await
            .map_err(|err| plunk_error(&err))?;
        Ok(SentMessage::accepted(
            Provider::Plunk,
            sent.event.or(sent.contact),
            NotificationStatus::Sent,
        ))
    }
}

#[must_use]
pub fn plunk_error(err: &PlunkError) -> SendError {
    match err {
        PlunkError::MissingSecret => {
            SendError::definite("plunk", "missing_secret", err.to_string())
        }
        PlunkError::Invalid(_) => SendError::definite("plunk", "invalid", err.to_string()),
        PlunkError::Rejected { status, .. }
            if matches!(*status, 400 | 401 | 402 | 403 | 409 | 429) =>
        {
            SendError::definite("plunk", "rejected", err.to_string())
        }
        PlunkError::Rejected { .. } | PlunkError::Transport | PlunkError::Malformed => {
            SendError::ambiguous("plunk", err.to_string())
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LogEmail {
    pub development: bool,
}

impl EmailSender for LogEmail {
    async fn send(&self, _message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        Ok(SentMessage::log(self.development))
    }
}

pub enum EmailTransport {
    Plunk(PlunkEmail),
    Log(LogEmail),
}

impl EmailSender for EmailTransport {
    async fn send(&self, message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        match self {
            Self::Plunk(sender) => sender.send(message).await,
            Self::Log(sender) => sender.send(message).await,
        }
    }
}

pub fn transport_for(
    resolved: &Resolved,
    endpoints: &ProviderEndpoints,
    development: bool,
) -> Result<EmailTransport, SendError> {
    match resolved {
        Resolved::Log(_) => Ok(EmailTransport::Log(LogEmail { development })),
        Resolved::Live(live) => {
            let key = live.api_key().ok_or_else(|| {
                SendError::definite("plunk", "missing_secret", "the Plunk key is missing")
            })?;
            let client = PlunkClient::with_base_url(key, &endpoints.plunk)
                .map_err(|err| SendError::definite("plunk", "invalid", err.to_string()))?;
            let from = live.config_str("fromEmail").ok_or_else(|| {
                SendError::definite("plunk", "invalid", "the Plunk sender address is missing")
            })?;
            let from_name = live.config_str("fromName").unwrap_or(DEFAULT_FROM_NAME);
            Ok(EmailTransport::Plunk(PlunkEmail::new(
                client, from, from_name,
            )))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedEmail {
    pub to: String,
    pub subject: String,
    pub html: String,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct RecordingEmail {
    sent: Mutex<Vec<RecordedEmail>>,
}

impl RecordingEmail {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn sent(&self) -> Vec<RecordedEmail> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl EmailSender for RecordingEmail {
    async fn send(&self, message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.push(RecordedEmail {
            to: message.to.to_owned(),
            subject: message.subject.to_owned(),
            html: message.html.to_owned(),
            text: message.text.to_owned(),
        });
        let id = format!("recorded-{}", sent.len());
        Ok(SentMessage::accepted(
            Provider::Plunk,
            Some(id),
            NotificationStatus::Sent,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::sent::Via;
    use super::*;

    #[tokio::test]
    async fn the_log_sender_sends_nothing_and_reports_its_status() {
        let message = EmailMessage {
            to: "guest@example.com",
            subject: "s",
            html: "<p>x</p>",
            text: "x",
        };

        let dev = LogEmail { development: true }.send(&message).await.unwrap();
        let prod = LogEmail { development: false }
            .send(&message)
            .await
            .unwrap();

        assert_eq!(dev.status, NotificationStatus::Logged);
        assert_eq!(prod.status, NotificationStatus::Skipped);
        assert_eq!(prod.via, Via::Log);
    }

    #[tokio::test]
    async fn the_recorder_keeps_every_message_in_order() {
        let recorder = RecordingEmail::new();
        let message = EmailMessage {
            to: "a@example.com",
            subject: "one",
            html: "<p>1</p>",
            text: "1",
        };

        let first = recorder.send(&message).await.unwrap();
        recorder
            .send(&EmailMessage {
                subject: "two",
                ..message
            })
            .await
            .unwrap();

        assert_eq!(first.provider_message_id.as_deref(), Some("recorded-1"));
        let kept = recorder.sent();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[1].subject, "two");
    }
}
