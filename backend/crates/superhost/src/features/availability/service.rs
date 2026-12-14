use sqlx::PgPool;
use superhost_domain::dates::parse_date;
use superhost_domain::{ApiError, FieldErrors};
use time::Date;
use uuid::Uuid;

use super::dto::{
    AvailabilityQuery, AvailabilityView, DayState, DayView, EntryView, TimelinePropertyView,
    TimelineQuery, TimelineView,
};
use super::repo::{self, BlockSpanRow, StayRow};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::{listings, properties};

const READERS: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];
pub const MAX_WINDOW_DAYS: i64 = 370;
pub const MAX_TIMELINE_DAYS: i64 = 93;

pub async fn availability(
    db: &PgPool,
    actor: &Actor,
    query: AvailabilityQuery,
) -> Result<AvailabilityView, AppError> {
    require_role(actor, READERS)?;
    let org = actor.org_id;
    let (from, to) = window(query.from.as_deref(), query.to.as_deref(), MAX_WINDOW_DAYS)?;

    let property_id = match (query.property_id, query.listing_id) {
        (Some(property), _) => {
            let mut conn = db.acquire().await?;
            properties::service::ensure_exists(&mut conn, org, property).await?;
            property
        }
        (None, Some(listing)) => {
            let mut conn = db.acquire().await?;
            listings::service::property_of(&mut conn, org, listing).await?
        }
        (None, None) => {
            let mut fields = FieldErrors::new();
            fields.add("propertyId", "or listingId is required");
            return Err(ApiError::fields(fields).into());
        }
    };

    let stays = repo::stays(db, org, property_id, from, to).await?;
    let blocks = repo::blocks(db, org, property_id, from, to).await?;
    Ok(AvailabilityView {
        property_id,
        from,
        to,
        entries: entries(&stays, &blocks),
        days: days(from, to, &stays, &blocks),
    })
}

pub async fn timeline(
    db: &PgPool,
    actor: &Actor,
    query: TimelineQuery,
) -> Result<TimelineView, AppError> {
    require_role(actor, READERS)?;
    let org = actor.org_id;
    let (from, to) = window(
        query.from.as_deref(),
        query.to.as_deref(),
        MAX_TIMELINE_DAYS,
    )?;
    let property_ids = requested_properties(&query.property_ids)?;

    if !property_ids.is_empty() {
        let mut conn = db.acquire().await?;
        for id in &property_ids {
            properties::service::ensure_exists(&mut conn, org, *id).await?;
        }
    }

    let headers = repo::timeline_properties(db, org, &property_ids).await?;
    if headers.is_empty() {
        return Ok(TimelineView {
            from,
            to,
            properties: Vec::new(),
        });
    }

    let shown: Vec<Uuid> = headers.iter().map(|header| header.id).collect();
    let stays = repo::stays_in(db, org, &shown, from, to).await?;
    let blocks = repo::blocks_in(db, org, &shown, from, to).await?;

    Ok(TimelineView {
        from,
        to,
        properties: headers
            .into_iter()
            .map(|header| TimelinePropertyView {
                id: header.id,
                name: header.name,
                published: header.published,
                entries: entries(
                    stays.iter().filter(|stay| stay.property_id == header.id),
                    blocks.iter().filter(|block| block.property_id == header.id),
                ),
            })
            .collect(),
    })
}

fn requested_properties(raw: &[String]) -> Result<Vec<Uuid>, AppError> {
    let mut fields = FieldErrors::new();
    let mut ids: Vec<Uuid> = Vec::with_capacity(raw.len());
    for value in raw {
        match Uuid::parse_str(value) {
            Ok(id) => {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            Err(_) => fields.add("propertyId", format!("`{value}` is not a uuid")),
        }
    }
    fields.into_result()?;
    Ok(ids)
}

fn window(from: Option<&str>, to: Option<&str>, max: i64) -> Result<(Date, Date), AppError> {
    let mut f = FieldErrors::new();
    let from = match from.map(parse_date) {
        Some(Some(d)) => Some(d),
        _ => {
            f.add("from", "must be a date YYYY-MM-DD");
            None
        }
    };
    let to = match to.map(parse_date) {
        Some(Some(d)) => Some(d),
        _ => {
            f.add("to", "must be a date YYYY-MM-DD");
            None
        }
    };
    if let (Some(a), Some(b)) = (from, to) {
        let days = (b - a).whole_days();
        if !(1..=max).contains(&days) {
            f.add("to", format!("the window must be 1-{max} days"));
        }
    }
    f.into_result()?;
    Ok((from.unwrap_or(Date::MIN), to.unwrap_or(Date::MIN)))
}

fn entries<'a>(
    stays: impl IntoIterator<Item = &'a StayRow>,
    blocks: impl IntoIterator<Item = &'a BlockSpanRow>,
) -> Vec<EntryView> {
    let mut out: Vec<EntryView> = stays
        .into_iter()
        .map(|s| EntryView {
            kind: "reservation",
            id: s.id,
            listing_id: s.listing_id,
            channel: s.channel,
            source: s.source,
            status: Some(s.status),
            booking_ref: s.booking_ref.clone(),
            hold_expires_at: s.hold_expires_at,
            label: label_or(&s.guest_name, "Reserved"),
            start: s.check_in,
            end: s.check_out,
        })
        .collect();
    out.extend(blocks.into_iter().map(|b| EntryView {
        kind: "block",
        id: b.id,
        listing_id: b.listing_id,
        channel: b.channel,
        source: b.source,
        status: None,
        booking_ref: None,
        hold_expires_at: None,
        label: label_or(&b.reason, "Blocked"),
        start: b.starts_on,
        end: b.ends_on,
    }));
    out.sort_by_key(|e| (e.start, e.kind));
    out
}

fn label_or(text: &str, fallback: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn days(from: Date, to: Date, stays: &[StayRow], blocks: &[BlockSpanRow]) -> Vec<DayView> {
    let mut out = Vec::new();
    let mut day = from;
    while day < to {
        let booked = stays.iter().any(|s| s.check_in <= day && day < s.check_out);
        let blocked = blocks.iter().any(|b| b.starts_on <= day && day < b.ends_on);
        let state = match (booked, blocked) {
            (true, _) => DayState::Booked,
            (false, true) => DayState::Blocked,
            (false, false) => DayState::Free,
        };
        out.push(DayView {
            date: day,
            state,
            check_in: stays.iter().any(|s| s.check_in == day),
            check_out: stays.iter().any(|s| s.check_out == day),
        });
        match day.next_day() {
            Some(next) => day = next,
            None => break,
        }
    }
    out
}
