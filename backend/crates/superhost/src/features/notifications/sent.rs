use std::fmt;

use crate::enums::{NotificationStatus, Provider};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Provider(Provider),
    Log,
}

impl Via {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Provider(Provider::Plunk) => "plunk",
            Self::Provider(Provider::AppstractSms) => "appstract_sms",
            Self::Provider(Provider::Paystack) => "paystack",
            Self::Provider(Provider::Onesignal) => "onesignal",
            Self::Log => "log",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmsDetails {
    pub segments: Option<i16>,
    pub encoding: Option<&'static str>,
    pub cost_minor: Option<i64>,
    pub cost_currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentMessage {
    pub via: Via,
    pub provider_message_id: Option<String>,
    pub status: NotificationStatus,
    pub test: bool,
    pub sms: SmsDetails,
}

impl SentMessage {
    #[must_use]
    pub fn accepted(
        provider: Provider,
        provider_message_id: Option<String>,
        status: NotificationStatus,
    ) -> Self {
        Self {
            via: Via::Provider(provider),
            provider_message_id,
            status,
            test: false,
            sms: SmsDetails::default(),
        }
    }

    #[must_use]
    pub fn log(development: bool) -> Self {
        Self {
            via: Via::Log,
            provider_message_id: None,
            status: if development {
                NotificationStatus::Logged
            } else {
                NotificationStatus::Skipped
            },
            test: false,
            sms: SmsDetails::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Definite,
    Ambiguous,
    Suppressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendError {
    class: Class,
    code: String,
    detail: String,
}

pub const MAX_ERROR_CHARS: usize = 200;

impl SendError {
    #[must_use]
    pub fn definite(prefix: &str, kind: &str, detail: impl Into<String>) -> Self {
        Self {
            class: Class::Definite,
            code: format!("{prefix}.{kind}"),
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn ambiguous(prefix: &str, detail: impl Into<String>) -> Self {
        Self {
            class: Class::Ambiguous,
            code: format!("{prefix}.ambiguous"),
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn suppressed(prefix: &str, kind: &str, detail: impl Into<String>) -> Self {
        Self {
            class: Class::Suppressed,
            code: format!("{prefix}.{kind}"),
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn class(&self) -> Class {
        self.class
    }

    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    #[must_use]
    pub fn for_log(&self) -> String {
        redact(&self.detail).chars().take(MAX_ERROR_CHARS).collect()
    }
}

#[must_use]
pub fn redact(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    cleaned
        .split_whitespace()
        .map(|word| {
            if is_personal(word) {
                "[redacted]"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_personal(word: &str) -> bool {
    if word.contains('@') {
        return true;
    }
    if word
        .as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'+' && pair[1].is_ascii_digit())
    {
        return true;
    }
    let mut run = 0_usize;
    for byte in word.bytes() {
        run = if byte.is_ascii_digit() { run + 1 } else { 0 };
        if run >= 7 {
            return true;
        }
    }
    false
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for SendError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_sender_is_logged_in_development_and_skipped_elsewhere() {
        assert_eq!(SentMessage::log(true).status, NotificationStatus::Logged);
        assert_eq!(SentMessage::log(false).status, NotificationStatus::Skipped);
        assert_eq!(SentMessage::log(false).via.label(), "log");
    }

    #[test]
    fn provider_labels_match_the_database_text_column() {
        assert_eq!(Via::Provider(Provider::Plunk).label(), "plunk");
        assert_eq!(
            Via::Provider(Provider::AppstractSms).label(),
            "appstract_sms"
        );
        assert_eq!(Via::Provider(Provider::Onesignal).label(), "onesignal");
    }

    #[test]
    fn an_ambiguous_error_has_its_own_code_and_class() {
        let error = SendError::ambiguous("plunk", "timed out");
        assert_eq!(error.code(), "plunk.ambiguous");
        assert_eq!(error.class(), Class::Ambiguous);
        let refused = SendError::definite("onesignal", "bad_request", "no");
        assert_eq!(refused.class(), Class::Definite);
        assert_eq!(
            SendError::suppressed("onesignal", "not_subscribed", "").class(),
            Class::Suppressed
        );
    }

    #[test]
    fn a_stored_error_holds_no_address_no_plus_number_and_no_long_digit_run() {
        let raw = "guest.4821@example.com was refused, call +233241234567 or 0241234567 (HTTP 400)";
        let stored = SendError::definite("plunk", "rejected", raw).for_log();
        assert_eq!(
            stored,
            "[redacted] was refused, call [redacted] or [redacted] (HTTP 400)"
        );
        assert!(!stored.contains('@'));
        assert!(!stored.contains("0241234567"));
        assert!(!stored.contains("+233"));
    }

    #[test]
    fn a_short_number_and_a_status_code_are_kept_for_the_log() {
        assert_eq!(
            redact("refused (HTTP 400): code 1234"),
            "refused (HTTP 400): code 1234"
        );
    }

    #[test]
    fn a_long_error_is_truncated_for_the_log() {
        let error = SendError::ambiguous("plunk", "x".repeat(900));
        assert_eq!(error.for_log().chars().count(), MAX_ERROR_CHARS);
        assert_eq!(error.to_string().chars().count(), 900);
    }
}
