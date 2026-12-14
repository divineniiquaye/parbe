use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::restrictions::RestrictionKind;
use crate::enums::{CalendarSource, CancelActor, PaymentStatus, ReservationStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuestKind {
    Registered,
    Contact,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestBase {
    pub id: String,
    pub kind: GuestKind,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub bookings: i64,
    pub completed_stays: i64,
    pub upcoming: i64,
    #[serde(serialize_with = "ser::date_opt::serialize")]
    pub last_stay_on: Option<Date>,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub first_seen_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub last_seen_at: OffsetDateTime,
    pub restriction: Option<RestrictionSummary>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LikelihoodSummary {
    pub score: i32,
    pub level: super::likelihood::LikelihoodLevel,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LikelihoodReasonView {
    pub code: &'static str,
    pub points: i32,
    pub text: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LikelihoodDetail {
    pub score: i32,
    pub level: super::likelihood::LikelihoodLevel,
    pub estimate: bool,
    pub reasons: Vec<LikelihoodReasonView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestSummary {
    #[serde(flatten)]
    pub base: GuestBase,
    pub likelihood: LikelihoodSummary,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestStats {
    pub nights: i64,
    pub cancellations: Cancellations,
    pub paid_spend: Vec<MoneyAmount>,
    pub refunded: Vec<MoneyAmount>,
    pub ratings_given: RatingsGiven,
    pub favourite_property: Option<FavouriteProperty>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cancellations {
    pub by_guest: i64,
    pub by_staff: i64,
    pub expired: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyAmount {
    pub currency: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingsGiven {
    pub count: i64,
    pub average: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavouriteProperty {
    pub id: Uuid,
    pub name: String,
    pub stays: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestReservation {
    pub id: Uuid,
    pub booking_ref: Option<String>,
    pub property_id: Uuid,
    pub property_name: String,
    pub source: CalendarSource,
    pub status: ReservationStatus,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub payment_status: PaymentStatus,
    pub cancelled_by: Option<CancelActor>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRef {
    pub id: Uuid,
    pub status: String,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub last_message_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestrictionSummary {
    pub id: Uuid,
    pub kind: RestrictionKind,
    #[serde(serialize_with = "ser::date_opt::serialize")]
    pub until_on: Option<Date>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestrictionView {
    pub id: Uuid,
    pub kind: RestrictionKind,
    #[serde(serialize_with = "ser::date_opt::serialize")]
    pub until_on: Option<Date>,
    pub reason: String,
    pub active: bool,
    pub created_by: UserRef,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub lifted_at: Option<OffsetDateTime>,
    pub lifted_by: Option<UserRef>,
    pub lift_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestrictionCreated {
    pub restriction: RestrictionView,
    pub affected_bookings: Vec<AffectedBooking>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectedBooking {
    pub id: Uuid,
    pub booking_ref: Option<String>,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    pub status: ReservationStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestDetail {
    #[serde(flatten)]
    pub base: GuestBase,
    pub stats: GuestStats,
    pub likelihood: LikelihoodDetail,
    pub reservations: Vec<GuestReservation>,
    pub restrictions: Vec<RestrictionView>,
    pub conversations: Vec<ConversationRef>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuestStatus {
    #[default]
    All,
    Active,
    Restricted,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuestSort {
    #[default]
    LastSeen,
    Bookings,
    Spend,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestQuery {
    pub q: Option<String>,
    pub status: Option<GuestStatus>,
    pub sort: Option<GuestSort>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RestrictionInput {
    pub kind: RestrictionKind,
    pub until_on: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LiftInput {
    pub reason: String,
}
