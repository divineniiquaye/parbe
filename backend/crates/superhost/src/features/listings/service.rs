use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_domain::{ApiError, ids};
use uuid::Uuid;

use super::dto::{ListingInput, ListingPatch, ListingValues, ListingView};
use super::error;
use super::repo::{self, ListingRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::{is_owner_or_manager, require_role};
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::properties;

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn property_of(
    conn: &mut PgConnection,
    org_id: Uuid,
    listing_id: Uuid,
) -> Result<Uuid, AppError> {
    repo::property_of(&mut *conn, org_id, listing_id)
        .await?
        .ok_or_else(not_found)
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    property_id: Option<Uuid>,
) -> Result<Vec<ListingView>, AppError> {
    let rows = repo::list(db, actor.org_id, property_id).await?;
    let see_ical = is_owner_or_manager(actor.role);
    Ok(rows.into_iter().map(|r| view(r, see_ical)).collect())
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<ListingView, AppError> {
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    Ok(view(row, is_owner_or_manager(actor.role)))
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: ListingInput,
) -> Result<ListingView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;
    let default_currency = repo::org_default_currency(db, org).await?;
    let values = input.validate(&default_currency)?;

    let mut tx = db.begin().await?;
    properties::service::ensure_active(&mut tx, org, input.property_id).await?;
    let token = ids::new_export_token();
    let id = repo::insert(&mut *tx, org, input.property_id, &values, &token).await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "listing.create",
            entity_type: "listing",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(row, true))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: ListingPatch,
) -> Result<ListingView, AppError> {
    require_role(actor, WRITERS)?;
    let patch = input.validate()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let values = merge(values_of(&before), patch);
    repo::update(&mut *tx, org, id, &values).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "listing.update",
            entity_type: "listing",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(after, true))
}

pub async fn delete(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if repo::has_live_reservations(&mut *tx, org, id).await? {
        return Err(error::has_reservations());
    }
    repo::delete(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "listing.delete",
            entity_type: "listing",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn rotate_token(db: &PgPool, actor: &Actor, id: Uuid) -> Result<ListingView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let fresh = ids::new_export_token();
    repo::set_export_token(&mut *tx, org, id, &fresh).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "listing.rotate_token",
            entity_type: "listing",
            entity_id: Some(id),
            before: Some(json!({ "icalExportToken": before.ical_export_token })),
            after: Some(json!({ "icalExportToken": fresh })),
        },
    )
    .await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(view(after, true))
}

fn values_of(row: &ListingRow) -> ListingValues {
    ListingValues {
        channel: row.channel,
        title: row.title.clone(),
        external_url: row.external_url.clone(),
        nightly_price_minor: row.nightly_price_minor,
        currency: row.currency.clone(),
        status: row.status,
        ical_import_url: row.ical_import_url.clone(),
    }
}

fn merge(base: ListingValues, patch: super::dto::ListingPatchValues) -> ListingValues {
    ListingValues {
        channel: patch.channel.unwrap_or(base.channel),
        title: patch.title.unwrap_or(base.title),
        external_url: patch.external_url.unwrap_or(base.external_url),
        nightly_price_minor: patch
            .nightly_price_minor
            .unwrap_or(base.nightly_price_minor),
        currency: patch.currency.unwrap_or(base.currency),
        status: patch.status.unwrap_or(base.status),
        ical_import_url: patch.ical_import_url.unwrap_or(base.ical_import_url),
    }
}

fn snapshot(row: &ListingRow) -> Value {
    json!({
        "channel": row.channel,
        "title": row.title,
        "externalUrl": row.external_url,
        "nightlyPriceMinor": row.nightly_price_minor,
        "currency": row.currency,
        "status": row.status,
        "icalImportUrl": row.ical_import_url,
    })
}

fn view(row: ListingRow, see_ical: bool) -> ListingView {
    let export_path = format!("/v1/public/ical/{}.ics", row.ical_export_token);
    ListingView {
        id: row.id,
        property_id: row.property_id,
        property_name: row.property_name,
        channel: row.channel,
        title: row.title,
        external_url: row.external_url,
        nightly_price_minor: row.nightly_price_minor,
        currency: row.currency,
        status: row.status,
        ical_import_url: if see_ical { row.ical_import_url } else { None },
        ical_export_path: see_ical.then_some(export_path),
        last_synced_at: row.last_synced_at,
        last_sync_status: row.last_sync_status,
        last_sync_error: row.last_sync_error,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}
