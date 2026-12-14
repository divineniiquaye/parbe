use std::collections::HashMap;

use sqlx::PgPool;
use superhost_domain::dates::parse_date;
use superhost_domain::pagination::{Page, SortKey, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::dto::{
    Capabilities, PropertySort, PublicAvailability, PublicCategories, PublicDay, PublicLocation,
    PublicPhoto, PublicProperty, PublicPropertyRating, PublicPropertySummary, PublicRating,
    PublicReviewQuery, PublicReviewView, PushCapability, Quote, QuoteLineItem, QuotePayment,
    StayQuery, WindowQuery,
};
use super::repo::{self, PhotoRow, PublicPropertyRow, SpanRow};
use crate::enums::PropertyKind;
use crate::error::AppError;
use crate::features::notifications::routing::Surface;
use crate::features::notifications::{routing, settings};
use crate::features::orgs;
use crate::features::reviews::badges::Badge;
use crate::features::reviews::service as reviews;
use crate::state::AppState;

pub const MAX_AVAILABILITY_DAYS: i64 = 186;
const MAX_AHEAD_DAYS: i64 = 365;

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn capabilities(state: &AppState) -> Result<Capabilities, AppError> {
    let development = state.app_env == "development";
    let Some(db) = state.db.as_ref() else {
        return Ok(closed(development));
    };
    let Some(org) = orgs::service::storefront_org_id(db).await? else {
        return Ok(closed(development));
    };
    // The flags follow the routing rules (`api.md` §32.10): a code channel is on when some provider it may use
    // is live, and push when the website app is live and the switch is on.
    let snap = settings::snapshot(db, &state.providers, org).await?;
    let email_codes = development || routing::code_route_live(&snap.settings, &snap.live, true);
    let sms_codes = development || routing::code_route_live(&snap.settings, &snap.live, false);
    let mut sms_code_countries = Vec::new();
    if sms_codes {
        sms_code_countries.push(GHANA_PREFIX.to_owned());
        if routing::international_codes_open(&snap.settings, &snap.live) {
            sms_code_countries.extend(snap.settings.sms_country_prefixes.iter().cloned());
        }
    }
    let push = match (
        routing::push_available(&snap.settings, &snap.live, Surface::Web),
        snap.web_app_id,
    ) {
        (true, Some(app_id)) => Some(PushCapability { app_id }),
        _ => None,
    };
    let homes = repo::published_homes(db, org).await?;
    Ok(Capabilities {
        email_codes,
        sms_codes,
        sms_code_countries,
        bookings: homes > 0,
        push,
    })
}

const GHANA_PREFIX: &str = "+233";

fn closed(development: bool) -> Capabilities {
    Capabilities {
        email_codes: development,
        sms_codes: development,
        sms_code_countries: if development {
            vec![GHANA_PREFIX.to_owned()]
        } else {
            Vec::new()
        },
        bookings: false,
        push: None,
    }
}

pub async fn properties(
    state: &AppState,
    query: StayQuery,
) -> Result<Vec<PublicPropertySummary>, AppError> {
    let filters = optional_stay(&query)?;
    let db = state.pool()?;
    let Some(org) = orgs::service::storefront_org_id(db).await? else {
        return Ok(Vec::new());
    };
    let badges = reviews::badge_map(db, org).await?;
    let mut rows = repo::list(db, org, filters.stay, filters.guests, filters.kind).await?;
    if query.sort == Some(PropertySort::Recommended) {
        // `api.md` §25.3: badge rank first (Guest choice, 2nd, 3rd), then the rest by publication.
        rows.sort_by(|left, right| {
            badge_rank(badges.get(&left.id))
                .cmp(&badge_rank(badges.get(&right.id)))
                .then_with(|| left.published_at.cmp(&right.published_at))
                .then_with(|| left.id.cmp(&right.id))
        });
    }
    let ids: Vec<_> = rows.iter().map(|row| row.id).collect();
    let mut photos = group_photos(repo::photos_for(db, org, &ids).await?);
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        // A row without a slug, a price or a currency cannot be on the website; skip it rather
        // than serve a half-filled summary.
        let Some((slug, price, currency)) = identity(&row) else {
            continue;
        };
        let cover = photos
            .remove(&row.id)
            .and_then(|list| list.into_iter().next())
            .map(photo);
        out.push(PublicPropertySummary {
            slug,
            kind: row.kind,
            space_type: row.space_type,
            title: title_of(&row),
            summary: row.public_summary.clone(),
            location: location_of(&row),
            bedrooms: row.bedrooms,
            bathrooms: row.bathrooms,
            max_guests: row.max_guests,
            nightly_price_minor: price,
            currency,
            cover_photo: cover,
            rating: rating_of(&row),
            badge: badges.get(&row.id).map(|badge| badge.as_str().to_owned()),
        });
    }
    Ok(out)
}

pub async fn property(state: &AppState, slug: &str) -> Result<PublicProperty, AppError> {
    let db = state.pool()?;
    let org = storefront(db).await?;
    let row = repo::by_slug(db, org, slug).await?.ok_or_else(not_found)?;
    let photos = repo::photos(db, org, row.id).await?;
    let Some((slug, price, currency)) = identity(&row) else {
        return Err(not_found());
    };
    let badges = reviews::badge_map(db, org).await?;
    let rating = match (row.rating_count, row.rating_average) {
        (count, Some(average)) if count > 0 => {
            let categories = repo::category_averages(db, org, row.id).await?;
            Some(PublicPropertyRating {
                average: one_decimal(average),
                count,
                categories: PublicCategories {
                    cleanliness: one_decimal(categories.cleanliness.unwrap_or(0.0)),
                    accuracy: one_decimal(categories.accuracy.unwrap_or(0.0)),
                    communication: one_decimal(categories.communication.unwrap_or(0.0)),
                    location: one_decimal(categories.location.unwrap_or(0.0)),
                    value: one_decimal(categories.value.unwrap_or(0.0)),
                },
            })
        }
        _ => None,
    };
    Ok(PublicProperty {
        slug,
        kind: row.kind,
        space_type: row.space_type,
        title: title_of(&row),
        summary: row.public_summary.clone(),
        description: row.public_description.clone(),
        location: location_of(&row),
        bedrooms: row.bedrooms,
        bathrooms: row.bathrooms,
        half_bathrooms: row.half_bathrooms,
        max_guests: row.max_guests,
        check_in_time: row.check_in_time,
        check_out_time: row.check_out_time,
        amenities: row.amenities.clone(),
        house_rules: row.house_rules.clone(),
        min_nights: row.min_nights,
        max_nights: row.max_nights,
        nightly_price_minor: price,
        currency,
        photos: photos.into_iter().map(photo).collect(),
        rating,
        badge: badges.get(&row.id).map(|badge| badge.as_str().to_owned()),
    })
}

pub async fn reviews(
    state: &AppState,
    slug: &str,
    query: PublicReviewQuery,
) -> Result<Page<PublicReviewView>, AppError> {
    let limit = review_limit(query.limit)?;
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let db = state.pool()?;
    let org = storefront(db).await?;
    let row = repo::by_slug(db, org, slug).await?.ok_or_else(not_found)?;
    let rows = repo::published_reviews(db, org, row.id, after, limit + 1).await?;
    let page = page_from_rows(rows, limit, |row: &repo::PublicReviewRow| SortKey {
        t: row.submitted_at,
        i: row.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(review_view).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn availability(
    state: &AppState,
    slug: &str,
    query: WindowQuery,
) -> Result<PublicAvailability, AppError> {
    let (from, to) = window(&query)?;
    let row = published_by_slug(state, slug).await?;
    if from < row.local_today - Duration::days(1) {
        let mut f = FieldErrors::new();
        f.add(
            "from",
            "must be yesterday or later in the property time zone",
        );
        return Err(ApiError::fields(f).into());
    }
    let db = state.pool()?;
    let org = storefront(db).await?;
    let mut busy = repo::stay_spans(db, org, row.id, from, to).await?;
    busy.extend(repo::block_spans(db, org, row.id, from, to).await?);

    let mut days = Vec::new();
    let mut day = from;
    while day < to {
        days.push(PublicDay {
            date: day,
            available: day >= row.local_today && !covered(&busy, day),
        });
        match day.next_day() {
            Some(next) => day = next,
            None => break,
        }
    }
    Ok(PublicAvailability { from, to, days })
}

pub async fn quote(state: &AppState, slug: &str, query: StayQuery) -> Result<Quote, AppError> {
    let (check_in, check_out, guests) = required_stay(&query)?;
    let row = published_by_slug(state, slug).await?;
    let Some((_, nightly, currency)) = identity(&row) else {
        return Err(not_found());
    };
    let same_day = check_out == check_in;
    if same_day && row.kind != PropertyKind::Space {
        let mut f = FieldErrors::new();
        f.add("checkOut", "must be after checkIn for an apartment");
        return Err(ApiError::fields(f).into());
    }
    let nights = if same_day {
        1
    } else {
        (check_out - check_in).whole_days()
    };

    let mut problems = Vec::new();
    if nights < i64::from(row.min_nights) || nights > i64::from(row.max_nights) {
        problems.push("stay_length");
    }
    if guests > row.max_guests {
        problems.push("too_many_guests");
    }
    if check_in < row.local_today || check_in > row.local_today + Duration::days(MAX_AHEAD_DAYS) {
        problems.push("date_out_of_range");
    }

    let db = state.pool()?;
    let org = storefront(db).await?;
    // A one-day space occupies its service date; query that day for conflicts.
    let occupied_to = if same_day {
        check_in + Duration::days(1)
    } else {
        check_out
    };
    let mut busy = repo::stay_spans(db, org, row.id, check_in, occupied_to).await?;
    busy.extend(repo::block_spans(db, org, row.id, check_in, occupied_to).await?);
    if (0..nights).any(|offset| covered(&busy, check_in + Duration::days(offset))) {
        problems.push("unavailable");
    }

    let total = nightly.saturating_mul(nights);
    Ok(Quote {
        available: problems.is_empty(),
        check_in,
        check_out,
        nights,
        guests,
        nightly_price_minor: nightly,
        currency: currency.clone(),
        line_items: vec![nights_line(row.kind, nights, nightly, &currency)],
        total_minor: total,
        payment: QuotePayment {
            required: false,
            provider: None,
        },
        problems,
    })
}

async fn published_by_slug(state: &AppState, slug: &str) -> Result<PublicPropertyRow, AppError> {
    let db = state.pool()?;
    let org = storefront(db).await?;
    repo::by_slug(db, org, slug).await?.ok_or_else(not_found)
}

async fn storefront(db: &PgPool) -> Result<uuid::Uuid, AppError> {
    orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(not_found)
}

fn rating_of(row: &PublicPropertyRow) -> Option<PublicRating> {
    match (row.rating_count, row.rating_average) {
        (count, Some(average)) if count > 0 => Some(PublicRating {
            average: one_decimal(average),
            count,
        }),
        _ => None,
    }
}

fn badge_rank(badge: Option<&Badge>) -> u8 {
    match badge {
        Some(Badge::GuestChoice) => 0,
        Some(Badge::SecondFavourite) => 1,
        Some(Badge::ThirdFavourite) => 2,
        None => 3,
    }
}

fn review_limit(limit: Option<i64>) -> Result<i64, AppError> {
    match limit {
        None => Ok(10),
        Some(value) if (1..=20).contains(&value) => Ok(value),
        Some(_) => {
            let mut fields = FieldErrors::new();
            fields.add("limit", "must be between 1 and 20");
            Err(ApiError::fields(fields).into())
        }
    }
}

fn review_view(row: repo::PublicReviewRow) -> PublicReviewView {
    PublicReviewView {
        display_name: row.display_name,
        stay_month: format!(
            "{:04}-{:02}",
            row.stay_month.year(),
            u8::from(row.stay_month.month())
        ),
        overall: row.overall,
        comment: row.comment,
    }
}

fn one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn identity(row: &PublicPropertyRow) -> Option<(String, i64, String)> {
    let slug = row.slug.clone()?;
    let price = row.nightly_price_minor?;
    let currency = row.currency.clone()?;
    Some((slug, price, currency))
}

fn title_of(row: &PublicPropertyRow) -> String {
    let title = row.public_title.trim();
    if title.is_empty() {
        row.name.clone()
    } else {
        title.to_owned()
    }
}

fn location_of(row: &PublicPropertyRow) -> PublicLocation {
    PublicLocation {
        neighbourhood: row.neighbourhood.clone(),
        city: row.city.clone(),
        region: row.region.clone(),
        country_code: row.country_code.clone(),
    }
}

fn photo(row: PhotoRow) -> PublicPhoto {
    PublicPhoto {
        url: row.url,
        caption: row.caption,
    }
}

fn group_photos(rows: Vec<PhotoRow>) -> HashMap<uuid::Uuid, Vec<PhotoRow>> {
    let mut out: HashMap<uuid::Uuid, Vec<PhotoRow>> = HashMap::new();
    for row in rows {
        out.entry(row.entity_id).or_default().push(row);
    }
    out
}

fn covered(spans: &[SpanRow], day: Date) -> bool {
    spans.iter().any(|span| span.start <= day && day < span.end)
}

fn nights_line(kind: PropertyKind, nights: i64, nightly: i64, currency: &str) -> QuoteLineItem {
    let (one, many) = match kind {
        PropertyKind::Apartment => ("night", "nights"),
        PropertyKind::Space => ("day", "days"),
    };
    let unit = if nights == 1 { one } else { many };
    QuoteLineItem {
        kind: "nights",
        label: format!("{nights} {unit} × {}", money(nightly, currency)),
        amount_minor: nightly.saturating_mul(nights),
    }
}

fn money(minor: i64, currency: &str) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.abs();
    format!("{sign}{currency} {}.{:02}", abs / 100, abs % 100)
}

fn date_param(f: &mut FieldErrors, key: &str, raw: Option<&str>) -> Option<Date> {
    let raw = raw?;
    match parse_date(raw) {
        Some(date) => Some(date),
        None => {
            f.add(key, "must be a date YYYY-MM-DD");
            None
        }
    }
}

struct StayFilters {
    stay: Option<(Date, Date)>,
    guests: Option<i16>,
    kind: Option<PropertyKind>,
}

fn optional_stay(query: &StayQuery) -> Result<StayFilters, AppError> {
    let mut f = FieldErrors::new();
    let check_in = date_param(&mut f, "checkIn", query.check_in.as_deref());
    let check_out = date_param(&mut f, "checkOut", query.check_out.as_deref());
    if let Some(guests) = query.guests
        && !(1..=50).contains(&guests)
    {
        f.add("guests", "must be between 1 and 50");
    }
    let stay = match (check_in, check_out) {
        (Some(from), Some(to)) if to <= from => {
            f.add("checkOut", "must be after checkIn");
            None
        }
        (Some(from), Some(to)) => Some((from, to)),
        _ => None,
    };
    f.into_result()?;
    Ok(StayFilters {
        stay,
        guests: query.guests,
        kind: query.kind,
    })
}

fn required_stay(query: &StayQuery) -> Result<(Date, Date, i16), AppError> {
    let mut f = FieldErrors::new();
    let check_in = required_date(&mut f, "checkIn", query.check_in.as_deref());
    let check_out = required_date(&mut f, "checkOut", query.check_out.as_deref());
    let guests = query.guests.unwrap_or(1);
    if !(1..=50).contains(&guests) {
        f.add("guests", "must be between 1 and 50");
    }
    let stay = match (check_in, check_out) {
        (Some(from), Some(to)) if to < from => {
            f.add("checkOut", "must not be before checkIn");
            None
        }
        (Some(from), Some(to)) => Some((from, to, guests)),
        _ => None,
    };
    f.into_result()?;
    stay.ok_or_else(|| ApiError::validation("Invalid stay.").into())
}

fn required_date(f: &mut FieldErrors, key: &str, raw: Option<&str>) -> Option<Date> {
    let Some(raw) = raw else {
        f.add(key, "is required");
        return None;
    };
    date_param(f, key, Some(raw))
}

fn window(query: &WindowQuery) -> Result<(Date, Date), AppError> {
    let mut f = FieldErrors::new();
    let from = required_date(&mut f, "from", query.from.as_deref());
    let to = required_date(&mut f, "to", query.to.as_deref());
    if let (Some(from), Some(to)) = (from, to) {
        let days = (to - from).whole_days();
        if !(1..=MAX_AVAILABILITY_DAYS).contains(&days) {
            f.add(
                "to",
                format!("the window must be 1-{MAX_AVAILABILITY_DAYS} days"),
            );
        }
    }
    f.into_result()?;
    match (from, to) {
        (Some(from), Some(to)) => Ok((from, to)),
        _ => Err(ApiError::validation("Invalid window.").into()),
    }
}
