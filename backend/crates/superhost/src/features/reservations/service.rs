use std::collections::HashMap;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_domain::dates::{format_date, parse_date};
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::dto::{
    DeclineInput, DeclineValues, ReservationInput, ReservationPatch, ReservationPatchValues,
    ReservationQuery, ReservationValues, ReservationView, nights, transition_allowed,
};
use super::error;
use super::repo::{self, ListFilter, ReservationRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::calendar_guard::{self, Span};
use crate::enums::MemberRole;
use crate::enums::{CalendarSource, PaymentStatus, ReservationStatus};
use crate::error::AppError;
use crate::features::cleaning::dto::CleaningTaskView;
use crate::features::experiences::{
    dto::{QuoteStatus, StaffExperience},
    service as experiences,
};
use crate::features::guests::{RestrictionKind, service as guest_service, service::ContactMatch};
use crate::features::notifications::{self, service::Context};
use crate::features::{cleaning, listings, orgs, properties};

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
const OPERATORS: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];
pub const HOLD_HOURS: i64 = 24;

pub struct WebsiteBooking<'a> {
    pub property_id: Uuid,
    pub listing_id: Uuid,
    pub guest_user_id: Uuid,
    pub guest_name: &'a str,
    pub guest_email: Option<&'a str>,
    pub guest_phone: Option<&'a str>,
    pub guest_count: i16,
    pub check_in: Date,
    pub check_out: Date,
    pub start_time: time::Time,
    pub end_time: time::Time,
    pub same_day: bool,
    pub total_minor: i64,
    pub experiences_minor: i64,
    pub currency: &'a str,
    pub notes: &'a str,
    pub booking_ref: &'a str,
    pub idempotency_key: Uuid,
}

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub struct CheckOut {
    pub reservation: ReservationView,
    pub cleaning_task: CleaningTaskView,
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: ReservationQuery,
) -> Result<Page<ReservationView>, AppError> {
    require_role(actor, OPERATORS)?;
    let limit = clamp_limit(query.limit);
    let from = optional_date(query.from.as_deref(), "from")?;
    let to = optional_date(query.to.as_deref(), "to")?;
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<String, Uuid> = decode_cursor(raw)?;
            let day = parse_date(&key.t).ok_or_else(|| ApiError::validation("invalid cursor"))?;
            Some((day, key.i))
        }
    };
    let filter = ListFilter {
        property_id: query.property_id,
        listing_id: query.listing_id,
        status: query.status,
        source: query.source,
        requests: query.requests.unwrap_or(false),
        from,
        to,
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let contacts: Vec<ContactMatch<'_>> = rows.iter().map(contact_for).collect();
    let kinds = guest_service::active_restriction_kinds(db, actor.org_id, &contacts).await?;
    let rows: Vec<(ReservationRow, Option<RestrictionKind>)> =
        rows.into_iter().zip(kinds).collect();
    let ids: Vec<Uuid> = rows.iter().map(|(row, _)| row.id).collect();
    let addons = addons_by_stay(db, actor.org_id, &ids).await?;
    let page = page_from_rows(
        rows,
        limit,
        |row: &(ReservationRow, Option<RestrictionKind>)| SortKey {
            t: format_date(row.0.check_in),
            i: row.0.id,
        },
    );
    Ok(Page {
        data: page
            .data
            .into_iter()
            .map(|(row, restriction)| {
                let experiences = addon_list(&addons, row.id);
                view_with(row, restriction, experiences)
            })
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<ReservationView, AppError> {
    require_role(actor, OPERATORS)?;
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    restricted(db, actor.org_id, row).await
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: ReservationInput,
) -> Result<ReservationView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;
    let default_currency = orgs::service::default_currency(db, org).await?;
    let values = input.validate(&default_currency)?;

    let mut tx = db.begin().await?;
    let property_id = listings::service::property_of(&mut tx, org, input.listing_id).await?;
    calendar_guard::lock_active_property(&mut tx, org, property_id).await?;
    let max_guests = properties::service::max_guests(&mut tx, org, property_id).await?;
    if values.guest_count > max_guests {
        return Err(error::too_many_guests());
    }
    calendar_guard::ensure_free(&mut tx, org, property_id, stay(&values), None).await?;

    let id = repo::insert(
        &mut *tx,
        org,
        property_id,
        input.listing_id,
        &values,
        actor.user_id,
    )
    .await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.create",
            entity_type: "reservation",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    restricted(db, org, row).await
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: ReservationPatch,
) -> Result<ReservationView, AppError> {
    require_role(actor, WRITERS)?;
    let patch = input.validate()?;
    let org = actor.org_id;
    let default_currency = orgs::service::default_currency(db, org).await?;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if before.source == CalendarSource::Ical && input.touches_non_notes() {
        return Err(error::ical_managed());
    }
    if before.source == CalendarSource::Website && input.touches_website_locked() {
        return Err(error::website_managed());
    }
    if matches!(
        before.status,
        ReservationStatus::CheckedOut | ReservationStatus::Cancelled
    ) {
        return Err(error::invalid_transition());
    }
    if let Some(next) = patch.status
        && next != before.status
        && !transition_allowed(before.status, next)
    {
        return Err(error::invalid_transition());
    }

    let values = merged(&before, patch, &default_currency);
    if values.check_out <= values.check_in {
        let mut fields = FieldErrors::new();
        fields.add("checkOut", "must be after checkIn");
        return Err(ApiError::fields(fields).into());
    }

    let dates_changed = values.check_in != before.check_in || values.check_out != before.check_out;
    if dates_changed {
        calendar_guard::lock_active_property(&mut tx, org, before.property_id).await?;
        calendar_guard::ensure_free(&mut tx, org, before.property_id, stay(&values), Some(id))
            .await?;
    }
    if values.guest_count != before.guest_count {
        let max_guests = properties::service::max_guests(&mut tx, org, before.property_id).await?;
        if values.guest_count > max_guests {
            return Err(error::too_many_guests());
        }
    }

    repo::update(&mut *tx, org, id, &values).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.update",
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    restricted(db, org, after).await
}

pub async fn check_in(db: &PgPool, actor: &Actor, id: Uuid) -> Result<ReservationView, AppError> {
    let before = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    if before.source == CalendarSource::Website && before.payment_status != PaymentStatus::Paid {
        return Err(error::payment_required());
    }
    transition(
        db,
        actor,
        id,
        ReservationStatus::CheckedIn,
        "reservation.check_in",
    )
    .await
}

pub async fn cancel(
    db: &PgPool,
    ctx: &Context<'_>,
    actor: &Actor,
    id: Uuid,
) -> Result<ReservationView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if before.source == CalendarSource::Website {
        if matches!(
            before.status,
            ReservationStatus::CheckedOut | ReservationStatus::Cancelled
        ) {
            return Err(error::invalid_transition());
        }
        if !repo::cancel_website_staff(&mut *tx, org, id).await? {
            return Err(if before.status == ReservationStatus::Tentative {
                error::hold_expired()
            } else {
                error::invalid_transition()
            });
        }
    } else {
        if !transition_allowed(before.status, ReservationStatus::Cancelled) {
            return Err(error::invalid_transition());
        }
        repo::set_status(&mut *tx, org, id, ReservationStatus::Cancelled).await?;
    }

    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.cancel",
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    let after = restricted(db, org, after).await?;
    if before.source == CalendarSource::Website {
        notify_guest(
            ctx,
            db,
            actor,
            &after,
            notifications::service::BookingEventKind::Cancelled,
            "",
            "staff",
        )
        .await;
    }
    Ok(after)
}

pub async fn confirm(
    db: &PgPool,
    ctx: &Context<'_>,
    actor: &Actor,
    id: Uuid,
) -> Result<ReservationView, AppError> {
    require_role(actor, OPERATORS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if before.source != CalendarSource::Website {
        return Err(error::invalid_transition());
    }
    if !repo::confirm_website(&mut *tx, org, id).await? {
        return Err(if before.status == ReservationStatus::Tentative {
            error::hold_expired()
        } else {
            error::invalid_transition()
        });
    }
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.confirm",
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    let after = restricted(db, org, after).await?;
    notify_guest(
        ctx,
        db,
        actor,
        &after,
        notifications::service::BookingEventKind::Confirmed,
        "",
        "staff",
    )
    .await;
    Ok(after)
}

pub async fn decline(
    db: &PgPool,
    ctx: &Context<'_>,
    actor: &Actor,
    id: Uuid,
    input: DeclineInput,
) -> Result<ReservationView, AppError> {
    require_role(actor, OPERATORS)?;
    let values: DeclineValues = input.validate()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if before.source != CalendarSource::Website {
        return Err(error::invalid_transition());
    }
    if !repo::decline_website(&mut *tx, org, id, &values.reason).await? {
        return Err(if before.status == ReservationStatus::Tentative {
            error::hold_expired()
        } else {
            error::invalid_transition()
        });
    }
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.decline",
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    let after = restricted(db, org, after).await?;
    notify_guest(
        ctx,
        db,
        actor,
        &after,
        notifications::service::BookingEventKind::Declined,
        &values.reason,
        "staff",
    )
    .await;
    Ok(after)
}

pub async fn check_out(db: &PgPool, actor: &Actor, id: Uuid) -> Result<CheckOut, AppError> {
    require_role(actor, OPERATORS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if !transition_allowed(before.status, ReservationStatus::CheckedOut) {
        return Err(error::invalid_transition());
    }
    repo::set_status(&mut *tx, org, id, ReservationStatus::CheckedOut).await?;
    let cleaning_task = cleaning::service::create_turnover(&mut tx, actor, id).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "reservation.check_out",
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(CheckOut {
        reservation: restricted(db, org, after).await?,
        cleaning_task,
    })
}

async fn transition(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    to: ReservationStatus,
    action: &'static str,
) -> Result<ReservationView, AppError> {
    require_role(actor, OPERATORS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if !transition_allowed(before.status, to) {
        return Err(error::invalid_transition());
    }
    repo::set_status(&mut *tx, org, id, to).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action,
            entity_type: "reservation",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    restricted(db, org, after).await
}

fn merged(
    before: &ReservationRow,
    patch: ReservationPatchValues,
    default_currency: &str,
) -> ReservationValues {
    let total_minor = patch.total_minor.unwrap_or(before.total_minor);
    let mut currency = patch.currency.unwrap_or_else(|| before.currency.clone());
    if total_minor.is_some() && currency.is_none() {
        currency = Some(default_currency.to_owned());
    }
    if total_minor.is_none() {
        currency = None;
    }
    let status = patch.status.unwrap_or(before.status);
    ReservationValues {
        guest_name: patch
            .guest_name
            .unwrap_or_else(|| before.guest_name.clone()),
        guest_email: patch
            .guest_email
            .unwrap_or_else(|| before.guest_email.clone()),
        guest_phone: patch
            .guest_phone
            .unwrap_or_else(|| before.guest_phone.clone()),
        guest_count: patch.guest_count.unwrap_or(before.guest_count),
        check_in: patch.check_in.unwrap_or(before.check_in),
        check_out: patch.check_out.unwrap_or(before.check_out),
        status,
        total_minor,
        currency,
        notes: patch.notes.unwrap_or_else(|| before.notes.clone()),
    }
}

fn stay(values: &ReservationValues) -> Span {
    Span {
        start: values.check_in,
        end: values.check_out,
    }
}

fn optional_date(raw: Option<&str>, key: &str) -> Result<Option<Date>, AppError> {
    match raw {
        None => Ok(None),
        Some(text) => match parse_date(text) {
            Some(d) => Ok(Some(d)),
            None => {
                let mut fields = FieldErrors::new();
                fields.add(key, "must be a date YYYY-MM-DD");
                Err(ApiError::fields(fields).into())
            }
        },
    }
}

fn snapshot(row: &ReservationRow) -> Value {
    json!({
        "source": row.source,
        "bookingRef": row.booking_ref,
        "status": row.status,
        "guestName": row.guest_name,
        "guestEmail": row.guest_email,
        "guestPhone": row.guest_phone,
        "guestCount": row.guest_count,
        "checkIn": format_date(row.check_in),
        "checkOut": format_date(row.check_out),
        "totalMinor": row.total_minor,
        "currency": row.currency,
        "notes": row.notes,
        "holdExpiresAt": row.hold_expires_at,
        "cancelledBy": row.cancelled_by,
        "cancelReason": row.cancel_reason,
    })
}

async fn restricted(
    db: &PgPool,
    org_id: Uuid,
    row: ReservationRow,
) -> Result<ReservationView, AppError> {
    let restriction = guest_service::restriction_for_reservation(
        db,
        org_id,
        row.guest_user_id,
        row.guest_email.as_deref(),
        row.guest_phone.as_deref(),
    )
    .await?;
    let addons = experiences::addons_for(db, org_id, &[row.id]).await?;
    let experiences = addons.iter().map(StaffExperience::from).collect();
    Ok(view_with(row, restriction, experiences))
}

fn contact_for(row: &ReservationRow) -> ContactMatch<'_> {
    ContactMatch {
        user_id: row.guest_user_id,
        email: row.guest_email.as_deref(),
        phone: row.guest_phone.as_deref(),
    }
}

async fn guest_view(
    db: &PgPool,
    org_id: Uuid,
    row: ReservationRow,
) -> Result<ReservationView, AppError> {
    let id = row.id;
    let addons = addons_by_stay(db, org_id, &[id]).await?;
    Ok(view_with(row, None, addon_list(&addons, id)))
}

async fn addons_by_stay(
    db: &PgPool,
    org_id: Uuid,
    reservation_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<StaffExperience>>, AppError> {
    let rows = experiences::addons_for(db, org_id, reservation_ids).await?;
    let mut by_stay: HashMap<Uuid, Vec<StaffExperience>> = HashMap::new();
    for row in &rows {
        by_stay
            .entry(row.reservation_id)
            .or_default()
            .push(StaffExperience::from(row));
    }
    Ok(by_stay)
}

fn addon_list(by_stay: &HashMap<Uuid, Vec<StaffExperience>>, id: Uuid) -> Vec<StaffExperience> {
    by_stay.get(&id).cloned().unwrap_or_default()
}

fn view_with(
    row: ReservationRow,
    guest_restriction: Option<RestrictionKind>,
    experiences: Vec<StaffExperience>,
) -> ReservationView {
    let experiences_pending = experiences
        .iter()
        .any(|item| item.status == QuoteStatus::Pending);
    let hold_expired = row.source == CalendarSource::Website
        && row.status == ReservationStatus::Tentative
        && row
            .hold_expires_at
            .is_some_and(|hold| hold <= OffsetDateTime::now_utc());
    ReservationView {
        nights: nights(row.check_in, row.check_out),
        id: row.id,
        property_id: row.property_id,
        property_name: row.property_name,
        listing_id: row.listing_id,
        channel: row.channel,
        source: row.source,
        external_uid: row.external_uid,
        booking_ref: row.booking_ref,
        guest_user_id: row.guest_user_id,
        guest_restriction,
        hold_expires_at: row.hold_expires_at,
        hold_expired,
        payment_status: row.payment_status,
        refunded_minor: row.refunded_minor,
        cancelled_by: row.cancelled_by,
        cancel_reason: row.cancel_reason,
        confirmed_at: row.confirmed_at,
        status: row.status,
        guest_name: row.guest_name,
        guest_email: row.guest_email,
        guest_phone: row.guest_phone,
        guest_count: row.guest_count,
        check_in: row.check_in,
        check_out: row.check_out,
        start_time: row.start_time.map(superhost_domain::dates::format_hhmm),
        end_time: row.end_time.map(superhost_domain::dates::format_hhmm),
        same_day: row.same_day,
        total_minor: row.total_minor,
        currency: row.currency,
        experiences,
        experiences_pending,
        notes: row.notes,
        checked_in_at: row.checked_in_at,
        checked_out_at: row.checked_out_at,
        cancelled_at: row.cancelled_at,
        cleaning_task_id: row.cleaning_task_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub async fn create_website(
    conn: &mut PgConnection,
    org_id: Uuid,
    booking: &WebsiteBooking<'_>,
) -> Result<Uuid, sqlx::Error> {
    let hold = OffsetDateTime::now_utc() + Duration::hours(HOLD_HOURS);
    let insert = repo::WebsiteInsert {
        guest_name: booking.guest_name,
        guest_email: booking.guest_email,
        guest_phone: booking.guest_phone,
        guest_count: booking.guest_count,
        check_in: booking.check_in,
        check_out: booking.check_out,
        start_time: booking.start_time,
        end_time: booking.end_time,
        same_day: booking.same_day,
        total_minor: booking.total_minor,
        experiences_minor: booking.experiences_minor,
        currency: booking.currency,
        notes: booking.notes,
        guest_user_id: booking.guest_user_id,
        booking_ref: booking.booking_ref,
        hold_expires_at: hold,
        idempotency_key: booking.idempotency_key,
    };
    repo::insert_website(
        &mut *conn,
        org_id,
        booking.property_id,
        booking.listing_id,
        &insert,
    )
    .await
}

pub async fn guest_get(
    db: &PgPool,
    org_id: Uuid,
    booking_ref: &str,
    guest_user_id: Uuid,
) -> Result<ReservationView, AppError> {
    let row = repo::get_by_ref(db, org_id, booking_ref, guest_user_id)
        .await?
        .ok_or_else(not_found)?;
    guest_view(db, org_id, row).await
}

pub async fn guest_list(
    db: &PgPool,
    org_id: Uuid,
    guest_user_id: Uuid,
    scope: &str,
    limit: Option<i64>,
    cursor: Option<&str>,
) -> Result<Page<ReservationView>, AppError> {
    let limit = clamp_limit(limit);
    let after = match cursor {
        None => None,
        Some(raw) => {
            let key: SortKey<String, Uuid> = decode_cursor(raw)?;
            let day = parse_date(&key.t).ok_or_else(|| ApiError::validation("invalid cursor"))?;
            Some((day, key.i))
        }
    };
    let rows = repo::guest_list(db, org_id, guest_user_id, scope, after, limit + 1).await?;
    let page = page_from_rows(rows, limit, |r: &ReservationRow| SortKey {
        t: format_date(r.check_in),
        i: r.id,
    });
    let ids: Vec<Uuid> = page.data.iter().map(|row| row.id).collect();
    let addons = addons_by_stay(db, org_id, &ids).await?;
    Ok(Page {
        data: page
            .data
            .into_iter()
            .map(|row| {
                let experiences = addon_list(&addons, row.id);
                view_with(row, None, experiences)
            })
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn guest_cancel(
    db: &PgPool,
    org_id: Uuid,
    booking_ref: &str,
    guest_user_id: Uuid,
) -> Result<ReservationView, AppError> {
    let mut tx = db.begin().await?;
    let before = repo::get_by_ref(&mut *tx, org_id, booking_ref, guest_user_id)
        .await?
        .ok_or_else(not_found)?;
    if matches!(
        before.status,
        ReservationStatus::Confirmed | ReservationStatus::CheckedIn
    ) {
        return Err(error::contact_us_to_cancel());
    }
    if !repo::cancel_website_guest(&mut *tx, org_id, before.id, guest_user_id).await? {
        return Err(if before.status == ReservationStatus::Tentative {
            error::hold_expired()
        } else {
            error::contact_us_to_cancel()
        });
    }
    let after = repo::get(&mut *tx, org_id, before.id)
        .await?
        .ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org_id,
        Some(guest_user_id),
        Change {
            action: "booking.cancel",
            entity_type: "reservation",
            entity_id: Some(before.id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    guest_view(db, org_id, after).await
}

pub async fn by_id(
    conn: &mut PgConnection,
    org_id: Uuid,
    id: Uuid,
) -> Result<Option<ReservationView>, AppError> {
    let Some(row) = repo::get(&mut *conn, org_id, id).await? else {
        return Ok(None);
    };
    let addons = experiences::addons_for(&mut *conn, org_id, &[id]).await?;
    let experiences = addons.iter().map(StaffExperience::from).collect();
    Ok(Some(view_with(row, None, experiences)))
}

pub async fn find_by_idempotency(
    conn: &mut PgConnection,
    org_id: Uuid,
    guest_user_id: Uuid,
    key: Uuid,
) -> Result<Option<ReservationView>, AppError> {
    let Some(row) = repo::find_by_idempotency(&mut *conn, org_id, guest_user_id, key).await? else {
        return Ok(None);
    };
    let addons = experiences::addons_for(&mut *conn, org_id, &[row.id]).await?;
    let experiences = addons.iter().map(StaffExperience::from).collect();
    Ok(Some(view_with(row, None, experiences)))
}

async fn notify_guest(
    ctx: &Context<'_>,
    db: &PgPool,
    actor: &Actor,
    booking: &ReservationView,
    kind: notifications::service::BookingEventKind,
    reason: &str,
    cancelled_by: &str,
) {
    let Ok(property) = properties::service::get(db, actor, booking.property_id).await else {
        tracing::warn!("could not read the property for a booking notification");
        return;
    };
    let check_in_time = format!(
        "{:02}:{:02}",
        property.check_in_time.hour(),
        property.check_in_time.minute()
    );
    let check_out_time = format!(
        "{:02}:{:02}",
        property.check_out_time.hour(),
        property.check_out_time.minute()
    );
    notifications::service::send_booking(
        ctx,
        &notifications::service::BookingEvent {
            kind,
            org_id: actor.org_id,
            reservation_id: booking.id,
            reference: booking.booking_ref.as_deref().unwrap_or_default(),
            property_name: &booking.property_name,
            check_in: booking.check_in,
            check_out: booking.check_out,
            nights: booking.nights,
            guest_count: booking.guest_count,
            guest_name: &booking.guest_name,
            guest_user_id: booking.guest_user_id.unwrap_or_default(),
            total_minor: booking.total_minor.unwrap_or(0),
            currency: booking.currency.as_deref().unwrap_or("GHS"),
            reason,
            cancelled_by,
            address_line1: &property.address.line1,
            city: &property.address.city,
            check_in_time: &check_in_time,
            check_out_time: &check_out_time,
        },
    )
    .await;
}
