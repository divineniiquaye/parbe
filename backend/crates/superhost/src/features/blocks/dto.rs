use serde::{Deserialize, Serialize};
use superhost_domain::FieldErrors;
use superhost_domain::dates::{parse_date, ser};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::CalendarSource;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockView {
    pub id: Uuid,
    pub property_id: Uuid,
    pub listing_id: Uuid,
    pub source: CalendarSource,
    pub external_uid: Option<String>,
    #[serde(serialize_with = "ser::date::serialize")]
    pub starts_on: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub ends_on: Date,
    pub reason: String,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BlockInput {
    pub listing_id: Uuid,
    pub starts_on: String,
    pub ends_on: String,
    pub reason: Option<String>,
}

pub struct BlockValues {
    pub listing_id: Uuid,
    pub starts_on: Date,
    pub ends_on: Date,
    pub reason: String,
}

impl BlockInput {
    pub fn validate(&self) -> Result<BlockValues, AppError> {
        let mut f = FieldErrors::new();
        let starts = parse_date(&self.starts_on);
        let ends = parse_date(&self.ends_on);
        if starts.is_none() {
            f.add("startsOn", "must be a date YYYY-MM-DD");
        }
        if ends.is_none() {
            f.add("endsOn", "must be a date YYYY-MM-DD");
        }
        if let (Some(s), Some(e)) = (starts, ends)
            && e <= s
        {
            f.add("endsOn", "must be after startsOn");
        }
        let reason = self.reason.as_deref().unwrap_or("").trim().to_owned();
        if reason.chars().count() > 200 {
            f.add("reason", "must be at most 200 characters");
        }
        f.into_result()?;
        Ok(BlockValues {
            listing_id: self.listing_id,
            starts_on: starts.unwrap_or(Date::MIN),
            ends_on: ends.unwrap_or(Date::MIN),
            reason,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockQuery {
    pub property_id: Option<Uuid>,
    pub from: Option<String>,
    pub to: Option<String>,
}
