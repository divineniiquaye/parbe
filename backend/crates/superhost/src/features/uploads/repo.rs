use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{UploadEntity, UploadKind};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UploadRow {
    pub id: Uuid,
    pub entity_type: UploadEntity,
    pub entity_id: Uuid,
    pub kind: UploadKind,
    pub url: String,
    pub pathname: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub original_name: String,
    pub caption: String,
    pub uploaded_by: Uuid,
    pub uploaded_by_name: String,
    pub is_public: bool,
    pub position: i32,
    pub created_at: OffsetDateTime,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    entity_type: UploadEntity,
    entity_id: Uuid,
) -> sqlx::Result<Vec<UploadRow>> {
    sqlx::query_as(
        "SELECT up.id, up.entity_type, up.entity_id, up.kind, up.url, up.pathname,
                up.content_type, up.size_bytes, up.original_name, up.caption, up.is_public,
                up.position, up.uploaded_by, u.name AS uploaded_by_name, up.created_at
           FROM app.uploads up JOIN app.users u ON u.id = up.uploaded_by
          WHERE up.org_id = $1 AND up.entity_type = $2 AND up.entity_id = $3
          ORDER BY (up.entity_type = 'property' AND up.is_public) DESC,
                   CASE WHEN up.entity_type = 'property' THEN up.position END,
                   up.created_at DESC, up.id DESC",
    )
    .bind(org_id)
    .bind(entity_type)
    .bind(entity_id)
    .fetch_all(ex)
    .await
}

pub async fn count_images(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.uploads
          WHERE org_id = $1 AND entity_type = 'property' AND entity_id = $2 AND kind = 'image'",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_one(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<UploadRow>> {
    sqlx::query_as(
        "SELECT up.id, up.entity_type, up.entity_id, up.kind, up.url, up.pathname,
                up.content_type, up.size_bytes, up.original_name, up.caption, up.is_public,
                up.position, up.uploaded_by, u.name AS uploaded_by_name, up.created_at
           FROM app.uploads up JOIN app.users u ON u.id = up.uploaded_by
          WHERE up.org_id = $1 AND up.id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub struct NewUpload<'a> {
    pub entity_type: UploadEntity,
    pub entity_id: Uuid,
    pub kind: UploadKind,
    pub url: &'a str,
    pub pathname: &'a str,
    pub content_type: &'a str,
    pub size_bytes: i64,
    pub original_name: &'a str,
    pub caption: &'a str,
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    uploaded_by: Uuid,
    u: &NewUpload<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.uploads (org_id, entity_type, entity_id, kind, url, pathname, content_type,
                                  size_bytes, original_name, caption, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id",
    )
    .bind(org_id)
    .bind(u.entity_type)
    .bind(u.entity_id)
    .bind(u.kind)
    .bind(u.url)
    .bind(u.pathname)
    .bind(u.content_type)
    .bind(u.size_bytes)
    .bind(u.original_name)
    .bind(u.caption)
    .bind(uploaded_by)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    caption: &str,
    is_public: bool,
    position: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.uploads SET caption = $3, is_public = $4, position = $5
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(caption)
    .bind(is_public)
    .bind(position)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn delete(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app.uploads WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .execute(ex)
        .await
        .map(|_| ())
}
