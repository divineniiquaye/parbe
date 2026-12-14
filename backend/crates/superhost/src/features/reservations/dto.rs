use serde::{Deserialize, Serialize};
use superhost_domain::dates::{parse_date, ser};
use superhost_domain::{ApiError, Currency, FieldErrors};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{CalendarSource, CancelActor, Channel, PaymentStatus, ReservationStatus};
use crate::error::AppError;
use crate::extract::double_option;
use crate::features::experiences::dto::StaffExperience;
use crate::features::guests::RestrictionKind;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationView {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub listing_id: Uuid,
    pub channel: Channel,
    pub source: CalendarSource,
    pub external_uid: Option<String>,
    pub booking_ref: Option<String>,
    pub guest_user_id: Option<Uuid>,
    pub guest_restriction: Option<RestrictionKind>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub hold_expires_at: Option<OffsetDateTime>,
    pub hold_expired: bool,
    pub payment_status: PaymentStatus,
    pub refunded_minor: i64,
    pub cancelled_by: Option<CancelActor>,
    pub cancel_reason: String,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub confirmed_at: Option<OffsetDateTime>,
    pub status: ReservationStatus,
    pub guest_name: String,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
    pub guest_count: i16,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub same_day: bool,
    pub nights: i64,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub experiences: Vec<StaffExperience>,
    pub experiences_pending: bool,
    pub notes: String,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub checked_in_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub checked_out_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub cancelled_at: Option<OffsetDateTime>,
    pub cleaning_task_id: Option<Uuid>,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReservationInput {
    pub listing_id: Uuid,
    pub guest_name: String,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
    pub guest_count: Option<i16>,
    pub check_in: String,
    pub check_out: String,
    pub status: Option<ReservationStatus>,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReservationPatch {
    pub guest_name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub guest_email: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub guest_phone: Option<Option<String>>,
    pub guest_count: Option<i16>,
    pub check_in: Option<String>,
    pub check_out: Option<String>,
    pub status: Option<ReservationStatus>,
    #[serde(default, deserialize_with = "double_option")]
    pub total_minor: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub currency: Option<Option<String>>,
    pub notes: Option<String>,
}

impl ReservationPatch {
    pub fn touches_non_notes(&self) -> bool {
        self.guest_name.is_some()
            || self.guest_email.is_some()
            || self.guest_phone.is_some()
            || self.guest_count.is_some()
            || self.check_in.is_some()
            || self.check_out.is_some()
            || self.status.is_some()
            || self.total_minor.is_some()
            || self.currency.is_some()
    }

    pub fn touches_website_locked(&self) -> bool {
        self.guest_email.is_some()
            || self.guest_count.is_some()
            || self.check_in.is_some()
            || self.check_out.is_some()
            || self.status.is_some()
            || self.total_minor.is_some()
            || self.currency.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservationValues {
    pub guest_name: String,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub status: ReservationStatus,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub notes: String,
}

#[derive(Debug, Default)]
pub struct ReservationPatchValues {
    pub guest_name: Option<String>,
    pub guest_email: Option<Option<String>>,
    pub guest_phone: Option<Option<String>>,
    pub guest_count: Option<i16>,
    pub check_in: Option<Date>,
    pub check_out: Option<Date>,
    pub status: Option<ReservationStatus>,
    pub total_minor: Option<Option<i64>>,
    pub currency: Option<Option<String>>,
    pub notes: Option<String>,
}

fn date_field(raw: &str, key: &str, fields: &mut FieldErrors) -> Option<Date> {
    let parsed = parse_date(raw);
    if parsed.is_none() {
        fields.add(key, "must be a date YYYY-MM-DD");
    }
    parsed
}

fn guest_name(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    let name = raw.trim();
    if (1..=120).contains(&name.chars().count()) {
        Some(name.to_owned())
    } else {
        fields.add("guestName", "must be 1-120 characters");
        None
    }
}

fn optional_text(
    raw: Option<&str>,
    key: &str,
    max: usize,
    fields: &mut FieldErrors,
) -> Option<Option<String>> {
    let trimmed = raw.map(str::trim).filter(|v| !v.is_empty());
    match trimmed {
        Some(v) if v.chars().count() > max => {
            fields.add(key, format!("must be at most {max} characters"));
            None
        }
        other => Some(other.map(str::to_owned)),
    }
}

fn email_field(raw: Option<&str>, fields: &mut FieldErrors) -> Option<Option<String>> {
    match raw
        .map(|v| v.trim().to_lowercase())
        .filter(|v| !v.is_empty())
    {
        None => Some(None),
        Some(email) if superhost_domain::validate::email(&email) => Some(Some(email)),
        Some(_) => {
            fields.add("guestEmail", "must be a valid email address");
            None
        }
    }
}

fn currency_field(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    match Currency::parse(raw) {
        Ok(c) => Some(c.as_str().to_owned()),
        Err(_) => {
            fields.add("currency", "must be an ISO 4217 code such as USD");
            None
        }
    }
}

fn check_stay(check_in: Date, check_out: Date, fields: &mut FieldErrors) {
    if check_out <= check_in {
        fields.add("checkOut", "must be after checkIn");
    }
}

fn check_total(total: Option<i64>, fields: &mut FieldErrors) {
    if matches!(total, Some(t) if t < 0) {
        fields.add("totalMinor", "must be zero or more (minor units)");
    }
}

fn guest_count_field(raw: Option<i16>, fields: &mut FieldErrors) -> Option<i16> {
    match raw {
        None => Some(1),
        Some(n) if (1..=50).contains(&n) => Some(n),
        Some(_) => {
            fields.add("guestCount", "must be between 1 and 50");
            None
        }
    }
}

impl ReservationInput {
    pub fn validate(&self, default_currency: &str) -> Result<ReservationValues, AppError> {
        let mut f = FieldErrors::new();
        let name = guest_name(&self.guest_name, &mut f);
        let email = email_field(self.guest_email.as_deref(), &mut f);
        let phone = optional_text(self.guest_phone.as_deref(), "guestPhone", 40, &mut f);
        let guests = guest_count_field(self.guest_count, &mut f);
        let check_in = date_field(&self.check_in, "checkIn", &mut f);
        let check_out = date_field(&self.check_out, "checkOut", &mut f);
        if let (Some(i), Some(o)) = (check_in, check_out) {
            check_stay(i, o, &mut f);
        }
        check_total(self.total_minor, &mut f);
        let currency = match (&self.total_minor, &self.currency) {
            (None, _) => None,
            (Some(_), Some(raw)) => currency_field(raw, &mut f),
            (Some(_), None) => Some(default_currency.to_owned()),
        };
        let status = match self.status.unwrap_or(ReservationStatus::Confirmed) {
            s @ (ReservationStatus::Tentative | ReservationStatus::Confirmed) => s,
            _ => {
                f.add("status", "must be tentative or confirmed");
                ReservationStatus::Confirmed
            }
        };
        let notes = optional_text(self.notes.as_deref(), "notes", 5000, &mut f)
            .flatten()
            .unwrap_or_default();
        f.into_result()?;
        Ok(ReservationValues {
            guest_name: name.unwrap_or_default(),
            guest_email: email.flatten(),
            guest_phone: phone.flatten(),
            guest_count: guests.unwrap_or(1),
            check_in: check_in.unwrap_or(Date::MIN),
            check_out: check_out.unwrap_or(Date::MIN),
            status,
            total_minor: self.total_minor,
            currency,
            notes,
        })
    }
}

impl ReservationPatch {
    pub fn validate(&self) -> Result<ReservationPatchValues, AppError> {
        let mut f = FieldErrors::new();
        // RV-03 S1: lifecycle statuses move through /check-in, /check-out and /cancel, which set the
        // timestamps and the turnover. PATCH accepts the same two values as POST.
        if let Some(status) = self.status
            && !matches!(
                status,
                ReservationStatus::Tentative | ReservationStatus::Confirmed
            )
        {
            f.add(
                "status",
                "must be tentative or confirmed; use check-in, check-out or cancel",
            );
        }
        let guest_name = self
            .guest_name
            .as_deref()
            .and_then(|n| guest_name(n, &mut f));
        let guest_email = match &self.guest_email {
            None => None,
            Some(v) => email_field(v.as_deref(), &mut f),
        };
        let guest_phone = match &self.guest_phone {
            None => None,
            Some(v) => optional_text(v.as_deref(), "guestPhone", 40, &mut f),
        };
        let guest_count = match self.guest_count {
            None => None,
            Some(n) => guest_count_field(Some(n), &mut f),
        };
        let check_in = self
            .check_in
            .as_deref()
            .and_then(|d| date_field(d, "checkIn", &mut f));
        let check_out = self
            .check_out
            .as_deref()
            .and_then(|d| date_field(d, "checkOut", &mut f));
        check_total(self.total_minor.flatten(), &mut f);
        let total_minor = self.total_minor;
        let currency: Option<Option<String>> = match &self.currency {
            None => None,
            Some(None) => Some(None),
            Some(Some(raw)) => currency_field(raw, &mut f).map(Some),
        };
        let notes = match &self.notes {
            None => None,
            Some(raw) => {
                optional_text(Some(raw), "notes", 5000, &mut f).map(|v| v.unwrap_or_default())
            }
        };
        f.into_result()?;
        Ok(ReservationPatchValues {
            guest_name,
            guest_email,
            guest_phone,
            guest_count,
            check_in,
            check_out,
            status: self.status,
            total_minor,
            currency,
            notes,
        })
    }
}

pub fn nights(check_in: Date, check_out: Date) -> i64 {
    (check_out - check_in).whole_days()
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationQuery {
    pub property_id: Option<Uuid>,
    pub listing_id: Option<Uuid>,
    pub status: Option<ReservationStatus>,
    pub source: Option<CalendarSource>,
    pub requests: Option<bool>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DeclineInput {
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclineValues {
    pub reason: String,
}

impl DeclineInput {
    pub fn validate(&self) -> Result<DeclineValues, AppError> {
        let reason = self.reason.trim();
        if (1..=500).contains(&reason.chars().count()) {
            Ok(DeclineValues {
                reason: reason.to_owned(),
            })
        } else {
            let mut fields = FieldErrors::new();
            fields.add("reason", "must be 1-500 characters");
            Err(ApiError::fields(fields).into())
        }
    }
}

pub fn transition_allowed(from: ReservationStatus, to: ReservationStatus) -> bool {
    use ReservationStatus::*;
    matches!(
        (from, to),
        (Tentative, Confirmed)
            | (Confirmed, Tentative)
            | (Tentative | Confirmed, CheckedIn)
            | (CheckedIn, CheckedOut)
            | (Confirmed, CheckedOut)
            | (Tentative | Confirmed, Cancelled)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReservationStatus::*;

    #[test]
    fn transition_matrix_matches_the_contract() {
        let allowed = [
            (Tentative, Confirmed),
            (Confirmed, Tentative),
            (Tentative, CheckedIn),
            (Confirmed, CheckedIn),
            (CheckedIn, CheckedOut),
            (Confirmed, CheckedOut),
            (Tentative, Cancelled),
            (Confirmed, Cancelled),
        ];
        let all = [Tentative, Confirmed, CheckedIn, CheckedOut, Cancelled];
        for from in all {
            for to in all {
                assert_eq!(
                    transition_allowed(from, to),
                    allowed.contains(&(from, to)),
                    "{from:?} -> {to:?}"
                );
            }
        }
    }
}
