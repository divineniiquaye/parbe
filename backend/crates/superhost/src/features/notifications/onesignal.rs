use superhost_connectors::onesignal::{
    EmailSend, OneSignalClient, OneSignalError, PushSend, SmsSend,
};

use super::email::{DEFAULT_FROM_NAME, EmailMessage, EmailSender};
use super::routing::Surface;
use super::sent::{SendError, SentMessage};
use super::sms::{SmsMessage, SmsSender};
use crate::enums::{NotificationStatus, Provider};
use crate::features::integrations::{LiveProvider, ProviderEndpoints, Resolved};

#[must_use]
pub fn include_unsubscribed(template: &str) -> bool {
    matches!(
        template,
        "otp_email"
            | "booking_requested_guest"
            | "booking_requested_staff"
            | "booking_confirmed"
            | "booking_declined"
            | "booking_cancelled"
            | "staff_invitation"
    )
}

#[must_use]
pub fn map_error(err: &OneSignalError) -> SendError {
    match err {
        OneSignalError::Invalid(_) => {
            SendError::definite("onesignal", "invalid", err.stored_text())
        }
        OneSignalError::NotSubscribed => {
            SendError::suppressed("onesignal", "not_subscribed", err.stored_text())
        }
        OneSignalError::BadRequest(_)
        | OneSignalError::Unauthorized(_)
        | OneSignalError::RateLimited(_) => {
            SendError::definite("onesignal", err.kind(), err.stored_text())
        }
        OneSignalError::Server(_) | OneSignalError::Timeout | OneSignalError::Network => {
            SendError::ambiguous("onesignal", err.stored_text())
        }
    }
}

pub struct OneSignalEmail {
    client: OneSignalClient,
    app_id: String,
    from: String,
    from_name: String,
    reply_to: Option<String>,
    include_unsubscribed: bool,
    idempotency_key: String,
    name: String,
}

impl EmailSender for OneSignalEmail {
    async fn send(&self, message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        let accepted = self
            .client
            .send_email(
                &self.app_id,
                EmailSend {
                    to: message.to,
                    subject: message.subject,
                    html: message.html,
                    from_name: &self.from_name,
                    from_address: &self.from,
                    reply_to: self.reply_to.as_deref(),
                    include_unsubscribed: self.include_unsubscribed,
                    idempotency_key: &self.idempotency_key,
                    name: &self.name,
                },
            )
            .await
            .map_err(|err| map_error(&err))?;
        Ok(SentMessage::accepted(
            Provider::Onesignal,
            Some(accepted.id),
            NotificationStatus::Sent,
        ))
    }
}

pub struct OneSignalSms {
    client: OneSignalClient,
    app_id: String,
    name: String,
}

impl SmsSender for OneSignalSms {
    async fn send(
        &self,
        message: &SmsMessage<'_>,
        sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        let accepted = self
            .client
            .send_sms(
                &self.app_id,
                SmsSend {
                    to_e164: message.to_e164,
                    text: message.text,
                    sms_from: sender_id,
                    idempotency_key: message.idempotency_key,
                    name: &self.name,
                },
            )
            .await
            .map_err(|err| map_error(&err))?;
        Ok(SentMessage::accepted(
            Provider::Onesignal,
            Some(accepted.id),
            NotificationStatus::Queued,
        ))
    }
}

fn live(resolved: &Resolved) -> Result<&LiveProvider, SendError> {
    match resolved {
        Resolved::Live(live) => Ok(live),
        Resolved::Log(_) => Err(SendError::definite(
            "onesignal",
            "not_live",
            "OneSignal is not live",
        )),
    }
}

fn client(
    live: &LiveProvider,
    endpoints: &ProviderEndpoints,
) -> Result<OneSignalClient, SendError> {
    let key = live.api_key().ok_or_else(|| {
        SendError::definite("onesignal", "invalid", "the OneSignal key is missing")
    })?;
    OneSignalClient::with_base_url(key, &endpoints.onesignal).map_err(|err| map_error(&err))
}

fn required<'a>(live: &'a LiveProvider, field: &str) -> Result<&'a str, SendError> {
    live.config_str(field).ok_or_else(|| {
        SendError::definite(
            "onesignal",
            "invalid",
            format!("the {field} setting is missing"),
        )
    })
}

pub fn email_for(
    resolved: &Resolved,
    endpoints: &ProviderEndpoints,
    template: &str,
    idempotency_key: &str,
) -> Result<OneSignalEmail, SendError> {
    let live = live(resolved)?;
    Ok(OneSignalEmail {
        client: client(live, endpoints)?,
        app_id: required(live, "appId")?.to_owned(),
        from: required(live, "emailFromAddress")?.to_owned(),
        from_name: live
            .config_str("emailFromName")
            .unwrap_or(DEFAULT_FROM_NAME)
            .to_owned(),
        reply_to: live.config_str("emailReplyTo").map(str::to_owned),
        include_unsubscribed: include_unsubscribed(template),
        idempotency_key: idempotency_key.to_owned(),
        name: template.to_owned(),
    })
}

pub fn sms_for(
    resolved: &Resolved,
    endpoints: &ProviderEndpoints,
    template: &str,
    code: bool,
) -> Result<(OneSignalSms, String), SendError> {
    let live = live(resolved)?;
    let sender = if code {
        live.config_str("smsFromOtp")
            .or_else(|| live.config_str("smsFrom"))
    } else {
        live.config_str("smsFrom")
    };
    let sender = sender.ok_or_else(|| {
        SendError::definite(
            "onesignal",
            "invalid",
            "the OneSignal SMS sender is missing",
        )
    })?;
    Ok((
        OneSignalSms {
            client: client(live, endpoints)?,
            app_id: required(live, "appId")?.to_owned(),
            name: template.to_owned(),
        },
        sender.to_owned(),
    ))
}

#[must_use]
pub fn map_push_error(err: &OneSignalError) -> SendError {
    match err {
        OneSignalError::NotSubscribed => {
            SendError::definite("onesignal", "not_subscribed", err.stored_text())
        }
        other => map_error(other),
    }
}

pub struct OneSignalPush {
    client: OneSignalClient,
    app_id: String,
}

impl OneSignalPush {
    pub async fn send(
        &self,
        subscriptions: &[String],
        heading: &str,
        content: &str,
        url: &str,
        idempotency_key: &str,
        name: &str,
    ) -> Result<SentMessage, SendError> {
        let accepted = self
            .client
            .send_push(
                &self.app_id,
                PushSend {
                    subscription_ids: subscriptions,
                    heading,
                    content,
                    url,
                    idempotency_key,
                    name,
                },
            )
            .await
            .map_err(|err| map_push_error(&err))?;
        Ok(SentMessage::accepted(
            Provider::Onesignal,
            Some(accepted.id),
            NotificationStatus::Sent,
        ))
    }
}

pub fn push_for(
    resolved: &Resolved,
    endpoints: &ProviderEndpoints,
    surface: Surface,
) -> Result<OneSignalPush, SendError> {
    let live = live(resolved)?;
    let (app_id, key) = match surface {
        Surface::Web => (required(live, "appId")?, live.api_key()),
        Surface::Admin => (required(live, "adminAppId")?, live.secret("adminApiKey")),
    };
    let key = key.ok_or_else(|| {
        SendError::definite("onesignal", "invalid", "the OneSignal push key is missing")
    })?;
    Ok(OneSignalPush {
        client: OneSignalClient::with_base_url(key, &endpoints.onesignal)
            .map_err(|err| map_error(&err))?,
        app_id: app_id.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use superhost_connectors::onesignal::OneSignalError;

    use super::*;
    use crate::features::notifications::sent::Class;

    #[test]
    fn only_definite_refusals_and_local_checks_may_fall_back() {
        let definite = [
            OneSignalError::Invalid("bad"),
            OneSignalError::BadRequest(String::new()),
            OneSignalError::Unauthorized(String::new()),
            OneSignalError::RateLimited(String::new()),
        ];
        for err in &definite {
            assert_eq!(map_error(err).class(), Class::Definite, "{err}");
        }
        for err in [
            OneSignalError::Server(String::new()),
            OneSignalError::Timeout,
            OneSignalError::Network,
        ] {
            let mapped = map_error(&err);
            assert_eq!(mapped.class(), Class::Ambiguous);
            assert_eq!(mapped.code(), "onesignal.ambiguous");
        }
    }

    #[test]
    fn an_empty_id_is_a_suppression_not_a_refusal() {
        let mapped = map_error(&OneSignalError::NotSubscribed);
        assert_eq!(mapped.class(), Class::Suppressed);
        assert_eq!(mapped.code(), "onesignal.not_subscribed");
    }

    #[test]
    fn a_timeout_and_a_dropped_connection_are_both_ambiguous_with_their_own_text() {
        let timeout = map_error(&OneSignalError::Timeout);
        let reset = map_error(&OneSignalError::Network);
        assert_eq!(timeout.class(), Class::Ambiguous);
        assert_eq!(reset.class(), Class::Ambiguous);
        assert_eq!(timeout.code(), "onesignal.ambiguous");
        assert_eq!(reset.code(), "onesignal.ambiguous");
        assert_eq!(timeout.for_log(), "onesignal.timeout");
        assert_eq!(reset.for_log(), "onesignal.network");
    }

    #[test]
    fn the_unsubscribed_rule_matches_the_contract_lists() {
        for template in [
            "otp_email",
            "booking_requested_guest",
            "booking_requested_staff",
            "booking_confirmed",
            "booking_declined",
            "booking_cancelled",
            "staff_invitation",
        ] {
            assert!(include_unsubscribed(template), "{template}");
        }
        for template in ["review_request", "chat_reply_visitor", "chat_waiting_staff"] {
            assert!(!include_unsubscribed(template), "{template}");
        }
    }
}
