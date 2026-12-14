use serde::{Deserialize, Serialize};
use superhost_domain::FieldErrors;
use superhost_domain::dates::{parse_date, ser};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{CleaningKind, CleaningStatus};
use crate::error::AppError;
use crate::extract::double_option;
use crate::features::properties::dto::{Access, Address};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyRef {
    pub id: Uuid,
    pub name: String,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_in_time: time::Time,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_out_time: time::Time,
    pub address: Address,
    pub access: Access,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub id: Uuid,
    pub position: i32,
    pub label: String,
    pub done: bool,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub done_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleaningTaskView {
    pub id: Uuid,
    pub kind: CleaningKind,
    pub status: CleaningStatus,
    #[serde(serialize_with = "ser::date::serialize")]
    pub scheduled_for: Date,
    pub property: PropertyRef,
    pub reservation_id: Option<Uuid>,
    #[serde(serialize_with = "ser::date_opt::serialize")]
    pub next_check_in: Option<Date>,
    pub assignee: Option<UserRef>,
    pub notes: String,
    pub issue_note: String,
    pub items: Vec<ItemView>,
    pub progress: Progress,
    pub photo_count: i64,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub completed_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TaskCreate {
    pub property_id: Uuid,
    pub scheduled_for: String,
    pub assignee_user_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TaskPatch {
    pub scheduled_for: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub assignee_user_id: Option<Option<Uuid>>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StatusInput {
    pub status: CleaningStatus,
    pub issue_note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ItemPatch {
    pub done: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub status: Option<CleaningStatus>,
    pub property_id: Option<Uuid>,
    pub assignee: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

pub fn parse_day(raw: &str, key: &str) -> Result<Date, AppError> {
    parse_date(raw).ok_or_else(|| {
        let mut fields = FieldErrors::new();
        fields.add(key, "must be a date YYYY-MM-DD");
        AppError::from(superhost_domain::ApiError::fields(fields))
    })
}
