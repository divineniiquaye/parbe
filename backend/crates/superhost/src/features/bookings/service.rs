use serde_json::json;
use sqlx::{PgExecutor, PgPool};
use superhost_domain::dates::{parse_date, parse_hhmm};
use superhost_domain::pagination::Page;
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, Duration, OffsetDateTime, Time};
use uuid::Uuid;

use super::dto::{
    BookingAddress, BookingLocation, BookingPayment, BookingProperty, BookingRequestInput,
    BookingScope, BookingView, GuestBookingQuery,
};
use super::repo::{self, PropertyInfo};
use crate::auth::GuestUser;
use crate::calendar_guard;
use crate::enums::{CancelActor, PaymentStatus, ReservationStatus};
use crate::error::AppError;
use crate::features::experiences::{
    dto::{BookingExperience, CheckedExperience, QuoteStatus, check_selection},
    service as experiences,
};
use crate::features::guests::{error as guest_error, service as guests, service::ContactMatch};
use crate::features::identity;
use crate::features::notifications::{self, service::Context};
use crate::features::orgs;
use crate::features::reservations::{dto::ReservationView, service as reservations};

pub const CREATES_PER_DAY: i64 = 10;
pub const OPEN_REQUESTS: i64 = 3;
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub async fn create(
    db: &PgPool,
    ctx: &Context<'_>,
    guest: &GuestUser,
    input: BookingRequestInput,
) -> Result<(bool, BookingView), AppError> {
    let checked = input.validate()?;
    let org_id = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(storefront_not_configured)?;

    for _attempt in 0..3 {
        match try_create(db, ctx, org_id, guest, &checked).await {
            Ok(result) => return Ok(result),
            Err(AppError::Api(err)) if err.code == "CONFLICT" => {
                // Either the idempotency key lost a race or the reference collided. A replay is
                // found by key; anything else retries the write with a fresh reference.
                let mut tx = db.begin().await?;
                let existing = reservations::find_by_idempotency(
                    &mut tx,
                    org_id,
                    guest.user_id,
                    checked.idempotency_key,
                )
                .await?;
                let Some(existing) = existing else {
                    tx.rollback().await?;
                    continue;
                };
                let slug = repo::property_info(&mut *tx, org_id, existing.property_id)
                    .await?
                    .map(|p| p.slug)
                    .unwrap_or_default();
                let replay = same_request(&mut *tx, org_id, &existing, &slug, &checked).await?;
                tx.rollback().await?;
                if replay {
                    let view = view_for(db, org_id, &existing).await?;
                    return Ok((false, view));
                }
                return Err(idempotency_reused());
            }
            Err(error) => return Err(error),
        }
    }
    Err(ApiError::conflict("This booking could not be saved. Try again.").into())
}

async fn try_create(
    db: &PgPool,
    ctx: &Context<'_>,
    org_id: Uuid,
    guest: &GuestUser,
    input: &CheckedBooking,
) -> Result<(bool, BookingView), AppError> {
    let mut tx = db.begin().await?;

    let property = repo::bookable_property(&mut *tx, org_id, &input.property_slug)
        .await?
        .ok_or_else(|| AppError::Api(ApiError::not_found()))?;

    // A replay of a request created before a restriction still replays (`api.md` §22.4). Checked
    // before the restriction gate; the lookup after the lock still protects the concurrent race.
    if let Some(existing) =
        reservations::find_by_idempotency(&mut tx, org_id, guest.user_id, input.idempotency_key)
            .await?
    {
        if same_request(&mut *tx, org_id, &existing, &property.slug, input).await? {
            tx.rollback().await?;
            let view = view_for(db, org_id, &existing).await?;
            return Ok((false, view));
        }
        return Err(idempotency_reused());
    }

    // The evasion rule (`data-model.md` §10.3): checked after validation and before the property
    // lock, so a banned or suspended caller never holds dates. Suspensions block new requests too.
    let caller = ContactMatch {
        user_id: Some(guest.user_id),
        email: Some(guest.email.as_str()),
        phone: guest.phone.as_deref(),
    };
    if guests::active_restriction_kind(&mut *tx, org_id, &caller)
        .await?
        .is_some()
    {
        return Err(guest_error::booking_restricted());
    }
    if let Some(phone) = input.contact_phone.as_deref() {
        let contact = ContactMatch {
            user_id: None,
            email: None,
            phone: Some(phone),
        };
        if guests::active_restriction_kind(&mut *tx, org_id, &contact)
            .await?
            .is_some()
        {
            return Err(guest_error::booking_restricted());
        }
    }

    // The add-ons are resolved after the restriction gate, so a restricted caller is refused for
    // that reason and never learns which experience a selection would have used. The catalogue
    // read needs no property lock: title, mode and price are snapshotted when the row is written.
    let selection =
        experiences::selection(&mut *tx, org_id, &input.experiences, &property.currency).await?;

    // Locks the property and sweeps its expired holds before anything is judged (rule 2).
    calendar_guard::lock_active_property(&mut tx, org_id, property.property_id).await?;

    let today = repo::today_in(&mut *tx, &property.timezone)
        .await?
        .unwrap_or_else(|| OffsetDateTime::now_utc().date());
    if input.check_in < today || input.check_in > today + Duration::days(365) {
        return Err(business(
            "date_out_of_range",
            "Choose dates between today and one year ahead.",
        ));
    }
    if input.check_out < input.check_in {
        return Err(business(
            "date_out_of_range",
            "Choose a check-out on or after the check-in.",
        ));
    }
    let start_time = input.start_time.unwrap_or(property.check_in_time);
    let end_time = input.end_time.unwrap_or(property.check_out_time);
    let same_day = input.check_out == input.check_in;
    let (check_out, nights, same_day) = match property.kind {
        crate::enums::PropertyKind::Apartment => {
            if same_day {
                return Err(business(
                    "stay_length",
                    "Choose at least one night for an apartment.",
                ));
            }
            if start_time < property.check_in_time || end_time > property.check_out_time {
                return Err(invalid_time(
                    property.check_in_time,
                    property.check_out_time,
                ));
            }
            (
                input.check_out,
                (input.check_out - input.check_in).whole_days(),
                false,
            )
        }
        crate::enums::PropertyKind::Space => {
            if same_day {
                if end_time <= start_time {
                    return Err(business(
                        "invalid_time",
                        "Choose an end time after the start time.",
                    ));
                }
                if start_time < property.check_in_time || end_time > property.check_out_time {
                    return Err(invalid_time(
                        property.check_in_time,
                        property.check_out_time,
                    ));
                }
                (input.check_in + Duration::days(1), 1, true)
            } else {
                if start_time < property.check_in_time || end_time > property.check_out_time {
                    return Err(invalid_time(
                        property.check_in_time,
                        property.check_out_time,
                    ));
                }
                (
                    input.check_out,
                    (input.check_out - input.check_in).whole_days(),
                    false,
                )
            }
        }
    };
    if nights < i64::from(property.min_nights) || nights > i64::from(property.max_nights) {
        let (noun, unit) = match property.kind {
            crate::enums::PropertyKind::Apartment => ("apartment", "nights"),
            crate::enums::PropertyKind::Space => ("space", "days"),
        };
        return Err(business(
            "stay_length",
            format!(
                "This {noun} takes bookings of {} to {} {unit}.",
                property.min_nights, property.max_nights
            ),
        ));
    }
    if input.guest_count > property.max_guests {
        let noun = match property.kind {
            crate::enums::PropertyKind::Apartment => "apartment",
            crate::enums::PropertyKind::Space => "space",
        };
        return Err(business(
            "too_many_guests",
            format!("This {noun} holds up to {} guests.", property.max_guests),
        ));
    }
    if !(guest.email_verified || guest.phone_verified) {
        return Err(business(
            "contact_unverified",
            "Verify your email or phone before sending a request.",
        ));
    }
    if repo::open_requests(&mut *tx, org_id, guest.user_id).await? >= OPEN_REQUESTS {
        return Err(business(
            "too_many_open_requests",
            "You already have three requests waiting. Wait for an answer or cancel one.",
        ));
    }

    let since = OffsetDateTime::now_utc() - Duration::hours(24);
    let creates = repo::creates_since(&mut *tx, org_id, guest.user_id, since).await?;
    if creates >= CREATES_PER_DAY {
        let oldest = repo::oldest_create_since(&mut *tx, org_id, guest.user_id, since).await?;
        let retry = oldest
            .map(|at| (at + Duration::hours(24) - OffsetDateTime::now_utc()).whole_seconds())
            .unwrap_or(86_400)
            .max(1);
        return Err(ApiError::new(
            429,
            "RATE_LIMITED",
            "You have sent ten requests in the last day. Try again tomorrow.",
        )
        .with_details(json!({ "retryAfterSeconds": retry }))
        .into());
    }

    calendar_guard::ensure_free(
        &mut tx,
        org_id,
        property.property_id,
        calendar_guard::Span {
            start: input.check_in,
            end: check_out,
        },
        None,
    )
    .await
    .map_err(|error| match error {
        // A guest never learns which other stay is in the way (rule 3).
        AppError::Api(err) if err.code == "CALENDAR_CONFLICT" => {
            ApiError::calendar_conflict(json!([])).into()
        }
        other => other,
    })?;

    let total_minor = nights * property.nightly_price_minor + selection.fixed_total;
    let guest_email = guest
        .email_verified
        .then_some(guest.email.as_str())
        .filter(|email| !crate::features::notifications::recipient::is_placeholder(email));
    let guest_phone = input.contact_phone.as_deref().or(guest.phone.as_deref());
    let reference = new_reference();

    let booking = reservations::WebsiteBooking {
        property_id: property.property_id,
        listing_id: property.listing_id,
        guest_user_id: guest.user_id,
        guest_name: &input.guest_name,
        guest_email,
        guest_phone,
        guest_count: input.guest_count,
        check_in: input.check_in,
        check_out,
        start_time,
        end_time,
        same_day,
        total_minor,
        experiences_minor: selection.fixed_total,
        currency: &property.currency,
        notes: &input.notes,
        booking_ref: &reference,
        idempotency_key: input.idempotency_key,
    };
    let id = reservations::create_website(&mut tx, org_id, &booking).await?;
    experiences::store(&mut tx, org_id, id, &selection).await?;
    let row = reservations::by_id(&mut tx, org_id, id)
        .await?
        .ok_or_else(|| AppError::Api(ApiError::not_found()))?;
    let experience_ids: Vec<Uuid> = selection
        .items
        .iter()
        .map(|item| item.experience_id)
        .collect();
    crate::audit::write(
        &mut tx,
        org_id,
        Some(guest.user_id),
        crate::audit::Change {
            action: "booking.request",
            entity_type: "reservation",
            entity_id: Some(id),
            before: None,
            after: Some(json!({
                "bookingRef": row.booking_ref,
                "propertyId": row.property_id,
                "checkIn": row.check_in.to_string(),
                "checkOut": row.check_out.to_string(),
                "guestCount": row.guest_count,
                "totalMinor": row.total_minor,
                "experiencesMinor": selection.fixed_total,
                "experienceIds": experience_ids,
            })),
        },
    )
    .await?;
    tx.commit().await?;

    let view = view_for(db, org_id, &row).await?;
    if let Some(info) = repo::property_info(db, org_id, row.property_id).await? {
        notifications::service::send_booking(
            ctx,
            &notifications::service::BookingEvent {
                kind: notifications::service::BookingEventKind::Requested,
                org_id,
                reservation_id: row.id,
                reference: row.booking_ref.as_deref().unwrap_or_default(),
                property_name: &info.name,
                check_in: row.check_in,
                check_out: row.check_out,
                nights: row.nights,
                guest_count: row.guest_count,
                guest_name: &row.guest_name,
                guest_user_id: guest.user_id,
                total_minor: row.total_minor.unwrap_or(0),
                currency: row.currency.as_deref().unwrap_or("GHS"),
                reason: "",
                cancelled_by: "",
                address_line1: &info.address_line1,
                city: &info.city,
                check_in_time: &info.check_in_time,
                check_out_time: &info.check_out_time,
            },
        )
        .await;
    }
    Ok((true, view))
}

pub async fn list(
    db: &PgPool,
    guest: &GuestUser,
    query: GuestBookingQuery,
) -> Result<Page<BookingView>, AppError> {
    let scope = BookingScope::parse(query.scope.as_deref())
        .ok_or_else(|| ApiError::validation("scope must be upcoming, past or all"))?;
    let org_id = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(storefront_not_configured)?;
    let page = reservations::guest_list(
        db,
        org_id,
        guest.user_id,
        scope.as_str(),
        query.limit,
        query.cursor.as_deref(),
    )
    .await?;
    let mut data = Vec::with_capacity(page.data.len());
    for booking in &page.data {
        data.push(view_for(db, org_id, booking).await?);
    }
    Ok(Page {
        data,
        next_cursor: page.next_cursor,
    })
}

pub async fn get(
    db: &PgPool,
    guest: &GuestUser,
    booking_ref: &str,
) -> Result<BookingView, AppError> {
    let org_id = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(storefront_not_configured)?;
    let booking = reservations::guest_get(db, org_id, booking_ref, guest.user_id).await?;
    view_for(db, org_id, &booking).await
}

pub async fn cancel(
    db: &PgPool,
    ctx: &Context<'_>,
    guest: &GuestUser,
    booking_ref: &str,
) -> Result<BookingView, AppError> {
    let org_id = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(storefront_not_configured)?;
    let booking = reservations::guest_cancel(db, org_id, booking_ref, guest.user_id).await?;
    notifications::service::send_booking(
        ctx,
        &notifications::service::BookingEvent {
            kind: notifications::service::BookingEventKind::Cancelled,
            org_id,
            reservation_id: booking.id,
            reference: booking.booking_ref.as_deref().unwrap_or_default(),
            property_name: &booking.property_name,
            check_in: booking.check_in,
            check_out: booking.check_out,
            nights: booking.nights,
            guest_count: booking.guest_count,
            guest_name: &booking.guest_name,
            guest_user_id: guest.user_id,
            total_minor: booking.total_minor.unwrap_or(0),
            currency: booking.currency.as_deref().unwrap_or("GHS"),
            reason: "",
            cancelled_by: "guest",
            address_line1: "",
            city: "",
            check_in_time: "",
            check_out_time: "",
        },
    )
    .await;
    view_for(db, org_id, &booking).await
}

pub async fn patch_name(
    db: &PgPool,
    guest: &GuestUser,
    name: &str,
) -> Result<serde_json::Value, AppError> {
    let name = name.trim();
    if !(1..=120).contains(&name.chars().count()) {
        let mut fields = FieldErrors::new();
        fields.add("name", "must be 1-120 characters");
        return Err(ApiError::fields(fields).into());
    }
    let org_id = orgs::service::storefront_org_id(db).await?;
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE app.users SET name = $2 WHERE id = $1")
        .bind(guest.user_id)
        .bind(name)
        .execute(&mut *tx)
        .await?;
    if let Some(org_id) = org_id {
        crate::audit::write(
            &mut tx,
            org_id,
            Some(guest.user_id),
            crate::audit::Change {
                action: "user.update_name",
                entity_type: "user",
                entity_id: Some(guest.user_id),
                before: Some(json!({ "name": guest.name })),
                after: Some(json!({ "name": name })),
            },
        )
        .await?;
    }
    tx.commit().await?;

    let mut updated = guest.clone();
    updated.name = name.to_owned();
    let view = identity::service::guest_me(db, &updated).await?;
    serde_json::to_value(view).map_err(|error| AppError::internal(error.to_string()))
}

async fn view_for(
    db: &PgPool,
    org_id: Uuid,
    booking: &ReservationView,
) -> Result<BookingView, AppError> {
    let property = repo::property_info(db, org_id, booking.property_id)
        .await?
        .ok_or_else(|| AppError::Api(ApiError::not_found()))?;
    let photo = repo::cover_photo(db, org_id, booking.property_id).await?;
    let schedule = repo::booking_schedule(db, org_id, booking.id).await?;
    Ok(booking_view(property, photo, booking, schedule))
}

fn experiences_of(booking: &ReservationView) -> Vec<BookingExperience> {
    booking
        .experiences
        .iter()
        .map(BookingExperience::from)
        .collect()
}

fn booking_view(
    property: PropertyInfo,
    photo: Option<super::dto::PhotoView>,
    booking: &ReservationView,
    schedule: Option<repo::BookingSchedule>,
) -> BookingView {
    let status = if booking.hold_expired {
        "expired".to_owned()
    } else {
        status_label(booking.status).to_owned()
    };
    let address = matches!(
        booking.status,
        ReservationStatus::Confirmed | ReservationStatus::CheckedIn
    )
    .then(|| BookingAddress {
        line1: property.address_line1.clone(),
        postal_code: property.postal_code.clone(),
        city: property.city.clone(),
    });
    let title = if property.public_title.trim().is_empty() {
        property.name.clone()
    } else {
        property.public_title.clone()
    };
    BookingView {
        booking_ref: booking.booking_ref.clone().unwrap_or_default(),
        status: status.clone(),
        property: BookingProperty {
            slug: property.slug,
            kind: property.kind,
            title,
            cover_photo: photo,
            location: BookingLocation {
                neighbourhood: property.neighbourhood,
                city: property.city,
                region: property.region,
                country_code: property.country_code.unwrap_or_else(|| "GH".to_owned()),
            },
            check_in_time: property.check_in_time,
            check_out_time: property.check_out_time,
            address,
        },
        check_in: booking.check_in,
        check_out: booking.check_out,
        start_time: schedule.as_ref().and_then(|value| value.start_time.clone()),
        end_time: schedule.as_ref().and_then(|value| value.end_time.clone()),
        same_day: schedule.is_some_and(|value| value.same_day),
        nights: booking.nights,
        guest_count: booking.guest_count,
        guest_name: booking.guest_name.clone(),
        notes: booking.notes.clone(),
        total_minor: booking.total_minor.unwrap_or(0),
        currency: booking.currency.clone().unwrap_or_default(),
        experiences: experiences_of(booking),
        experiences_pending: booking
            .experiences
            .iter()
            .any(|item| item.status == QuoteStatus::Pending),
        hold_expires_at: booking.hold_expires_at,
        payment: BookingPayment {
            status: payment_label(booking.payment_status).to_owned(),
            required: booking.payment_status == PaymentStatus::AwaitingPayment,
            provider: match booking.payment_status {
                PaymentStatus::AwaitingPayment | PaymentStatus::Paid | PaymentStatus::Refunded => {
                    Some("paystack".to_owned())
                }
                PaymentStatus::NotRequired | PaymentStatus::Pending => None,
            },
        },
        cancelled_by: booking.cancelled_by.map(cancel_label).map(str::to_owned),
        cancel_reason: booking.cancel_reason.clone(),
        can_cancel: status == "tentative",
        created_at: booking.created_at,
        confirmed_at: booking.confirmed_at,
        cancelled_at: booking.cancelled_at,
    }
}

fn status_label(status: ReservationStatus) -> &'static str {
    match status {
        ReservationStatus::Tentative => "tentative",
        ReservationStatus::Confirmed => "confirmed",
        ReservationStatus::CheckedIn => "checked_in",
        ReservationStatus::CheckedOut => "checked_out",
        ReservationStatus::Cancelled => "cancelled",
    }
}

fn payment_label(status: PaymentStatus) -> &'static str {
    match status {
        PaymentStatus::NotRequired => "not_required",
        PaymentStatus::AwaitingPayment => "awaiting_payment",
        PaymentStatus::Pending => "pending",
        PaymentStatus::Paid => "paid",
        PaymentStatus::Refunded => "refunded",
    }
}

fn cancel_label(actor: CancelActor) -> &'static str {
    match actor {
        CancelActor::Guest => "guest",
        CancelActor::Staff => "staff",
        CancelActor::System => "system",
    }
}

pub struct CheckedBooking {
    pub property_slug: String,
    pub check_in: Date,
    pub check_out: Date,
    pub start_time: Option<Time>,
    pub end_time: Option<Time>,
    pub guest_count: i16,
    pub guest_name: String,
    pub contact_phone: Option<String>,
    pub notes: String,
    pub experiences: Vec<CheckedExperience>,
    pub idempotency_key: Uuid,
}

impl BookingRequestInput {
    fn validate(&self) -> Result<CheckedBooking, AppError> {
        let mut fields = FieldErrors::new();
        let slug = self.property_slug.trim();
        if slug.is_empty() {
            fields.add("propertySlug", "is required");
        }
        let check_in = parse_date(self.check_in.trim());
        if check_in.is_none() {
            fields.add("checkIn", "must be a date YYYY-MM-DD");
        }
        let check_out = parse_date(self.check_out.trim());
        if check_out.is_none() {
            fields.add("checkOut", "must be a date YYYY-MM-DD");
        }
        if let (Some(start), Some(end)) = (check_in, check_out)
            && end < start
        {
            fields.add("checkOut", "must not be before checkIn");
        }
        let start_time = optional_time(&mut fields, "startTime", self.start_time.as_deref());
        let end_time = optional_time(&mut fields, "endTime", self.end_time.as_deref());
        if !(1..=50).contains(&self.guest_count) {
            fields.add("guestCount", "must be between 1 and 50");
        }
        let name = self.guest_name.trim();
        if !(1..=120).contains(&name.chars().count()) {
            fields.add("guestName", "must be 1-120 characters");
        }
        let phone = self
            .contact_phone
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(phone) = phone
            && !is_e164(phone)
        {
            fields.add(
                "contactPhone",
                "must be an E.164 number such as +233241234567",
            );
        }
        let notes = self.notes.as_deref().unwrap_or("").trim();
        if notes.chars().count() > 1000 {
            fields.add("notes", "must be at most 1000 characters");
        }
        let experiences = match &self.experiences {
            Some(raw) => check_selection(raw, &mut fields).unwrap_or_default(),
            None => Vec::new(),
        };
        if !fields.is_empty() {
            return Err(ApiError::fields(fields).into());
        }
        Ok(CheckedBooking {
            property_slug: slug.to_owned(),
            check_in: check_in.unwrap_or(Date::MIN),
            check_out: check_out.unwrap_or(Date::MIN),
            start_time,
            end_time,
            guest_count: self.guest_count,
            guest_name: name.to_owned(),
            contact_phone: phone.map(str::to_owned),
            notes: notes.to_owned(),
            experiences,
            idempotency_key: self.idempotency_key,
        })
    }
}

async fn same_request(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    booking: &ReservationView,
    slug: &str,
    input: &CheckedBooking,
) -> Result<bool, AppError> {
    let expected_check_out = if input.check_out == input.check_in {
        input.check_out + Duration::days(1)
    } else {
        input.check_out
    };
    if booking.check_in != input.check_in
        || booking.check_out != expected_check_out
        || booking.guest_count != input.guest_count
        || slug != input.property_slug
    {
        return Ok(false);
    }
    let stored = experiences::selection_of(ex, org_id, booking.id).await?;
    Ok(same_selection(&stored, &input.experiences))
}

fn same_selection(stored: &[(Option<Uuid>, Option<String>)], wanted: &[CheckedExperience]) -> bool {
    if stored.len() != wanted.len() {
        return false;
    }
    let mut left: Vec<(Uuid, Option<&str>)> = stored
        .iter()
        .filter_map(|(id, note)| id.map(|id| (id, note.as_deref())))
        .collect();
    let mut right: Vec<(Uuid, Option<&str>)> = wanted
        .iter()
        .map(|choice| (choice.experience_id, choice.note.as_deref()))
        .collect();
    left.sort_by_key(|(id, _)| *id);
    right.sort_by_key(|(id, _)| *id);
    left == right
}

fn optional_time(fields: &mut FieldErrors, key: &str, raw: Option<&str>) -> Option<Time> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    match parse_hhmm(raw) {
        Some(time) => Some(time),
        None => {
            fields.add(key, "must be a 24-hour time HH:MM");
            None
        }
    }
}

fn business(rule: &'static str, message: impl Into<String>) -> AppError {
    ApiError::business_rule(rule, message).into()
}

fn storefront_not_configured() -> AppError {
    business(
        "storefront_not_configured",
        "The website is not open for bookings yet.",
    )
}

fn idempotency_reused() -> AppError {
    business(
        "idempotency_key_reused",
        "That request key was already used for a different booking.",
    )
}

fn is_e164(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next() == Some('+') && value.len() > 2 && value[1..].chars().all(|c| c.is_ascii_digit())
}

pub fn new_reference() -> String {
    let bytes = Uuid::new_v4().into_bytes();
    let mut out = String::with_capacity(9);
    out.push_str("EB-");
    for byte in bytes.iter().take(6) {
        out.push(CROCKFORD[usize::from(byte & 0x1f)] as char);
    }
    out
}

fn invalid_time(start: Time, end: Time) -> AppError {
    business(
        "invalid_time",
        format!(
            "Choose a time between {} and {}.",
            superhost_domain::dates::format_hhmm(start),
            superhost_domain::dates::format_hhmm(end)
        ),
    )
}
