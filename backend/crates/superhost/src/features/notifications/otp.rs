use uuid::Uuid;

use super::dispatch::{self, Message, Outcome};
use super::dto::OtpRequest;
use super::error;
use super::recipient::{mask_email, mask_phone};
use super::repo;
use super::routing::Purpose;
use super::service::Context;
use super::templates;
use crate::enums::{NotificationChannel, NotificationStatus};
use crate::error::AppError;
use crate::features::orgs;

pub const OTP_MINUTES: u32 = 5;
pub const RECIPIENT_HOUR_LIMIT: i64 = 5;
pub const SMS_HOUR_CAP: i64 = 300;
const FALLBACK_RETRY_SECONDS: f64 = 3600.0;

// The template name of a one-time code on a channel.
// `503 PROVIDER_NOT_CONFIGURED` for `push`: a one-time code is never sent on push, so the request
// is refused rather than rendered.
pub fn template_for(channel: NotificationChannel) -> Result<&'static str, AppError> {
    match channel {
        NotificationChannel::Email => Ok("otp_email"),
        NotificationChannel::Sms => Ok("otp_sms"),
        NotificationChannel::Push => Err(error::provider_not_configured(channel)),
    }
}

pub async fn deliver(
    ctx: &Context<'_>,
    request: &OtpRequest,
) -> Result<NotificationStatus, AppError> {
    let channel = request.channel;
    let template = template_for(channel)?;
    // No storefront means nothing can be logged (the log row needs an org), so nothing may be sent.
    let org = orgs::service::storefront_org_id(ctx.db)
        .await?
        .ok_or_else(|| error::provider_not_configured(channel))?;
    let reference = format!("otp-{}", &Uuid::new_v4().simple().to_string()[..6]);
    let rendered_email = match channel {
        NotificationChannel::Email => Some(templates::otp_email(
            &request.code,
            OTP_MINUTES,
            request.purpose,
        )),
        NotificationChannel::Sms | NotificationChannel::Push => None,
    };
    let sms_text = match channel {
        NotificationChannel::Sms => Some(templates::otp_sms(&request.code, OTP_MINUTES)),
        NotificationChannel::Email | NotificationChannel::Push => None,
    };
    let subject = rendered_email
        .as_ref()
        .map_or("", |email| email.subject.as_str());
    let html = rendered_email
        .as_ref()
        .map_or("", |email| email.html.as_str());
    let text = match (&rendered_email, &sms_text) {
        (Some(email), _) => email.text.as_str(),
        (None, Some(sms)) => sms.as_str(),
        (None, None) => "",
    };
    let message = Message {
        org_id: org,
        reservation_id: None,
        channel,
        purpose: Purpose::Otp,
        template,
        to: &request.to,
        subject,
        html,
        text,
        reference: &reference,
    };

    let Outcome { status, .. } = dispatch::deliver(ctx, &message).await?;
    match status {
        NotificationStatus::Logged => {
            // The development log sender printed nothing else: the code goes to the console once, and only
            // when APP_ENV is exactly `development` (`providers.md` §3).
            tracing::info!(
                "[development only] {template} for {}: one-time code {}",
                masked(channel, &request.to),
                request.code
            );
            Ok(status)
        }
        NotificationStatus::Failed => {
            tracing::warn!(template, "a one-time code was refused by its provider");
            Err(error::delivery_failed())
        }
        NotificationStatus::Skipped => Err(error::provider_not_configured(channel)),
        NotificationStatus::Queued
        | NotificationStatus::Sent
        | NotificationStatus::Delivered
        | NotificationStatus::Undelivered
        | NotificationStatus::Expired
        | NotificationStatus::Bounced
        | NotificationStatus::Suppressed => Ok(status),
    }
}

fn masked(channel: NotificationChannel, to: &str) -> String {
    match channel {
        NotificationChannel::Sms => mask_phone(to),
        NotificationChannel::Email | NotificationChannel::Push => mask_email(to),
    }
}

pub async fn check_recipient(
    conn: &mut sqlx::PgConnection,
    org: Uuid,
    hash: &str,
    template: &str,
) -> Result<(), AppError> {
    let window = repo::recipient_window(&mut *conn, org, hash, template).await?;
    let mut wait = window.burst_wait;
    if window.in_hour >= RECIPIENT_HOUR_LIMIT {
        let hour = window.hour_wait.unwrap_or(FALLBACK_RETRY_SECONDS);
        wait = Some(wait.map_or(hour, |burst| burst.max(hour)));
    }
    match wait {
        None => Ok(()),
        Some(seconds) => Err(error::rate_limited(
            retry_seconds(seconds),
            "Too many codes were requested for this address. Try again later.",
        )),
    }
}

pub async fn check_sms_cap(conn: &mut sqlx::PgConnection, org: Uuid) -> Result<(), AppError> {
    let window = repo::sms_window(&mut *conn, org).await?;
    if window.in_hour < SMS_HOUR_CAP {
        return Ok(());
    }
    tracing::error!(
        sms_codes_last_hour = window.in_hour,
        cap = SMS_HOUR_CAP,
        "SMS one-time code cap reached: SMS codes are refused until the hour clears (email is unaffected)"
    );
    Err(error::rate_limited(
        retry_seconds(window.cap_wait.unwrap_or(FALLBACK_RETRY_SECONDS)),
        "Codes by SMS are paused for a while. Use email instead.",
    ))
}

#[must_use]
pub fn retry_seconds(seconds: f64) -> i64 {
    seconds.ceil().clamp(1.0, FALLBACK_RETRY_SECONDS) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_hints_are_at_least_one_second_and_at_most_an_hour() {
        assert_eq!(retry_seconds(-4.0), 1);
        assert_eq!(retry_seconds(0.2), 1);
        assert_eq!(retry_seconds(29.1), 30);
        assert_eq!(retry_seconds(99_999.0), 3600);
    }

    #[test]
    fn the_templates_are_per_channel() {
        assert_eq!(
            template_for(NotificationChannel::Email).unwrap(),
            "otp_email"
        );
        assert_eq!(template_for(NotificationChannel::Sms).unwrap(), "otp_sms");
    }

    #[test]
    fn push_has_no_one_time_code_template_and_is_refused_not_panicked() {
        assert!(template_for(NotificationChannel::Push).is_err());
    }
}
