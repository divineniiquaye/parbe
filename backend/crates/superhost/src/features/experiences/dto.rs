use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use superhost_domain::{Currency, FieldErrors, dates::ser, validate};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::AppError;
use crate::extract::double_option;

pub const MIN_TITLE_CHARS: usize = 3;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MIN_SUMMARY_CHARS: usize = 3;
pub const MAX_SUMMARY_CHARS: usize = 300;
pub const MAX_POSITION: i32 = 999;
pub const MAX_IMAGE_URL_CHARS: usize = 2048;
pub const MAX_SELECTION: usize = 8;
pub const MAX_NOTE_CHARS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum PricingMode {
    Fixed,
    Dynamic,
}

impl PricingMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Dynamic => "dynamic",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperienceView {
    pub id: Uuid,
    pub title: String,
    pub summary: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub image_url: Option<String>,
    pub position: i32,
    pub active: bool,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicExperience {
    pub id: Uuid,
    pub title: String,
    pub summary: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExperienceInput {
    pub title: String,
    pub summary: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: Option<String>,
    pub image_url: Option<String>,
    pub position: Option<i32>,
    pub active: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExperiencePatch {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub pricing_mode: Option<PricingMode>,
    #[serde(default, deserialize_with = "double_option")]
    pub price_minor: Option<Option<i64>>,
    pub currency: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub image_url: Option<Option<String>>,
    pub position: Option<i32>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperienceValues {
    pub title: String,
    pub summary: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub image_url: Option<String>,
    pub position: i32,
    pub active: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ExperiencePatchValues {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub pricing_mode: Option<PricingMode>,
    pub price_minor: Option<Option<i64>>,
    pub currency: Option<String>,
    pub image_url: Option<Option<String>>,
    pub position: Option<i32>,
    pub active: Option<bool>,
}

pub fn check_title(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    let title = raw.trim();
    if (MIN_TITLE_CHARS..=MAX_TITLE_CHARS).contains(&title.chars().count()) {
        Some(title.to_owned())
    } else {
        fields.add("title", "must be 3-120 characters");
        None
    }
}

pub fn check_summary(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    let summary = raw.trim();
    if (MIN_SUMMARY_CHARS..=MAX_SUMMARY_CHARS).contains(&summary.chars().count()) {
        Some(summary.to_owned())
    } else {
        fields.add("summary", "must be 3-300 characters");
        None
    }
}

pub fn check_currency(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    match Currency::parse(raw) {
        Ok(currency) => Some(currency.as_str().to_owned()),
        Err(_) => {
            fields.add("currency", "must be an ISO 4217 code such as GHS");
            None
        }
    }
}

pub fn check_image_url(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    let url = raw.trim();
    let site_path = url
        .strip_prefix('/')
        .is_some_and(|rest| !rest.starts_with('/'));
    let valid = !url.is_empty()
        && url.len() <= MAX_IMAGE_URL_CHARS
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && (site_path || validate::https_url(url));
    if valid {
        Some(url.to_owned())
    } else {
        fields.add(
            "imageUrl",
            "must be an https:// URL or a site path such as /experiences/airport.webp",
        );
        None
    }
}

pub fn check_position(raw: i32, fields: &mut FieldErrors) -> Option<i32> {
    if (0..=MAX_POSITION).contains(&raw) {
        Some(raw)
    } else {
        fields.add("position", "must be 0-999");
        None
    }
}

pub fn check_price(
    mode: PricingMode,
    explicit: Option<Option<i64>>,
    stored: Option<i64>,
    fields: &mut FieldErrors,
) -> Option<Option<i64>> {
    let price = explicit.unwrap_or(stored);
    match mode {
        PricingMode::Fixed => match price {
            Some(minor) if minor > 0 => Some(Some(minor)),
            Some(_) => {
                fields.add("priceMinor", "must be more than zero (minor units)");
                None
            }
            None => {
                fields.add("priceMinor", "is required when pricingMode is fixed");
                None
            }
        },
        PricingMode::Dynamic => match price {
            None => Some(None),
            Some(_) => {
                fields.add(
                    "priceMinor",
                    "must be omitted or null when pricingMode is dynamic",
                );
                None
            }
        },
    }
}

impl ExperienceInput {
    pub fn validate(&self, default_currency: &str) -> Result<ExperienceValues, AppError> {
        let mut fields = FieldErrors::new();
        let title = check_title(&self.title, &mut fields);
        let summary = check_summary(&self.summary, &mut fields);
        let price_minor = check_price(
            self.pricing_mode,
            self.price_minor.map(Some),
            None,
            &mut fields,
        );
        let currency = match &self.currency {
            Some(raw) => check_currency(raw, &mut fields),
            None => Some(default_currency.to_owned()),
        };
        let image_url = self
            .image_url
            .as_deref()
            .and_then(|raw| check_image_url(raw, &mut fields));
        let position = match self.position {
            Some(raw) => check_position(raw, &mut fields),
            None => Some(0),
        };
        fields.into_result()?;
        Ok(ExperienceValues {
            title: title.unwrap_or_default(),
            summary: summary.unwrap_or_default(),
            pricing_mode: self.pricing_mode,
            price_minor: price_minor.flatten(),
            currency: currency.unwrap_or_default(),
            image_url,
            position: position.unwrap_or_default(),
            active: self.active.unwrap_or(true),
        })
    }
}

impl ExperiencePatch {
    pub fn validate(&self) -> Result<ExperiencePatchValues, AppError> {
        let mut fields = FieldErrors::new();
        let title = self
            .title
            .as_deref()
            .and_then(|raw| check_title(raw, &mut fields));
        let summary = self
            .summary
            .as_deref()
            .and_then(|raw| check_summary(raw, &mut fields));
        let currency = self
            .currency
            .as_deref()
            .and_then(|raw| check_currency(raw, &mut fields));
        let image_url = match &self.image_url {
            None => None,
            Some(None) => Some(None),
            Some(Some(raw)) => check_image_url(raw, &mut fields).map(Some),
        };
        let position = match self.position {
            Some(raw) => check_position(raw, &mut fields),
            None => None,
        };
        // A price that is present must be positive, whatever the resulting mode.
        let price_minor = match self.price_minor {
            None => None,
            Some(None) => Some(None),
            Some(Some(minor)) if minor > 0 => Some(Some(minor)),
            Some(Some(_)) => {
                fields.add("priceMinor", "must be more than zero (minor units)");
                None
            }
        };
        fields.into_result()?;
        Ok(ExperiencePatchValues {
            title,
            summary,
            pricing_mode: self.pricing_mode,
            price_minor,
            currency,
            image_url,
            position,
            active: self.active,
        })
    }
}

impl ExperiencePatchValues {
    pub fn apply(self, stored: ExperienceValues) -> Result<ExperienceValues, AppError> {
        let mut fields = FieldErrors::new();
        let pricing_mode = self.pricing_mode.unwrap_or(stored.pricing_mode);
        let price_minor = check_price(
            pricing_mode,
            self.price_minor,
            stored.price_minor,
            &mut fields,
        );
        fields.into_result()?;
        Ok(ExperienceValues {
            title: self.title.unwrap_or(stored.title),
            summary: self.summary.unwrap_or(stored.summary),
            pricing_mode,
            price_minor: price_minor.flatten(),
            currency: self.currency.unwrap_or(stored.currency),
            image_url: self.image_url.unwrap_or(stored.image_url),
            position: self.position.unwrap_or(stored.position),
            active: self.active.unwrap_or(stored.active),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum QuoteStatus {
    Fixed,
    Pending,
    Quoted,
    Declined,
}

impl QuoteStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Pending => "pending",
            Self::Quoted => "quoted",
            Self::Declined => "declined",
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AddonRow {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub experience_id: Option<Uuid>,
    pub title: String,
    pub pricing_mode: PricingMode,
    pub unit_price_minor: Option<i64>,
    pub currency: String,
    pub note: Option<String>,
    pub quote_status: QuoteStatus,
    pub quoted_at: Option<OffsetDateTime>,
    pub quoted_by: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingExperience {
    pub id: Uuid,
    pub title: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub note: Option<String>,
    pub status: QuoteStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffExperience {
    pub id: Uuid,
    pub title: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub note: Option<String>,
    pub status: QuoteStatus,
    pub quoted_by: Option<Uuid>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub quoted_at: Option<OffsetDateTime>,
}

impl From<&AddonRow> for StaffExperience {
    fn from(row: &AddonRow) -> Self {
        Self {
            id: row.id,
            title: row.title.clone(),
            pricing_mode: row.pricing_mode,
            price_minor: row.unit_price_minor,
            currency: row.currency.clone(),
            note: row.note.clone(),
            status: row.quote_status,
            quoted_by: row.quoted_by,
            quoted_at: row.quoted_at,
        }
    }
}

impl From<&StaffExperience> for BookingExperience {
    fn from(view: &StaffExperience) -> Self {
        Self {
            id: view.id,
            title: view.title.clone(),
            pricing_mode: view.pricing_mode,
            price_minor: view.price_minor,
            currency: view.currency.clone(),
            note: view.note.clone(),
            status: view.status,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExperienceChoice {
    pub experience_id: Uuid,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedExperience {
    pub experience_id: Uuid,
    pub note: Option<String>,
}

pub fn check_selection(
    raw: &[ExperienceChoice],
    fields: &mut FieldErrors,
) -> Option<Vec<CheckedExperience>> {
    let mut valid = true;
    if raw.len() > MAX_SELECTION {
        fields.add("experiences", "must have at most 8 entries");
        valid = false;
    }
    let mut seen = HashSet::with_capacity(raw.len());
    let mut checked = Vec::with_capacity(raw.len());
    for (index, choice) in raw.iter().enumerate() {
        if !seen.insert(choice.experience_id) {
            fields.add("experiences", "must not repeat an experience");
            valid = false;
        }
        let note = choice
            .note
            .as_deref()
            .map(str::trim)
            .filter(|note| !note.is_empty());
        let note = match note {
            Some(note) if note.chars().count() > MAX_NOTE_CHARS => {
                fields.add(
                    &format!("experiences[{index}].note"),
                    "must be at most 500 characters",
                );
                valid = false;
                None
            }
            other => other.map(str::to_owned),
        };
        checked.push(CheckedExperience {
            experience_id: choice.experience_id,
            note,
        });
    }
    valid.then_some(checked)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct QuoteInput {
    pub price_minor: Option<i64>,
    pub decline: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteDecision {
    Quote(i64),
    Decline,
}

impl QuoteInput {
    pub fn validate(&self) -> Result<QuoteDecision, AppError> {
        match (self.price_minor, self.decline) {
            (Some(price), None) if price > 0 => Ok(QuoteDecision::Quote(price)),
            (Some(_), None) => Err(field("priceMinor", "must be more than zero (minor units)")),
            (None, Some(true)) => Ok(QuoteDecision::Decline),
            (None, Some(false)) => Err(field("decline", "must be true to decline an experience")),
            (None, None) => Err(field(
                "body",
                "must carry exactly one of priceMinor or decline",
            )),
            (Some(_), Some(_)) => Err(field(
                "body",
                "must carry exactly one of priceMinor or decline",
            )),
        }
    }
}

fn field(name: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(name, reason);
    AppError::Api(superhost_domain::ApiError::fields(fields))
}
