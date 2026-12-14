use serde_json::json;
use sqlx::PgPool;
use superhost_domain::ApiError;
use uuid::Uuid;

use super::dto::{
    UploadInput, UploadPatch, UploadView, UserRef, check_blob_url, check_pathname, classify,
    entity_name,
};
use super::error::invalid;
use super::repo::{self, NewUpload, UploadRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{MemberRole, UploadEntity, UploadKind};
use crate::error::AppError;
use crate::features::{cleaning, listings, maintenance, properties};

const MAX_PROPERTY_PHOTOS: i64 = 10;

fn not_found() -> AppError {
    ApiError::not_found().into()
}

fn is_writer(actor: &Actor) -> bool {
    matches!(
        actor.role,
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager
    )
}

async fn entity_visible(
    db: &PgPool,
    actor: &Actor,
    entity: UploadEntity,
    id: Uuid,
) -> Result<bool, AppError> {
    let result = match entity {
        UploadEntity::Property => properties::service::get(db, actor, id).await.map(|_| ()),
        UploadEntity::Listing => listings::service::get(db, actor, id).await.map(|_| ()),
        UploadEntity::CleaningTask => cleaning::service::get(db, actor, id).await.map(|_| ()),
        UploadEntity::MaintenanceTicket => {
            maintenance::service::get(db, actor, id).await.map(|_| ())
        }
    };
    match result {
        Ok(()) => Ok(true),
        Err(AppError::Api(err)) if err.status == 404 => Ok(false),
        Err(err) => Err(err),
    }
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    entity: UploadEntity,
    id: Uuid,
) -> Result<Vec<UploadView>, AppError> {
    if !entity_visible(db, actor, entity, id).await? {
        return Err(not_found());
    }
    let rows = repo::list(db, actor.org_id, entity, id).await?;
    Ok(rows.into_iter().map(view).collect())
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: UploadInput,
) -> Result<UploadView, AppError> {
    // Support reads the files of the entities it may read but never adds one (`api.md` §21.1).
    if actor.role == MemberRole::Support {
        return Err(ApiError::forbidden().into());
    }
    let org = actor.org_id;
    // Properties and listings are managed by owners and managers. Other entities follow their own visibility.
    if matches!(
        input.entity_type,
        UploadEntity::Property | UploadEntity::Listing
    ) {
        require_role(
            actor,
            &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager],
        )?;
    }
    check_pathname(
        &input.pathname,
        org,
        entity_name(input.entity_type),
        input.entity_id,
    )?;
    check_blob_url(&input.url, &input.pathname)?;
    let (kind, limit) = classify(&input.content_type).ok_or_else(|| {
        invalid(
            "contentType",
            "must be a JPEG, PNG, WebP, HEIC image or a PDF",
        )
    })?;
    if input.size_bytes <= 0 || input.size_bytes > limit {
        return Err(invalid(
            "sizeBytes",
            "is larger than the allowed size for this file type",
        ));
    }
    let original = input
        .original_name
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_owned();
    if original.chars().count() > 255 {
        return Err(invalid("originalName", "must be at most 255 characters"));
    }
    let caption = input.caption.as_deref().unwrap_or("").trim().to_owned();
    if caption.chars().count() > 500 {
        return Err(invalid("caption", "must be at most 500 characters"));
    }
    if !entity_visible(db, actor, input.entity_type, input.entity_id).await? {
        return Err(not_found());
    }

    let mut tx = db.begin().await?;
    if kind == UploadKind::Image && input.entity_type == UploadEntity::Property {
        let images = repo::count_images(&mut *tx, org, input.entity_id).await?;
        if images >= MAX_PROPERTY_PHOTOS {
            return Err(ApiError::business_rule(
                "photo_limit",
                format!("A property can have at most {MAX_PROPERTY_PHOTOS} photos."),
            )
            .into());
        }
    }
    let id = repo::insert(
        &mut *tx,
        org,
        actor.user_id,
        &NewUpload {
            entity_type: input.entity_type,
            entity_id: input.entity_id,
            kind,
            url: &input.url,
            pathname: &input.pathname,
            content_type: &input.content_type,
            size_bytes: input.size_bytes,
            original_name: &original,
            caption: &caption,
        },
    )
    .await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "upload.create",
            entity_type: "upload",
            entity_id: Some(id),
            before: None,
            after: Some(json!({
                "entityType": entity_name(row.entity_type),
                "entityId": row.entity_id,
                "url": row.url,
                "contentType": row.content_type,
                "sizeBytes": row.size_bytes,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(row))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    patch: UploadPatch,
) -> Result<UploadView, AppError> {
    let org = actor.org_id;
    let row = repo::get(db, org, id).await?.ok_or_else(not_found)?;
    ensure_may_change(db, actor, &row).await?;
    if !patch.changes_anything() {
        return Ok(view(row));
    }

    let caption = match patch.caption {
        Some(raw) => {
            let caption = raw.trim().to_owned();
            if caption.chars().count() > 500 {
                return Err(invalid("caption", "must be at most 500 characters"));
            }
            caption
        }
        None => row.caption.clone(),
    };
    let is_public = patch.is_public.unwrap_or(row.is_public);
    let eligible = row.kind == UploadKind::Image && row.entity_type == UploadEntity::Property;
    if patch.is_public == Some(true) && !eligible {
        return Err(ApiError::business_rule(
            "not_public_eligible",
            "Only a photo of a home can be shown on the website.",
        )
        .into());
    }
    let position = patch.position.unwrap_or(row.position);
    if !(0..=999).contains(&position) {
        return Err(invalid("position", "must be between 0 and 999"));
    }

    let mut tx = db.begin().await?;
    repo::update(&mut *tx, org, id, &caption, is_public, position).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "upload.update",
            entity_type: "upload",
            entity_id: Some(id),
            before: Some(json!({
                "caption": row.caption,
                "isPublic": row.is_public,
                "position": row.position,
            })),
            after: Some(json!({
                "caption": caption,
                "isPublic": is_public,
                "position": position,
            })),
        },
    )
    .await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(view(after))
}

pub async fn delete(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(Uuid, String), AppError> {
    let org = actor.org_id;
    let row = repo::get(db, org, id).await?.ok_or_else(not_found)?;
    ensure_may_change(db, actor, &row).await?;

    let mut tx = db.begin().await?;
    repo::delete(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "upload.delete",
            entity_type: "upload",
            entity_id: Some(id),
            before: Some(json!({
                "entityType": entity_name(row.entity_type),
                "entityId": row.entity_id,
                "url": row.url,
            })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((id, row.url))
}

async fn ensure_may_change(db: &PgPool, actor: &Actor, row: &UploadRow) -> Result<(), AppError> {
    if actor.role == MemberRole::Support {
        return Err(ApiError::forbidden().into());
    }
    if is_writer(actor) {
        return Ok(());
    }
    if !entity_visible(db, actor, row.entity_type, row.entity_id).await? {
        return Err(not_found());
    }
    if row.uploaded_by == actor.user_id {
        Ok(())
    } else {
        Err(ApiError::forbidden().into())
    }
}

pub fn view(row: UploadRow) -> UploadView {
    UploadView {
        id: row.id,
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        kind: row.kind,
        url: row.url,
        pathname: row.pathname,
        content_type: row.content_type,
        size_bytes: row.size_bytes,
        original_name: row.original_name,
        caption: row.caption,
        is_public: row.is_public,
        position: row.position,
        uploaded_by: UserRef {
            user_id: row.uploaded_by,
            name: row.uploaded_by_name,
        },
        created_at: row.created_at,
    }
}
