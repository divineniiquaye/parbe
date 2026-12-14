use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{Channel, ReservationStatus};
use crate::features::cleaning::dto::CleaningTaskView;
use crate::features::guests::RestrictionKind;
use crate::features::maintenance::dto::TicketView;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardQuery {
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationSummary {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub channel: Channel,
    pub guest_name: String,
    pub guest_count: i16,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub status: ReservationStatus,
    pub guest_restriction: Option<RestrictionKind>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRequest {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub guest_name: String,
    pub guest_count: i16,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_in: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub check_out: Date,
    pub booking_ref: String,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub hold_expires_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRequests {
    pub count: i64,
    pub items: Vec<PendingRequest>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleaningsDue {
    pub count: i64,
    pub items: Vec<CleaningTaskView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenTickets {
    pub count: i64,
    pub urgent: i64,
    pub items: Vec<TicketView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Occupancy {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub booked_nights: i64,
    pub available_nights: i64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardView {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub check_ins: Vec<ReservationSummary>,
    pub check_outs: Vec<ReservationSummary>,
    pub cleanings_due: CleaningsDue,
    pub open_tickets: OpenTickets,
    pub occupancy: Option<Occupancy>,
    pub pending_requests: PendingRequests,
}
