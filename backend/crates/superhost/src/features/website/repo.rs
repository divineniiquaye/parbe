use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::ListingStatus;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebsiteRow {
    pub property_id: Uuid,
    pub slug: Option<String>,
    pub published_at: Option<OffsetDateTime>,
    pub archived_at: Option<OffsetDateTime>,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub neighbourhood: String,
    pub min_nights: i16,
    pub max_nights: i16,
    pub public_photo_count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DirectListingRow {
    pub id: Uuid,
    pub status: ListingStatus,
    pub nightly_price_minor: i64,
    pub currency: String,
}

macro_rules! website_select {
    ($tail:literal) => {
        concat!(
            "SELECT p.id AS property_id, p.slug, p.published_at, p.archived_at,
                    p.public_title AS title, p.public_summary AS summary,
                    p.public_description AS description, p.neighbourhood,
                    p.min_nights, p.max_nights,
                    (SELECT count(*) FROM app.uploads u
                      WHERE u.org_id = p.org_id AND u.entity_type = 'property'
                        AND u.entity_id = p.id AND u.kind = 'image' AND u.is_public)
                      AS public_photo_count
               FROM app.properties p ",
            $tail
        )
    };
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Option<WebsiteRow>> {
    sqlx::query_as(website_select!("WHERE p.org_id = $1 AND p.id = $2"))
        .bind(org_id)
        .bind(property_id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Option<WebsiteRow>> {
    sqlx::query_as(website_select!(
        "WHERE p.org_id = $1 AND p.id = $2 FOR UPDATE"
    ))
    .bind(org_id)
    .bind(property_id)
    .fetch_optional(ex)
    .await
}

pub async fn direct_listings(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Vec<DirectListingRow>> {
    sqlx::query_as(
        "SELECT id, status, nightly_price_minor, currency FROM app.listings
          WHERE org_id = $1 AND property_id = $2 AND channel = 'direct'
          ORDER BY created_at, id",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_all(ex)
    .await
}

pub async fn slug_taken(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    slug: &str,
    except_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.properties
                         WHERE org_id = $1 AND slug = $2 AND id <> $3)",
    )
    .bind(org_id)
    .bind(slug)
    .bind(except_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone)]
pub struct WebsiteValues {
    pub slug: Option<String>,
    pub published: bool,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub neighbourhood: String,
    pub min_nights: i16,
    pub max_nights: i16,
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    v: &WebsiteValues,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.properties SET
             slug = $3,
             published_at = CASE WHEN $4 THEN COALESCE(published_at, now()) ELSE NULL END,
             public_title = $5, public_summary = $6, public_description = $7,
             neighbourhood = $8, min_nights = $9, max_nights = $10
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(&v.slug)
    .bind(v.published)
    .bind(&v.title)
    .bind(&v.summary)
    .bind(&v.description)
    .bind(&v.neighbourhood)
    .bind(v.min_nights)
    .bind(v.max_nights)
    .execute(ex)
    .await
    .map(|_| ())
}
