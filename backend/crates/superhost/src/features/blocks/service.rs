use serde_json::json;
use sqlx::PgPool;
use superhost_domain::ApiError;
use superhost_domain::FieldErrors;
use superhost_domain::dates::{format_date, parse_date};
use time::Date;
use uuid::Uuid;

use super::dto::{BlockInput, BlockQuery, BlockView};
use super::error;
use super::repo::{self, BlockRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::calendar_guard::{self, Span};
use crate::enums::{CalendarSource, MemberRole};
use crate::error::AppError;
use crate::features::listings;

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
const READERS: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: BlockQuery,
) -> Result<Vec<BlockView>, AppError> {
    require_role(actor, READERS)?;
    let from = optional_date(query.from.as_deref(), "from")?;
    let to = optional_date(query.to.as_deref(), "to")?;
    let rows = repo::list(db, actor.org_id, query.property_id, from, to).await?;
    Ok(rows.into_iter().map(view).collect())
}

pub async fn create(db: &PgPool, actor: &Actor, input: BlockInput) -> Result<BlockView, AppError> {
    require_role(actor, WRITERS)?;
    let values = input.validate()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let property_id = listings::service::property_of(&mut tx, org, values.listing_id).await?;
    calendar_guard::lock_active_property(&mut tx, org, property_id).await?;
    calendar_guard::ensure_free(
        &mut tx,
        org,
        property_id,
        Span {
            start: values.starts_on,
            end: values.ends_on,
        },
        None,
    )
    .await?;
    let id = repo::insert(&mut *tx, org, property_id, &values, actor.user_id).await?;
    let row = repo::get(&mut *tx, org, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "block.create",
            entity_type: "block",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(row))
}

pub async fn delete(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let row = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if row.source == CalendarSource::Ical {
        return Err(error::ical_managed());
    }
    let before = snapshot(&row);
    repo::delete(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "block.delete",
            entity_type: "block",
            entity_id: Some(id),
            before: Some(before),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn optional_date(raw: Option<&str>, key: &str) -> Result<Option<Date>, AppError> {
    match raw {
        None => Ok(None),
        Some(text) => parse_date(text).map(Some).ok_or_else(|| {
            let mut fields = FieldErrors::new();
            fields.add(key, "must be a date YYYY-MM-DD");
            AppError::from(ApiError::fields(fields))
        }),
    }
}

fn snapshot(row: &BlockRow) -> serde_json::Value {
    json!({
        "startsOn": format_date(row.starts_on),
        "endsOn": format_date(row.ends_on),
        "reason": row.reason,
    })
}

fn view(row: BlockRow) -> BlockView {
    BlockView {
        id: row.id,
        property_id: row.property_id,
        listing_id: row.listing_id,
        source: row.source,
        external_uid: row.external_uid,
        starts_on: row.starts_on,
        ends_on: row.ends_on,
        reason: row.reason,
        created_at: row.created_at,
    }
}
