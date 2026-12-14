use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use super::dto::{AddonRow, ExperienceValues, PricingMode, QuoteStatus};
use crate::enums::ReservationStatus;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExperienceRow {
    pub id: Uuid,
    pub title: String,
    pub summary: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub image_url: Option<String>,
    pub position: i32,
    pub active: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

macro_rules! experience_select {
    ($tail:literal) => {
        concat!(
            "SELECT id, title, summary, pricing_mode, price_minor, currency, image_url, position,
                    active, created_at, updated_at
               FROM app.experiences ",
            $tail
        )
    };
}

pub async fn list(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<ExperienceRow>> {
    sqlx::query_as(experience_select!(
        "WHERE org_id = $1 ORDER BY position, title"
    ))
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn public_list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<ExperienceRow>> {
    sqlx::query_as(experience_select!(
        "WHERE org_id = $1 AND active ORDER BY position, title"
    ))
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ExperienceRow>> {
    sqlx::query_as(experience_select!("WHERE org_id = $1 AND id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ExperienceRow>> {
    sqlx::query_as(experience_select!(
        "WHERE org_id = $1 AND id = $2 FOR UPDATE"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn title_taken(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    title: &str,
    excluding: Option<Uuid>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.experiences
                         WHERE org_id = $1 AND lower(title) = lower(btrim($2))
                           AND ($3::uuid IS NULL OR id <> $3))",
    )
    .bind(org_id)
    .bind(title)
    .bind(excluding)
    .fetch_one(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    actor_user_id: Uuid,
    v: &ExperienceValues,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.experiences (org_id, title, summary, pricing_mode, price_minor, currency,
                                      image_url, position, active, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)
         RETURNING id",
    )
    .bind(org_id)
    .bind(&v.title)
    .bind(&v.summary)
    .bind(v.pricing_mode.as_str())
    .bind(v.price_minor)
    .bind(&v.currency)
    .bind(&v.image_url)
    .bind(v.position)
    .bind(v.active)
    .bind(actor_user_id)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    actor_user_id: Uuid,
    v: &ExperienceValues,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.experiences
            SET title = $3, summary = $4, pricing_mode = $5, price_minor = $6, currency = $7,
                image_url = $8, position = $9, active = $10, updated_by = $11
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(&v.title)
    .bind(&v.summary)
    .bind(v.pricing_mode.as_str())
    .bind(v.price_minor)
    .bind(&v.currency)
    .bind(&v.image_url)
    .bind(v.position)
    .bind(v.active)
    .bind(actor_user_id)
    .execute(ex)
    .await
    .map(|_| ())
}

// ---------------------------------------------------------------------------------------------
// The booking picker and the add-ons it writes (`data-model.md` §11.1 rules 1–3).
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SelectableRow {
    pub id: Uuid,
    pub title: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
}

pub async fn selectable(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<Vec<SelectableRow>> {
    sqlx::query_as(
        "SELECT id, title, pricing_mode, price_minor, currency
           FROM app.experiences
          WHERE org_id = $1 AND active AND id = ANY($2)
          ORDER BY id",
    )
    .bind(org_id)
    .bind(ids)
    .fetch_all(ex)
    .await
}

pub struct NewAddon<'a> {
    pub reservation_id: Uuid,
    pub experience_id: Uuid,
    pub title: &'a str,
    pub pricing_mode: PricingMode,
    pub unit_price_minor: Option<i64>,
    pub currency: &'a str,
    pub note: Option<&'a str>,
    pub quote_status: QuoteStatus,
}

pub async fn insert_addon(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    addon: &NewAddon<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.reservation_experiences
             (org_id, reservation_id, experience_id, title, pricing_mode, unit_price_minor,
              currency, note, quote_status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id",
    )
    .bind(org_id)
    .bind(addon.reservation_id)
    .bind(addon.experience_id)
    .bind(addon.title)
    .bind(addon.pricing_mode.as_str())
    .bind(addon.unit_price_minor)
    .bind(addon.currency)
    .bind(addon.note)
    .bind(addon.quote_status.as_str())
    .fetch_one(ex)
    .await
}

pub async fn addons_for(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_ids: &[Uuid],
) -> sqlx::Result<Vec<AddonRow>> {
    sqlx::query_as(
        "SELECT id, reservation_id, experience_id, title, pricing_mode, unit_price_minor,
                currency, note, quote_status, quoted_at, quoted_by
           FROM app.reservation_experiences
          WHERE org_id = $1 AND reservation_id = ANY($2)
          ORDER BY created_at, id",
    )
    .bind(org_id)
    .bind(reservation_ids)
    .fetch_all(ex)
    .await
}

pub async fn selection(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Vec<(Option<Uuid>, Option<String>)>> {
    sqlx::query_as(
        "SELECT experience_id, note
           FROM app.reservation_experiences
          WHERE org_id = $1 AND reservation_id = $2
          ORDER BY experience_id NULLS LAST, id",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_all(ex)
    .await
}

pub async fn pending_exists(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.reservation_experiences
                         WHERE org_id = $1 AND reservation_id = $2 AND quote_status = 'pending')",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReservationState {
    pub status: ReservationStatus,
    pub total_minor: Option<i64>,
    pub experiences_minor: i64,
}

pub async fn reservation_state(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<ReservationState>> {
    sqlx::query_as(
        "SELECT status, total_minor, experiences_minor
           FROM app.reservations
          WHERE org_id = $1 AND id = $2
            FOR UPDATE",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

pub async fn addon_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
    addon_id: Uuid,
) -> sqlx::Result<Option<AddonRow>> {
    sqlx::query_as(
        "SELECT id, reservation_id, experience_id, title, pricing_mode, unit_price_minor,
                currency, note, quote_status, quoted_at, quoted_by
           FROM app.reservation_experiences
          WHERE org_id = $1 AND reservation_id = $2 AND id = $3
            FOR UPDATE",
    )
    .bind(org_id)
    .bind(reservation_id)
    .bind(addon_id)
    .fetch_optional(ex)
    .await
}

pub async fn quote_addon(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    addon_id: Uuid,
    price_minor: i64,
    actor_user_id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservation_experiences
            SET quote_status = 'quoted', unit_price_minor = $3,
                quoted_at = now(), quoted_by = $4
          WHERE org_id = $1 AND id = $2 AND quote_status = 'pending'",
    )
    .bind(org_id)
    .bind(addon_id)
    .bind(price_minor)
    .bind(actor_user_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn decline_addon(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    addon_id: Uuid,
    actor_user_id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservation_experiences
            SET quote_status = 'declined', quoted_at = now(), quoted_by = $3
          WHERE org_id = $1 AND id = $2 AND quote_status = 'pending'",
    )
    .bind(org_id)
    .bind(addon_id)
    .bind(actor_user_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn add_money(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
    price_minor: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.reservations
            SET experiences_minor = experiences_minor + $3,
                total_minor = COALESCE(total_minor, 0) + $3
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(reservation_id)
    .bind(price_minor)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn has_live_attempt(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.payment_attempts
                         WHERE org_id = $1 AND reservation_id = $2 AND status <> 'failed')",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_one(ex)
    .await
}
