use serde::{Deserialize, Serialize};
use superhost_domain::{ApiError, Currency, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{TicketPriority, TicketStatus};
use crate::error::AppError;
use crate::extract::double_option;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyRef {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketView {
    pub id: Uuid,
    pub property: PropertyRef,
    pub title: String,
    pub description: String,
    pub priority: TicketPriority,
    pub status: TicketStatus,
    pub assignee: Option<UserRef>,
    pub vendor_name: String,
    pub cost_minor: Option<i64>,
    pub cost_currency: Option<String>,
    pub reported_by: UserRef,
    pub cleaning_task_id: Option<Uuid>,
    pub comment_count: i64,
    pub photo_count: i64,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub resolved_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentView {
    pub id: Uuid,
    pub author: UserRef,
    pub body: String,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketDetail {
    pub ticket: TicketView,
    pub comments: Vec<CommentView>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TicketCreate {
    pub property_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<TicketPriority>,
    pub assignee_user_id: Option<Uuid>,
    pub vendor_name: Option<String>,
    pub cost_minor: Option<i64>,
    pub cost_currency: Option<String>,
    pub cleaning_task_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TicketPatch {
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<TicketPriority>,
    pub status: Option<TicketStatus>,
    #[serde(default, deserialize_with = "double_option")]
    pub assignee_user_id: Option<Option<Uuid>>,
    pub vendor_name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub cost_minor: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub cost_currency: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub cleaning_task_id: Option<Option<Uuid>>,
}

impl TicketPatch {
    pub fn touches_beyond_assignee_scope(&self) -> bool {
        self.title.is_some()
            || self.description.is_some()
            || self.priority.is_some()
            || self.assignee_user_id.is_some()
            || self.cleaning_task_id.is_some()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CommentInput {
    pub body: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketQuery {
    pub status: Option<TicketStatus>,
    pub priority: Option<TicketPriority>,
    pub property_id: Option<Uuid>,
    pub assignee: Option<String>,
    pub open: Option<bool>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

pub fn validate_cost(
    minor: Option<i64>,
    currency: Option<&str>,
) -> Result<Option<(i64, String)>, AppError> {
    let mut fields = FieldErrors::new();
    let pair = match (minor, currency) {
        (None, None) => None,
        (Some(amount), Some(code)) => {
            if amount < 0 {
                fields.add("costMinor", "must be zero or more (minor units)");
            }
            match Currency::parse(code) {
                Ok(c) => Some((amount, c.as_str().to_owned())),
                Err(_) => {
                    fields.add("costCurrency", "must be an ISO 4217 code such as USD");
                    None
                }
            }
        }
        _ => {
            return Err(super::error::cost_pair_required());
        }
    };
    fields.into_result().map_err(AppError::from)?;
    Ok(pair)
}

pub fn check_title(raw: &str) -> Result<String, AppError> {
    let title = raw.trim();
    if (1..=200).contains(&title.chars().count()) {
        Ok(title.to_owned())
    } else {
        let mut fields = FieldErrors::new();
        fields.add("title", "must be 1-200 characters");
        Err(ApiError::fields(fields).into())
    }
}

pub fn check_body(raw: &str) -> Result<String, AppError> {
    let body = raw.trim();
    if (1..=5000).contains(&body.chars().count()) {
        Ok(body.to_owned())
    } else {
        let mut fields = FieldErrors::new();
        fields.add("body", "must be 1-5000 characters");
        Err(ApiError::fields(fields).into())
    }
}

pub fn check_description(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() <= 5000 {
        Ok(raw.trim().to_owned())
    } else {
        let mut fields = FieldErrors::new();
        fields.add("description", "must be at most 5000 characters");
        Err(ApiError::fields(fields).into())
    }
}

pub fn check_vendor(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() <= 200 {
        Ok(raw.trim().to_owned())
    } else {
        let mut fields = FieldErrors::new();
        fields.add("vendorName", "must be at most 200 characters");
        Err(ApiError::fields(fields).into())
    }
}
