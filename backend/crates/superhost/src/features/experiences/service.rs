use std::collections::HashMap;

use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgExecutor, PgPool};
use superhost_domain::ApiError;
use uuid::Uuid;

use super::dto::{
    AddonRow, CheckedExperience, ExperienceInput, ExperiencePatch, ExperienceValues,
    ExperienceView, PricingMode, PublicExperience, QuoteDecision, QuoteInput, QuoteStatus,
};
use super::error;
use super::repo::{self, ExperienceRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{MemberRole, ReservationStatus};
use crate::error::AppError;
use crate::features::notifications::events::{Event, Vars};
use crate::features::notifications::fanout::{self, Emit, Recipients};
use crate::features::notifications::service::Context;
use crate::features::orgs;
use crate::features::reservations::{
    dto::ReservationView, error as reservation_error, service as reservations,
};

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn list(db: &PgPool, actor: &Actor) -> Result<Vec<ExperienceView>, AppError> {
    require_role(actor, WRITERS)?;
    let rows = repo::list(db, actor.org_id).await?;
    Ok(rows.into_iter().map(view).collect())
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: ExperienceInput,
) -> Result<ExperienceView, AppError> {
    require_role(actor, WRITERS)?;
    let default_currency = orgs::service::default_currency(db, actor.org_id).await?;
    let values = input.validate(&default_currency)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    if repo::title_taken(&mut *tx, org, &values.title, None).await? {
        return Err(error::title_exists());
    }
    let id = match repo::insert(&mut *tx, org, actor.user_id, &values).await {
        Ok(id) => id,
        Err(err) if error::is_unique_violation(&err) => return Err(error::title_exists()),
        Err(err) => return Err(err.into()),
    };
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "experience.create",
            entity_type: "experience",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&values)),
        },
    )
    .await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(view(row))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: ExperiencePatch,
) -> Result<ExperienceView, AppError> {
    require_role(actor, WRITERS)?;
    let patch = input.validate()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let stored = values_of(&before);
    let values = patch.apply(stored.clone())?;
    if repo::title_taken(&mut *tx, org, &values.title, Some(id)).await? {
        return Err(error::title_exists());
    }
    match repo::update(&mut *tx, org, id, actor.user_id, &values).await {
        Ok(()) => {}
        Err(err) if error::is_unique_violation(&err) => return Err(error::title_exists()),
        Err(err) => return Err(err.into()),
    }
    let (changed_before, changed_after) = audit_changes(&stored, &values);
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "experience.update",
            entity_type: "experience",
            entity_id: Some(id),
            before: Some(changed_before),
            after: Some(changed_after),
        },
    )
    .await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(view(after))
}

pub async fn public_list(db: &PgPool) -> Result<Vec<PublicExperience>, AppError> {
    let Some(org) = orgs::service::storefront_org_id(db).await? else {
        return Ok(Vec::new());
    };
    let rows = repo::public_list(db, org).await?;
    Ok(rows.iter().map(public_view).collect())
}

fn values_of(row: &ExperienceRow) -> ExperienceValues {
    ExperienceValues {
        title: row.title.clone(),
        summary: row.summary.clone(),
        pricing_mode: row.pricing_mode,
        price_minor: row.price_minor,
        currency: row.currency.clone(),
        image_url: row.image_url.clone(),
        position: row.position,
        active: row.active,
    }
}

fn snapshot(values: &ExperienceValues) -> Value {
    json!({
        "title": values.title,
        "summary": values.summary,
        "pricingMode": values.pricing_mode,
        "priceMinor": values.price_minor,
        "currency": values.currency,
        "imageUrl": values.image_url,
        "position": values.position,
        "active": values.active,
    })
}

fn audit_changes(before: &ExperienceValues, after: &ExperienceValues) -> (Value, Value) {
    let mut from = Map::new();
    let mut to = Map::new();
    let mut record = |field: &str, old: Value, new: Value| {
        if old != new {
            from.insert(field.to_owned(), old);
            to.insert(field.to_owned(), new);
        }
    };
    record("title", json!(before.title), json!(after.title));
    record("summary", json!(before.summary), json!(after.summary));
    record(
        "pricingMode",
        json!(before.pricing_mode),
        json!(after.pricing_mode),
    );
    record(
        "priceMinor",
        json!(before.price_minor),
        json!(after.price_minor),
    );
    record("currency", json!(before.currency), json!(after.currency));
    record("imageUrl", json!(before.image_url), json!(after.image_url));
    record("position", json!(before.position), json!(after.position));
    record("active", json!(before.active), json!(after.active));
    (Value::Object(from), Value::Object(to))
}

fn view(row: ExperienceRow) -> ExperienceView {
    ExperienceView {
        id: row.id,
        title: row.title,
        summary: row.summary,
        pricing_mode: row.pricing_mode,
        price_minor: row.price_minor,
        currency: row.currency,
        image_url: row.image_url,
        position: row.position,
        active: row.active,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn public_view(row: &ExperienceRow) -> PublicExperience {
    PublicExperience {
        id: row.id,
        title: row.title.clone(),
        summary: row.summary.clone(),
        pricing_mode: row.pricing_mode,
        price_minor: row.price_minor,
        currency: row.currency.clone(),
        image_url: row.image_url.clone(),
    }
}

// ---------------------------------------------------------------------------------------------
// Booking add-ons (`data-model.md` §11.1 rules 1–6, `api.md` §31.3–§31.5).
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SelectedExperience {
    pub experience_id: Uuid,
    pub title: String,
    pub pricing_mode: PricingMode,
    pub price_minor: Option<i64>,
    pub currency: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Selection {
    pub items: Vec<SelectedExperience>,
    pub fixed_total: i64,
}

pub async fn selection(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    wanted: &[CheckedExperience],
    currency: &str,
) -> Result<Selection, AppError> {
    if wanted.is_empty() {
        return Ok(Selection {
            items: Vec::new(),
            fixed_total: 0,
        });
    }
    let ids: Vec<Uuid> = wanted.iter().map(|choice| choice.experience_id).collect();
    let rows = repo::selectable(ex, org_id, &ids).await?;
    if rows.len() != ids.len() {
        return Err(error::unavailable());
    }
    let mut by_id: HashMap<Uuid, repo::SelectableRow> =
        rows.into_iter().map(|row| (row.id, row)).collect();
    let mut items = Vec::with_capacity(wanted.len());
    let mut fixed_total = 0_i64;
    for choice in wanted {
        let Some(row) = by_id.remove(&choice.experience_id) else {
            return Err(error::unavailable());
        };
        if row.currency != currency {
            return Err(error::unavailable());
        }
        match (row.pricing_mode, row.price_minor) {
            (PricingMode::Fixed, Some(price)) => fixed_total += price,
            (PricingMode::Dynamic, None) => {}
            // The table's CHECK keeps this pair in step; a stray row is not bookable.
            _ => return Err(error::unavailable()),
        }
        items.push(SelectedExperience {
            experience_id: row.id,
            title: row.title,
            pricing_mode: row.pricing_mode,
            price_minor: row.price_minor,
            currency: row.currency,
            note: choice.note.clone(),
        });
    }
    Ok(Selection { items, fixed_total })
}

pub async fn store(
    conn: &mut PgConnection,
    org_id: Uuid,
    reservation_id: Uuid,
    selection: &Selection,
) -> Result<(), AppError> {
    for item in &selection.items {
        let (quote_status, unit_price_minor) = match item.pricing_mode {
            PricingMode::Fixed => (QuoteStatus::Fixed, item.price_minor),
            PricingMode::Dynamic => (QuoteStatus::Pending, None),
        };
        repo::insert_addon(
            &mut *conn,
            org_id,
            &repo::NewAddon {
                reservation_id,
                experience_id: item.experience_id,
                title: &item.title,
                pricing_mode: item.pricing_mode,
                unit_price_minor,
                currency: &item.currency,
                note: item.note.as_deref(),
                quote_status,
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn addons_for(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_ids: &[Uuid],
) -> Result<Vec<AddonRow>, AppError> {
    if reservation_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(repo::addons_for(ex, org_id, reservation_ids).await?)
}

pub async fn pending_experiences(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> Result<bool, AppError> {
    Ok(repo::pending_exists(ex, org_id, reservation_id).await?)
}

pub async fn selection_of(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> Result<Vec<(Option<Uuid>, Option<String>)>, AppError> {
    Ok(repo::selection(ex, org_id, reservation_id).await?)
}

pub async fn resolve(
    ctx: &Context<'_>,
    actor: &Actor,
    reservation_id: Uuid,
    addon_id: Uuid,
    input: QuoteInput,
) -> Result<ReservationView, AppError> {
    let db = ctx.db;
    require_role(actor, WRITERS)?;
    let decision = input.validate()?;
    let quoted = matches!(decision, QuoteDecision::Quote(_));
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    // The stay lock comes first, so two quotes on one booking serialise: the totals are read and
    // written once, and the audit cannot disagree with the row.
    let state = repo::reservation_state(&mut *tx, org, reservation_id)
        .await?
        .ok_or_else(not_found)?;
    let addon = repo::addon_for_update(&mut *tx, org, reservation_id, addon_id)
        .await?
        .ok_or_else(not_found)?;
    if addon.pricing_mode == PricingMode::Fixed || addon.quote_status == QuoteStatus::Fixed {
        return Err(error::not_dynamic());
    }
    if state.status != ReservationStatus::Confirmed {
        return Err(reservation_error::invalid_transition());
    }
    if repo::has_live_attempt(&mut *tx, org, reservation_id).await? {
        return Err(error::payment_started());
    }
    if addon.quote_status != QuoteStatus::Pending {
        return Err(reservation_error::invalid_transition());
    }

    let before = json!({
        "addonId": addon.id,
        "quoteStatus": addon.quote_status,
        "unitPriceMinor": addon.unit_price_minor,
        "experiencesMinor": state.experiences_minor,
        "totalMinor": state.total_minor,
    });
    let mut experiences_after = state.experiences_minor;
    let mut total_after = state.total_minor;
    let status_after;
    let price_after;
    match decision {
        QuoteDecision::Quote(price) => {
            if !repo::quote_addon(&mut *tx, org, addon.id, price, actor.user_id).await? {
                return Err(reservation_error::invalid_transition());
            }
            repo::add_money(&mut *tx, org, reservation_id, price).await?;
            status_after = QuoteStatus::Quoted;
            price_after = Some(price);
            experiences_after += price;
            // `add_money` treats a missing stay total as zero; mirror that in the audit.
            total_after = Some(state.total_minor.unwrap_or(0) + price);
        }
        QuoteDecision::Decline => {
            if !repo::decline_addon(&mut *tx, org, addon.id, actor.user_id).await? {
                return Err(reservation_error::invalid_transition());
            }
            status_after = QuoteStatus::Declined;
            price_after = None;
        }
    }
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.experience_quote",
            entity_type: "reservation",
            entity_id: Some(reservation_id),
            before: Some(before),
            after: Some(json!({
                "addonId": addon.id,
                "experienceId": addon.experience_id,
                "title": addon.title,
                "quoteStatus": status_after,
                "unitPriceMinor": price_after,
                "experiencesMinor": experiences_after,
                "totalMinor": total_after,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    if quoted {
        notify_quoted(ctx, org, reservation_id, addon_id).await;
    }
    reservations::get(db, actor, reservation_id).await
}

async fn notify_quoted(ctx: &Context<'_>, org: Uuid, reservation_id: Uuid, addon_id: Uuid) {
    let facts = match fanout::reservation_facts(ctx.db, org, reservation_id).await {
        Ok(Some(facts)) => facts,
        Ok(None) => return,
        Err(err) => {
            tracing::error!(error = %err, "the reservation of a priced extra could not be read");
            return;
        }
    };
    let Some(guest) = facts.guest_user_id else {
        return;
    };
    let emit = Emit {
        org_id: org,
        event: Event::BookingQuoteReady,
        entity: addon_id,
        reservation_id: Some(reservation_id),
        vars: Vars {
            reference: facts.reference,
            reservation_id: reservation_id.to_string(),
            ..Vars::default()
        },
    };
    fanout::emit(ctx, Recipients::Guest(guest), &emit).await;
}
