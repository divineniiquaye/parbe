use parbe_domain::{ApiError, Currency, FieldErrors, validate};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{InvitationStatus, MemberRole};
use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgView {
    pub id: Uuid,
    pub name: String,
    pub default_currency: String,
    pub timezone: String,
    #[serde(with = "parbe_domain::dates::ser::instant")]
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
    #[serde(with = "parbe_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MemberPatch {
    pub role: MemberRole,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct InvitationInput {
    pub email: String,
    pub role: MemberRole,
}

impl InvitationInput {
    // Returns the address lowercased and trimmed, which is how it is stored and matched at sign-in.
    pub fn email(&self) -> Result<String, AppError> {
        let email = self.email.trim().to_lowercase();
        let well_formed = email.len() <= 254
            && !email.contains(char::is_whitespace)
            && email
                .split_once('@')
                .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
        if well_formed {
            Ok(email)
        } else {
            let mut fields = FieldErrors::new();
            fields.add("email", "must be an email address");
            Err(ApiError::fields(fields).into())
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationView {
    pub id: Uuid,
    pub email: String,
    pub role: MemberRole,
    pub status: InvitationStatus,
    pub invited_by_name: String,
    #[serde(with = "parbe_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
}
