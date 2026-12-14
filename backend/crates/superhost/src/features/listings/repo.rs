use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{Channel, IcalSyncStatus, ListingStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ListingRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub channel: Channel,
    pub title: String,
    pub external_url: Option<String>,
    pub nightly_price_minor: i64,
    pub currency: String,
    pub status: ListingStatus,
    pub ical_import_url: Option<String>,
    pub ical_export_token: String,
    pub last_synced_at: Option<OffsetDateTime>,
    pub last_sync_status: Option<IcalSyncStatus>,
    pub last_sync_error: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

macro_rules! listing_select {
    ($tail:literal) => {
        concat!(
            "SELECT l.id, l.property_id, p.name AS property_name, l.channel, l.title,
                    l.external_url, l.nightly_price_minor, l.currency, l.status, l.ical_import_url,
                    l.ical_export_token, l.last_synced_at, l.last_sync_status, l.last_sync_error,
                    l.created_at, l.updated_at
               FROM app.listings l
               JOIN app.properties p ON p.id = l.property_id AND p.org_id = l.org_id ",
            $tail
        )
    };
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Option<Uuid>,
) -> sqlx::Result<Vec<ListingRow>> {
    sqlx::query_as(listing_select!(
        "WHERE l.org_id = $1 AND ($2::uuid IS NULL OR l.property_id = $2)
          ORDER BY p.name, l.created_at, l.id"
    ))
    .bind(org_id)
    .bind(property_id)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ListingRow>> {
    sqlx::query_as(listing_select!("WHERE l.org_id = $1 AND l.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ListingRow>> {
    sqlx::query_as(listing_select!(
        "WHERE l.org_id = $1 AND l.id = $2 FOR UPDATE OF l"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    v: &super::dto::ListingValues,
    export_token: &str,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, external_url, nightly_price_minor,
                                   currency, status, ical_import_url, ical_export_token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(v.channel)
    .bind(&v.title)
    .bind(&v.external_url)
    .bind(v.nightly_price_minor)
    .bind(&v.currency)
    .bind(v.status)
    .bind(&v.ical_import_url)
    .bind(export_token)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    v: &super::dto::ListingValues,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.listings SET channel = $3, title = $4, external_url = $5, nightly_price_minor = $6,
                currency = $7, status = $8, ical_import_url = $9
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(v.channel)
    .bind(&v.title)
    .bind(&v.external_url)
    .bind(v.nightly_price_minor)
    .bind(&v.currency)
    .bind(v.status)
    .bind(&v.ical_import_url)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn set_export_token(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    token: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE app.listings SET ical_export_token = $3 WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .bind(token)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn delete(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app.listings WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn has_live_reservations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.reservations
                         WHERE org_id = $1 AND listing_id = $2 AND status <> 'cancelled')",
    )
    .bind(org_id)
    .bind(id)
    .fetch_one(ex)
    .await
}

pub async fn org_default_currency(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT default_currency::text FROM app.organizations WHERE id = $1")
        .bind(org_id)
        .fetch_one(ex)
        .await
}

pub async fn property_of(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    listing_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT property_id FROM app.listings WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(listing_id)
        .fetch_optional(ex)
        .await
}
