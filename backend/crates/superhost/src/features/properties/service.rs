use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_domain::{ApiError, FieldErrors};
use uuid::Uuid;

use super::dto::{
    Access, Address, ChecklistInput, ChecklistItemView, PropertyInput, PropertyPatch, PropertyView,
};
use super::error;
use super::repo;
use super::repo::{PropertyRow, PropertyValues};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::{can_view_property_secrets, require_role};
use crate::enums::{MemberRole, PropertyKind, SpaceType};
use crate::error::AppError;

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    include_archived: bool,
) -> Result<Vec<PropertyView>, AppError> {
    let rows = repo::list(db, actor.org_id, include_archived).await?;
    Ok(rows
        .into_iter()
        .map(|row| view(row, Access::hidden()))
        .collect())
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<PropertyView, AppError> {
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    let visible = can_view_property_secrets(db, actor, id).await?;
    let access = vault(&row, visible);
    Ok(view(row, access))
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: PropertyInput,
) -> Result<PropertyView, AppError> {
    require_role(actor, WRITERS)?;
    let patch = input.validate(true)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let timezone = repo::org_timezone(&mut *tx, org).await?;
    let values = merge(defaults(&timezone), patch);
    ensure_space_hours(&values)?;
    let id = repo::insert(&mut *tx, org, &values).await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "property.create",
            entity_type: "property",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    let access = vault(&row, true);
    Ok(view(row, access))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: PropertyInput,
) -> Result<PropertyView, AppError> {
    require_role(actor, WRITERS)?;
    let patch = input.validate(false)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let values = merge(values_of(&before), patch);
    ensure_space_hours(&values)?;
    repo::update(&mut *tx, org, id, &values).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "property.update",
            entity_type: "property",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    let access = vault(&after, true);
    Ok(view(after, access))
}

pub async fn archive(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if before.archived_at.is_none() {
        repo::archive(&mut *tx, org, id).await?;
        audit::write(
            &mut tx,
            org,
            Some(actor.user_id),
            Change {
                action: "property.archive",
                entity_type: "property",
                entity_id: Some(id),
                before: Some(json!({ "archived": false })),
                after: Some(json!({ "archived": true })),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn get_checklist(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
) -> Result<Vec<ChecklistItemView>, AppError> {
    repo::archived_state(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    let rows = repo::checklist(db, actor.org_id, id).await?;
    Ok(rows.into_iter().map(checklist_view).collect())
}

pub async fn replace_checklist(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: ChecklistInput,
) -> Result<Vec<ChecklistItemView>, AppError> {
    require_role(actor, WRITERS)?;
    let labels = input.validated_labels()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let before: Vec<String> = repo::checklist(&mut *tx, org, id)
        .await?
        .into_iter()
        .map(|item| item.label)
        .collect();
    repo::clear_checklist(&mut *tx, org, id).await?;
    for (position, label) in (0_i32..).zip(labels.iter()) {
        repo::insert_checklist_item(&mut *tx, org, id, position, label).await?;
    }
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "checklist.replace",
            entity_type: "property",
            entity_id: Some(id),
            before: Some(json!({ "items": before })),
            after: Some(json!({ "items": labels })),
        },
    )
    .await?;
    let rows = repo::checklist(&mut *tx, org, id).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(checklist_view).collect())
}

pub async fn ensure_active(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
) -> Result<(), AppError> {
    match repo::archived_state(&mut *conn, org_id, property_id).await? {
        None => Err(not_found()),
        Some(true) => Err(error::archived()),
        Some(false) => Ok(()),
    }
}

pub async fn ensure_exists(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
) -> Result<(), AppError> {
    repo::archived_state(&mut *conn, org_id, property_id)
        .await?
        .map(|_| ())
        .ok_or_else(not_found)
}

pub async fn max_guests(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
) -> Result<i16, AppError> {
    repo::max_guests(&mut *conn, org_id, property_id)
        .await?
        .ok_or_else(not_found)
}

fn defaults(timezone: &str) -> PropertyValues {
    use time::macros::time;
    PropertyValues {
        kind: PropertyKind::Apartment,
        space_type: None,
        name: String::new(),
        address_line1: String::new(),
        address_line2: String::new(),
        city: String::new(),
        region: String::new(),
        postal_code: String::new(),
        country_code: None,
        timezone: timezone.to_owned(),
        bedrooms: 1,
        bathrooms: 1,
        half_bathrooms: 0,
        max_guests: 2,
        check_in_time: time!(15:00),
        check_out_time: time!(11:00),
        wifi_name: String::new(),
        wifi_password: String::new(),
        door_code: String::new(),
        parking_info: String::new(),
        house_rules: String::new(),
        amenities: Vec::new(),
        notes: String::new(),
    }
}

fn values_of(row: &PropertyRow) -> PropertyValues {
    PropertyValues {
        kind: row.kind,
        space_type: row.space_type,
        name: row.name.clone(),
        address_line1: row.address_line1.clone(),
        address_line2: row.address_line2.clone(),
        city: row.city.clone(),
        region: row.region.clone(),
        postal_code: row.postal_code.clone(),
        country_code: row.country_code.clone(),
        timezone: row.timezone.clone(),
        bedrooms: row.bedrooms,
        bathrooms: row.bathrooms,
        half_bathrooms: row.half_bathrooms,
        max_guests: row.max_guests,
        check_in_time: row.check_in_time,
        check_out_time: row.check_out_time,
        wifi_name: row.wifi_name.clone(),
        wifi_password: row.wifi_password.clone(),
        door_code: row.door_code.clone(),
        parking_info: row.parking_info.clone(),
        house_rules: row.house_rules.clone(),
        amenities: row.amenities.clone(),
        notes: row.notes.clone(),
    }
}

fn merge(base: PropertyValues, patch: PropertyPatch) -> PropertyValues {
    let mut v = base;
    if let Some(name) = patch.name {
        v.name = name;
    }
    if let Some(kind) = patch.kind {
        v.kind = kind;
    }
    if let Some(space_type) = patch.space_type {
        v.space_type = Some(space_type);
    }
    // A space always has a kind; an apartment never carries one.
    if v.kind == PropertyKind::Space {
        v.space_type.get_or_insert(SpaceType::Other);
    } else {
        v.space_type = None;
    }
    if let Some(Address {
        line1,
        line2,
        city,
        region,
        postal_code,
        country_code,
    }) = patch.address
    {
        v.address_line1 = line1;
        v.address_line2 = line2;
        v.city = city;
        v.region = region;
        v.postal_code = postal_code;
        v.country_code = country_code;
    }
    if let Some(tz) = patch.timezone {
        v.timezone = tz;
    }
    if let Some(x) = patch.bedrooms {
        v.bedrooms = x;
    }
    if let Some(x) = patch.bathrooms {
        v.bathrooms = x;
    }
    if let Some(x) = patch.half_bathrooms {
        v.half_bathrooms = x;
    }
    if let Some(x) = patch.max_guests {
        v.max_guests = x;
    }
    if let Some(t) = patch.check_in_time {
        v.check_in_time = t;
    }
    if let Some(t) = patch.check_out_time {
        v.check_out_time = t;
    }
    if let Some(x) = patch.wifi_name {
        v.wifi_name = x;
    }
    // `Some(None)` is a clear (JSON null, api.md §0). The column is NOT NULL, so it stores "".
    if let Some(x) = patch.wifi_password {
        v.wifi_password = x.unwrap_or_default();
    }
    if let Some(x) = patch.door_code {
        v.door_code = x.unwrap_or_default();
    }
    if let Some(x) = patch.parking_info {
        v.parking_info = x;
    }
    if let Some(x) = patch.house_rules {
        v.house_rules = x;
    }
    if let Some(x) = patch.amenities {
        v.amenities = x;
    }
    if let Some(x) = patch.notes {
        v.notes = x;
    }
    v
}

fn vault(row: &PropertyRow, visible: bool) -> Access {
    if visible {
        Access {
            visible: true,
            wifi_password: Some(row.wifi_password.clone()),
            door_code: Some(row.door_code.clone()),
        }
    } else {
        Access::hidden()
    }
}

fn snapshot(row: &PropertyRow) -> Value {
    json!({
        "kind": row.kind,
        "spaceType": row.space_type,
        "name": row.name,
        "address": {
            "line1": row.address_line1,
            "line2": row.address_line2,
            "city": row.city,
            "region": row.region,
            "postalCode": row.postal_code,
            "countryCode": row.country_code,
        },
        "timezone": row.timezone,
        "bedrooms": row.bedrooms,
        "bathrooms": row.bathrooms,
        "halfBathrooms": row.half_bathrooms,
        "maxGuests": row.max_guests,
        "checkInTime": superhost_domain::dates::format_hhmm(row.check_in_time),
        "checkOutTime": superhost_domain::dates::format_hhmm(row.check_out_time),
        "wifiName": row.wifi_name,
        "wifiPassword": row.wifi_password,
        "doorCode": row.door_code,
        "parkingInfo": row.parking_info,
        "houseRules": row.house_rules,
        "amenities": row.amenities,
        "notes": row.notes,
        "archived": row.archived_at.is_some(),
    })
}

fn view(row: PropertyRow, access: Access) -> PropertyView {
    PropertyView {
        id: row.id,
        kind: row.kind,
        space_type: row.space_type,
        name: row.name.clone(),
        address: super::dto::address_of(&row),
        timezone: row.timezone.clone(),
        bedrooms: row.bedrooms,
        bathrooms: row.bathrooms,
        half_bathrooms: row.half_bathrooms,
        max_guests: row.max_guests,
        check_in_time: row.check_in_time,
        check_out_time: row.check_out_time,
        wifi_name: row.wifi_name.clone(),
        parking_info: row.parking_info.clone(),
        house_rules: row.house_rules.clone(),
        amenities: row.amenities.clone(),
        notes: row.notes.clone(),
        access,
        listing_count: row.listing_count,
        cover_photo_url: row.cover_photo_url.clone(),
        archived_at: row.archived_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn checklist_view(row: repo::ChecklistRow) -> ChecklistItemView {
    ChecklistItemView {
        id: row.id,
        position: row.position,
        label: row.label,
    }
}

fn ensure_space_hours(values: &PropertyValues) -> Result<(), AppError> {
    if values.kind == PropertyKind::Space && values.check_out_time <= values.check_in_time {
        let mut fields = FieldErrors::new();
        fields.add("checkOutTime", "must be after checkInTime for a space");
        return Err(ApiError::fields(fields).into());
    }
    Ok(())
}
