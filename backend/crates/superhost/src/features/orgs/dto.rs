use serde::{Deserialize, Serialize};
use superhost_domain::{ApiError, Currency, FieldErrors, validate};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{InvitationStatus, MemberRole, NotificationStatus};
use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgView {
    pub id: Uuid,
    pub name: String,
    pub is_personal: bool,
    pub default_currency: String,
    pub timezone: String,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
    pub my_role: MemberRole,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OrgPatch {
    pub name: Option<String>,
    pub default_currency: Option<String>,
    pub timezone: Option<String>,
}

impl OrgPatch {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut fields = FieldErrors::new();
        if let Some(name) = &self.name
            && !(1..=120).contains(&name.trim().chars().count())
        {
            fields.add("name", "must be 1-120 characters");
        }
        if let Some(currency) = &self.default_currency
            && Currency::parse(currency).is_err()
        {
            fields.add("defaultCurrency", "must be an ISO 4217 code such as USD");
        }
        if let Some(timezone) = &self.timezone
            && !validate::timezone_name(timezone)
        {
            fields.add(
                "timezone",
                "must be an IANA zone name such as America/New_York",
            );
        }
        fields.into_result().map_err(AppError::from)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub name: String,
    pub role: MemberRole,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MemberPatch {
    pub role: MemberRole,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberQuery {
    pub role: Option<MemberRole>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationView {
    pub id: Uuid,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: MemberRole,
    pub status: InvitationStatus,
    pub invited_by: UserRef,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvitationContact {
    Email(String),
    Phone(String),
}

impl InvitationContact {
    #[must_use]
    pub fn as_email(&self) -> Option<&str> {
        match self {
            Self::Email(value) => Some(value),
            Self::Phone(_) => None,
        }
    }

    #[must_use]
    pub fn as_phone(&self) -> Option<&str> {
        match self {
            Self::Phone(value) => Some(value),
            Self::Email(_) => None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct InvitationInput {
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: MemberRole,
}

impl InvitationInput {
    pub fn normalized_contact(&self) -> Result<InvitationContact, AppError> {
        let mut fields = FieldErrors::new();
        match (&self.email, &self.phone) {
            (Some(_), Some(_)) => {
                fields.add("email", "send to an email or a phone number, not both");
            }
            (None, None) => {
                fields.add("email", "enter an email address or a phone number");
            }
            (Some(raw), None) => {
                let email = raw.trim().to_lowercase();
                if validate::email(&email) {
                    return Ok(InvitationContact::Email(email));
                }
                fields.add("email", "must be a valid email address");
            }
            (None, Some(raw)) => {
                let phone = raw.trim();
                if validate::phone_e164(phone) {
                    return Ok(InvitationContact::Phone(phone.to_owned()));
                }
                fields.add(
                    "phone",
                    "must be an E.164 phone number, such as +233241234567",
                );
            }
        }
        Err(ApiError::fields(fields).into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailStatus {
    Sent,
    Queued,
    Skipped,
    Failed,
}

impl EmailStatus {
    #[must_use]
    pub fn from_notification(status: NotificationStatus) -> Self {
        match status {
            NotificationStatus::Sent | NotificationStatus::Delivered => Self::Sent,
            NotificationStatus::Queued => Self::Queued,
            NotificationStatus::Logged | NotificationStatus::Skipped => Self::Skipped,
            NotificationStatus::Failed
            | NotificationStatus::Undelivered
            | NotificationStatus::Expired
            | NotificationStatus::Bounced
            | NotificationStatus::Suppressed => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum InviteResult {
    MemberAdded {
        member: MemberView,
    },
    Invited {
        invitation: InvitationView,
        #[serde(rename = "emailStatus", skip_serializing_if = "Option::is_none")]
        email_status: Option<EmailStatus>,
        #[serde(rename = "smsStatus", skip_serializing_if = "Option::is_none")]
        sms_status: Option<EmailStatus>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResendResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email_status: Option<EmailStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_status: Option<EmailStatus>,
}
