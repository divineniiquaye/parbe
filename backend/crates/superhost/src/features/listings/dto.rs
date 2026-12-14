use serde::{Deserialize, Serialize};
use superhost_domain::{Currency, FieldErrors, validate};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{Channel, IcalSyncStatus, ListingStatus};
use crate::error::AppError;
use crate::extract::double_option;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListingView {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub channel: Channel,
    pub title: String,
    pub external_url: Option<String>,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub status: ListingStatus,
    pub ical_import_url: Option<String>,
    pub ical_export_path: Option<String>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub last_synced_at: Option<OffsetDateTime>,
    pub last_sync_status: Option<IcalSyncStatus>,
    pub last_sync_error: Option<String>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListingInput {
    pub property_id: Uuid,
    pub channel: Channel,
    pub title: String,
    pub external_url: Option<String>,
    pub nightly_price_minor: i64,
    pub currency: Option<String>,
    pub status: Option<ListingStatus>,
    pub ical_import_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListingPatch {
    pub title: Option<String>,
    pub channel: Option<Channel>,
    #[serde(default, deserialize_with = "double_option")]
    pub external_url: Option<Option<String>>,
    pub nightly_price_minor: Option<i64>,
    pub currency: Option<String>,
    pub status: Option<ListingStatus>,
    #[serde(default, deserialize_with = "double_option")]
    pub ical_import_url: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingValues {
    pub channel: Channel,
    pub title: String,
    pub external_url: Option<String>,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub status: ListingStatus,
    pub ical_import_url: Option<String>,
}

pub fn check_title(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    let title = raw.trim();
    if (1..=200).contains(&title.chars().count()) {
        Some(title.to_owned())
    } else {
        fields.add("title", "must be 1-200 characters");
        None
    }
}

pub fn check_https(field: &str, raw: &str, fields: &mut FieldErrors) -> Option<String> {
    if validate::https_url(raw) {
        Some(raw.to_owned())
    } else {
        fields.add(field, "must be an https:// URL of at most 2048 characters");
        None
    }
}

pub fn check_currency(raw: &str, fields: &mut FieldErrors) -> Option<String> {
    match Currency::parse(raw) {
        Ok(c) => Some(c.as_str().to_owned()),
        Err(_) => {
            fields.add("currency", "must be an ISO 4217 code such as USD");
            None
        }
    }
}

pub fn check_price(raw: i64, fields: &mut FieldErrors) -> Option<i64> {
    if raw >= 0 {
        Some(raw)
    } else {
        fields.add("nightlyPriceMinor", "must be zero or more (minor units)");
        None
    }
}

impl ListingInput {
    pub fn validate(&self, default_currency: &str) -> Result<ListingValues, AppError> {
        let mut f = FieldErrors::new();
        let title = check_title(&self.title, &mut f);
        let external_url = self
            .external_url
            .as_deref()
            .and_then(|u| check_https("externalUrl", u, &mut f));
        let ical_import_url = self
            .ical_import_url
            .as_deref()
            .and_then(|u| check_https("icalImportUrl", u, &mut f));
        let price = check_price(self.nightly_price_minor, &mut f);
        let currency = match &self.currency {
            Some(raw) => check_currency(raw, &mut f),
            None => Some(default_currency.to_owned()),
        };
        f.into_result()?;
        Ok(ListingValues {
            channel: self.channel,
            title: title.unwrap_or_default(),
            external_url,
            nightly_price_minor: price.unwrap_or_default(),
            currency: currency.unwrap_or_default(),
            status: self.status.unwrap_or(ListingStatus::Draft),
            ical_import_url,
        })
    }
}

impl ListingPatch {
    pub fn validate(&self) -> Result<ListingPatchValues, AppError> {
        let mut f = FieldErrors::new();
        let title = self.title.as_deref().and_then(|t| check_title(t, &mut f));
        let external_url = match &self.external_url {
            None => None,
            Some(None) => Some(None),
            Some(Some(u)) => check_https("externalUrl", u, &mut f).map(Some),
        };
        let ical_import_url = match &self.ical_import_url {
            None => None,
            Some(None) => Some(None),
            Some(Some(u)) => check_https("icalImportUrl", u, &mut f).map(Some),
        };
        let price = self
            .nightly_price_minor
            .and_then(|p| check_price(p, &mut f));
        let currency = self
            .currency
            .as_deref()
            .and_then(|c| check_currency(c, &mut f));
        f.into_result()?;
        Ok(ListingPatchValues {
            title,
            channel: self.channel,
            external_url,
            nightly_price_minor: price,
            currency,
            status: self.status,
            ical_import_url,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ListingPatchValues {
    pub title: Option<String>,
    pub channel: Option<Channel>,
    pub external_url: Option<Option<String>>,
    pub nightly_price_minor: Option<i64>,
    pub currency: Option<String>,
    pub status: Option<ListingStatus>,
    pub ical_import_url: Option<Option<String>>,
}
