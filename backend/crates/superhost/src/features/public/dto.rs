use crate::enums::{PropertyKind, SpaceType};
use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::{Date, Time};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub email_codes: bool,
    pub sms_codes: bool,
    pub sms_code_countries: Vec<String>,
    pub bookings: bool,
    pub push: Option<PushCapability>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushCapability {
    pub app_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLocation {
    pub neighbourhood: String,
    pub city: String,
    pub region: String,
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPhoto {
    pub url: String,
    pub caption: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicRating {
    pub average: f64,
    pub count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicCategories {
    pub cleanliness: f64,
    pub accuracy: f64,
    pub communication: f64,
    pub location: f64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPropertyRating {
    pub average: f64,
    pub count: i64,
    pub categories: PublicCategories,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPropertySummary {
    pub slug: String,
    pub kind: PropertyKind,
    pub space_type: Option<SpaceType>,
    pub title: String,
    pub summary: String,
    pub location: PublicLocation,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub max_guests: i16,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub cover_photo: Option<PublicPhoto>,
    pub rating: Option<PublicRating>,
    pub badge: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProperty {
    pub slug: String,
    pub kind: PropertyKind,
    pub space_type: Option<SpaceType>,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub location: PublicLocation,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub half_bathrooms: i16,
    pub max_guests: i16,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_in_time: Time,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_out_time: Time,
    pub amenities: Vec<String>,
    pub house_rules: String,
    pub min_nights: i16,
    pub max_nights: i16,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub photos: Vec<PublicPhoto>,
    pub rating: Option<PublicPropertyRating>,
    pub badge: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicDay {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicAvailability {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub days: Vec<PublicDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteLineItem {
    pub kind: &'static str,
    pub label: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotePayment {
    pub required: bool,
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub available: bool,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub nights: i64,
    pub guests: i16,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub line_items: Vec<QuoteLineItem>,
    pub total_minor: i64,
    pub payment: QuotePayment,
    pub problems: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropertySort {
    Recommended,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StayQuery {
    pub check_in: Option<String>,
    pub check_out: Option<String>,
    pub guests: Option<i16>,
    pub kind: Option<PropertyKind>,
    pub sort: Option<PropertySort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicReviewView {
    pub display_name: String,
    pub stay_month: String,
    pub overall: i16,
    pub comment: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicReviewQuery {
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}
