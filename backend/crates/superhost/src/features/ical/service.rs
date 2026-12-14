use serde_json::json;
use sqlx::{Acquire, PgConnection, PgPool, Postgres, Transaction};
use superhost_domain::ApiError;
use superhost_domain::dates::now_utc;
use superhost_domain::ids::is_export_token;
use time::Duration;
use uuid::Uuid;

use super::dto::{IcalSyncResult, SyncConflict, SyncCounts};
use super::error;
use super::fetch;
use super::parse::{self, RawEvent};
use super::repo::{self, SyncListing};
use super::write::{ExportEvent, write_calendar};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::calendar_guard::{self, Span};
use crate::enums::{Channel, MemberRole};
use crate::error::AppError;

pub const PAST_DAYS: i64 = 30;
pub const FUTURE_DAYS: i64 = 365;

pub async fn export_feed(db: &PgPool, file: &str) -> Result<Option<String>, AppError> {
    let Some(token) = file.strip_suffix(".ics") else {
        return Ok(None);
    };
    if !is_export_token(token) {
        return Ok(None);
    }
    let Some(feed) = repo::listing_by_token(db, token).await? else {
        return Ok(None);
    };

    let now = now_utc();
    let today = now.date();
    let from = today - Duration::days(PAST_DAYS);
    let to = today + Duration::days(FUTURE_DAYS);
    let rows =
        repo::export_rows(db, feed.org_id, feed.property_id, feed.listing_id, from, to).await?;

    let events: Vec<ExportEvent> = rows
        .into_iter()
        .map(|row| ExportEvent {
            uid: format!("{}@superhost.app", row.id),
            start: row.start_on,
            end: row.end_on,
            summary: if row.kind == "reservation" {
                "Reserved".into()
            } else {
                "Blocked".into()
            },
        })
        .collect();
    Ok(Some(write_calendar(&events, now)))
}

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

pub async fn sync_now(
    db: &PgPool,
    http: &reqwest::Client,
    allow_private: bool,
    actor: &Actor,
    listing_id: Uuid,
) -> Result<IcalSyncResult, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;
    let listing = repo::sync_listing(db, org, listing_id)
        .await?
        .ok_or_else(|| AppError::from(ApiError::not_found()))?;
    let url = listing
        .ical_import_url
        .clone()
        .ok_or_else(error::not_configured)?;

    let body = match fetch::fetch_feed(http, &url, allow_private).await {
        Ok(body) => body,
        Err(err) => {
            repo::record_sync(db, org, listing_id, false, Some(&err.to_string())).await?;
            return Err(error::fetch_failed(&err));
        }
    };

    let now = now_utc();
    let today = now.date();
    // An HTTP 200 that is not a calendar (HTML, empty, truncated) is a failed sync, never an empty
    // feed: an empty event list would cancel every future imported stay.
    let events = match parse::parse_events(&body, today - Duration::days(PAST_DAYS)) {
        Ok(events) => events,
        Err(err) => {
            repo::record_sync(db, org, listing_id, false, Some(&err.to_string())).await?;
            return Err(error::unusable_feed(&err));
        }
    };

    let mut tx = db.begin().await?;
    if !repo::lock_listing(&mut *tx, org, listing_id).await? {
        return Err(ApiError::not_found().into());
    }
    calendar_guard::lock_active_property(&mut tx, org, listing.property_id).await?;

    let ctx = SyncContext {
        org,
        listing: &listing,
    };
    let mut counts = SyncCounts::default();
    let mut conflicts = Vec::new();
    let mut feed_reservations = Vec::new();
    let mut feed_blocks = Vec::new();
    for event in &events {
        let is_block = is_block_summary(&event.summary);
        if is_block {
            feed_blocks.push(event.uid.clone());
        } else {
            feed_reservations.push(event.uid.clone());
        }
        if let Some(reason) =
            apply_in_savepoint(&mut tx, &ctx, event, is_block, &mut counts).await?
        {
            conflicts.push(SyncConflict {
                uid: event.uid.clone(),
                start: event.start,
                end: event.end,
                reason,
            });
        }
    }

    counts.reservations_cancelled =
        repo::cancel_missing_reservations(&mut *tx, org, listing_id, &feed_reservations, today)
            .await? as i64;
    counts.blocks_deleted =
        repo::delete_missing_blocks(&mut *tx, org, listing_id, &feed_blocks, today).await? as i64;
    repo::record_sync(&mut *tx, org, listing_id, true, None).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "ical.sync",
            entity_type: "listing",
            entity_id: Some(listing_id),
            before: None,
            after: Some(json!({
                "reservationsCreated": counts.reservations_created,
                "reservationsUpdated": counts.reservations_updated,
                "reservationsCancelled": counts.reservations_cancelled,
                "blocksCreated": counts.blocks_created,
                "blocksDeleted": counts.blocks_deleted,
                "conflicts": conflicts.len(),
            })),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(IcalSyncResult {
        listing_id,
        synced_at: now,
        reservations_created: counts.reservations_created,
        reservations_updated: counts.reservations_updated,
        reservations_cancelled: counts.reservations_cancelled,
        blocks_created: counts.blocks_created,
        blocks_deleted: counts.blocks_deleted,
        conflicts,
    })
}

struct SyncContext<'a> {
    org: Uuid,
    listing: &'a SyncListing,
}

async fn apply_in_savepoint(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &SyncContext<'_>,
    event: &RawEvent,
    is_block: bool,
    counts: &mut SyncCounts,
) -> Result<Option<String>, AppError> {
    let mut savepoint = tx.begin().await?;
    match write_event(&mut savepoint, ctx, event, is_block, counts).await {
        Ok(None) => {
            savepoint.commit().await?;
            Ok(None)
        }
        Ok(Some(reason)) => {
            savepoint.rollback().await?;
            Ok(Some(reason))
        }
        Err(err) => {
            tracing::warn!(error = %err, "iCal event could not be stored; skipped");
            savepoint.rollback().await?;
            Ok(Some("could not be stored".to_owned()))
        }
    }
}

async fn write_event(
    conn: &mut PgConnection,
    ctx: &SyncContext<'_>,
    event: &RawEvent,
    is_block: bool,
    counts: &mut SyncCounts,
) -> Result<Option<String>, AppError> {
    let listing_id = ctx.listing.id;
    let property_id = ctx.listing.property_id;
    let span = Span {
        start: event.start,
        end: event.end,
    };

    if is_block {
        let existing = repo::block_by_uid(&mut *conn, ctx.org, listing_id, &event.uid).await?;
        let conflicts = calendar_guard::find_conflicts(
            &mut *conn,
            ctx.org,
            property_id,
            span,
            existing.as_ref().map(|b| b.id),
        )
        .await?;
        if let Some(first) = conflicts.first() {
            return Ok(Some(format!("overlaps {} {}", first.kind, first.id)));
        }
        let write = repo::BlockWrite {
            starts_on: event.start,
            ends_on: event.end,
            reason: &event.summary,
        };
        match existing {
            Some(row) => {
                let unchanged = row.starts_on == event.start
                    && row.ends_on == event.end
                    && row.reason == event.summary;
                if !unchanged {
                    repo::update_block(&mut *conn, ctx.org, row.id, &write).await?;
                }
            }
            None => {
                repo::insert_block(
                    &mut *conn,
                    ctx.org,
                    property_id,
                    listing_id,
                    &event.uid,
                    &write,
                )
                .await?;
                counts.blocks_created += 1;
            }
        }
        return Ok(None);
    }

    let existing = repo::reservation_by_uid(&mut *conn, ctx.org, listing_id, &event.uid).await?;
    let conflicts = calendar_guard::find_conflicts(
        &mut *conn,
        ctx.org,
        property_id,
        span,
        existing.as_ref().map(|r| r.id),
    )
    .await?;
    if let Some(first) = conflicts.first() {
        return Ok(Some(format!("overlaps {} {}", first.kind, first.id)));
    }
    let guest_name = guest_label(ctx.listing.channel);
    let notes = notes_from(&event.summary, &event.description);
    let write = repo::ReservationWrite {
        check_in: event.start,
        check_out: event.end,
        guest_name,
        notes: &notes,
    };
    match existing {
        Some(row) => {
            let unchanged = row.check_in == event.start
                && row.check_out == event.end
                && row.guest_name == guest_name
                && row.notes == notes
                && row.status != crate::enums::ReservationStatus::Cancelled;
            if !unchanged {
                repo::update_reservation(&mut *conn, ctx.org, row.id, &write).await?;
                counts.reservations_updated += 1;
            }
        }
        None => {
            repo::insert_reservation(
                &mut *conn,
                ctx.org,
                property_id,
                listing_id,
                &event.uid,
                &write,
            )
            .await?;
            counts.reservations_created += 1;
        }
    }
    Ok(None)
}

pub fn is_block_summary(summary: &str) -> bool {
    let lower = summary.to_lowercase();
    lower.contains("not available") || lower.contains("blocked")
}

fn guest_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Airbnb => "Airbnb guest",
        Channel::Vrbo => "Vrbo guest",
        Channel::Booking => "Booking guest",
        Channel::Direct => "Direct guest",
    }
}

fn notes_from(summary: &str, description: &str) -> String {
    let mut lines = vec![summary.trim().to_owned()];
    for line in description.lines() {
        let line = line.trim();
        if line.starts_with("Reservation URL") || line.starts_with("Phone Number (Last 4 Digits)") {
            lines.push(line.to_owned());
        }
    }
    let joined = lines.join("\n");
    joined.chars().take(5000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_channel_summaries() {
        assert!(is_block_summary("Airbnb (Not available)"));
        assert!(is_block_summary("BLOCKED for maintenance"));
        assert!(!is_block_summary("Reserved"));
        assert!(!is_block_summary("Reserved - Smith party"));
    }

    #[test]
    fn notes_keep_only_the_useful_description_lines() {
        let notes = notes_from(
            "Reserved",
            "Reservation URL: https://x.test/1\nPhone Number (Last 4 Digits): 8821\nSomething else",
        );
        assert_eq!(
            notes,
            "Reserved\nReservation URL: https://x.test/1\nPhone Number (Last 4 Digits): 8821"
        );
    }
}
