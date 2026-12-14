use serde::{Deserialize, Serialize};
use superhost_domain::{FieldErrors, validate};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::ContactStatus;
use crate::error::AppError;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ContactInput {
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactValues {
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub subject: String,
    pub message: String,
}

impl ContactInput {
    pub fn validate(&self) -> Result<ContactValues, AppError> {
        let name = self.name.trim();
        let email = self.email.trim().to_lowercase();
        let phone = self
            .phone
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let subject = self.subject.trim();
        let message = self.message.trim();

        let mut fields = FieldErrors::new();
        if !(1..=120).contains(&name.chars().count()) {
            fields.add("name", "enter your name (1-120 characters)");
        }
        if !validate::email(&email) {
            fields.add("email", "must be a valid email address");
        }
        if let Some(phone) = &phone
            && !(3..=40).contains(&phone.chars().count())
        {
            fields.add("phone", "use 3-40 characters");
        }
        if !(1..=120).contains(&subject.chars().count()) {
            fields.add("subject", "choose a subject");
        }
        if !(10..=4000).contains(&message.chars().count()) {
            fields.add("message", "write at least 10 characters (up to 4000)");
        }
        fields.into_result().map_err(AppError::from)?;

        Ok(ContactValues {
            name: name.to_owned(),
            email,
            phone,
            subject: subject.to_owned(),
            message: message.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactReceived {
    pub received: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactView {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub subject: String,
    pub message: String,
    pub status: ContactStatus,
    pub handled_by: Option<UserRef>,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactQuery {
    pub status: Option<ContactStatus>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ContactPatch {
    pub status: ContactStatus,
}
