use serde::Serialize;
use superhost_domain::dates::ser;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalSyncResult {
    pub listing_id: Uuid,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub synced_at: OffsetDateTime,
    pub reservations_created: i64,
    pub reservations_updated: i64,
    pub reservations_cancelled: i64,
    pub blocks_created: i64,
    pub blocks_deleted: i64,
    pub conflicts: Vec<SyncConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflict {
    pub uid: String,
    #[serde(serialize_with = "ser::date::serialize")]
    pub start: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub end: Date,
    pub reason: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SyncCounts {
    pub reservations_created: i64,
    pub reservations_updated: i64,
    pub reservations_cancelled: i64,
    pub blocks_created: i64,
    pub blocks_deleted: i64,
}
