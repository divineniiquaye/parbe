use crate::enums::PropertyKind;
use crate::features::experiences::dto::{BookingExperience, ExperienceChoice};
use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BookingRequestInput {
    pub property_slug: String,
    pub check_in: String,
    pub check_out: String,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub guest_count: i16,
    pub guest_name: String,
    pub contact_phone: Option<String>,
    pub notes: Option<String>,
    pub experiences: Option<Vec<ExperienceChoice>>,
    pub idempotency_key: Uuid,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GuestProfilePatch {
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestBookingQuery {
    pub scope: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookingScope {
    Upcoming,
    Past,
    All,
}

impl BookingScope {
    pub fn parse(raw: Option<&str>) -> Option<Self> {
        match raw {
            None | Some("all") => Some(Self::All),
            Some("upcoming") => Some(Self::Upcoming),
            Some("past") => Some(Self::Past),
            Some(_) => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Upcoming => "upcoming",
            Self::Past => "past",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoView {
    pub url: String,
    pub caption: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingLocation {
    pub neighbourhood: String,
    pub city: String,
    pub region: String,
    pub country_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingAddress {
    pub line1: String,
    pub postal_code: String,
    pub city: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingProperty {
    pub slug: String,
    pub kind: PropertyKind,
    pub title: String,
    pub cover_photo: Option<PhotoView>,
    pub location: BookingLocation,
    pub check_in_time: String,
    pub check_out_time: String,
    pub address: Option<BookingAddress>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingPayment {
    pub status: String,
    pub required: bool,
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookingView {
    #[serde(rename = "ref")]
    pub booking_ref: String,
    pub status: String,
    pub property: BookingProperty,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub same_day: bool,
    pub nights: i64,
    pub guest_count: i16,
    pub guest_name: String,
    pub notes: String,
    pub total_minor: i64,
    pub currency: String,
    pub experiences: Vec<BookingExperience>,
    pub experiences_pending: bool,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub hold_expires_at: Option<OffsetDateTime>,
    pub payment: BookingPayment,
    pub cancelled_by: Option<String>,
    pub cancel_reason: String,
    pub can_cancel: bool,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub confirmed_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub cancelled_at: Option<OffsetDateTime>,
}
