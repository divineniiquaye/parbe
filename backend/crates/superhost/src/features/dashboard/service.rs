use sqlx::PgPool;
use superhost_domain::dates::{now_utc, parse_date};
use time::{Date, Duration};

use super::dto::{
    CleaningsDue, DashboardView, Occupancy, OpenTickets, PendingRequest, PendingRequests,
    ReservationSummary,
};
use super::error::invalid_date;
use super::repo::{self, SummaryRow};
use crate::auth::Actor;
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::guests::{service as guest_service, service::ContactMatch};
use crate::features::{cleaning, maintenance};

pub const OCCUPANCY_NIGHTS: i64 = 30;

pub async fn dashboard(
    db: &PgPool,
    actor: &Actor,
    date: Option<&str>,
) -> Result<DashboardView, AppError> {
    let day = match date {
        Some(raw) => parse_date(raw).ok_or_else(invalid_date)?,
        None => now_utc().date(),
    };
    let org = actor.org_id;
    let writer = matches!(
        actor.role,
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager
    );
    // Support runs the stay flow: the same figures as managers, but no occupancy and no cleanings.
    let operations = writer || actor.role == MemberRole::Support;

    let (check_ins, check_outs, pending_requests) = if operations {
        let ins = summaries(db, org, repo::check_ins(db, org, day).await?).await?;
        let outs = summaries(db, org, repo::check_outs(db, org, day).await?).await?;
        let mut conn = db.acquire().await?;
        let (count, items) = repo::pending_requests(&mut conn, org, 5).await?;
        let items = items
            .into_iter()
            .map(|row| PendingRequest {
                id: row.id,
                property_id: row.property_id,
                property_name: row.property_name,
                guest_name: row.guest_name,
                guest_count: row.guest_count,
                check_in: row.check_in,
                check_out: row.check_out,
                booking_ref: row.booking_ref,
                hold_expires_at: row.hold_expires_at,
            })
            .collect();
        (ins, outs, PendingRequests { count, items })
    } else {
        (
            Vec::new(),
            Vec::new(),
            PendingRequests {
                count: 0,
                items: Vec::new(),
            },
        )
    };
    let occupancy = if writer {
        Some(occupancy(db, org, day).await?)
    } else {
        None
    };

    let (cleaning_count, cleaning_items) =
        cleaning::service::dashboard_due(db, actor, day + Duration::days(1)).await?;
    let (open_count, urgent, tickets) = maintenance::service::dashboard_open(db, actor).await?;

    Ok(DashboardView {
        date: day,
        check_ins,
        check_outs,
        cleanings_due: CleaningsDue {
            count: cleaning_count,
            items: cleaning_items,
        },
        open_tickets: OpenTickets {
            count: open_count,
            urgent,
            items: tickets,
        },
        occupancy,
        pending_requests,
    })
}

async fn summaries(
    db: &PgPool,
    org: uuid::Uuid,
    rows: Vec<SummaryRow>,
) -> Result<Vec<ReservationSummary>, AppError> {
    let contacts: Vec<ContactMatch<'_>> = rows
        .iter()
        .map(|row| ContactMatch {
            user_id: row.guest_user_id,
            email: row.guest_email.as_deref(),
            phone: row.guest_phone.as_deref(),
        })
        .collect();
    let restrictions = guest_service::active_restriction_kinds(db, org, &contacts).await?;
    Ok(rows
        .into_iter()
        .zip(restrictions)
        .map(|(row, guest_restriction)| ReservationSummary {
            id: row.id,
            property_id: row.property_id,
            property_name: row.property_name,
            channel: row.channel,
            guest_name: row.guest_name,
            guest_count: row.guest_count,
            check_in: row.check_in,
            check_out: row.check_out,
            status: row.status,
            guest_restriction,
        })
        .collect())
}

async fn occupancy(db: &PgPool, org: uuid::Uuid, from: Date) -> Result<Occupancy, AppError> {
    let to = from + Duration::days(OCCUPANCY_NIGHTS);
    let properties = repo::active_property_count(db, org).await?;
    let booked = repo::booked_nights(db, org, from, to).await?;
    let blocked = repo::blocked_nights(db, org, from, to).await?;
    let capacity = properties * OCCUPANCY_NIGHTS;
    let percent = if capacity == 0 {
        0.0
    } else {
        ((booked as f64) * 1000.0 / capacity as f64).round() / 10.0
    };
    Ok(Occupancy {
        from,
        to,
        booked_nights: booked,
        available_nights: (capacity - blocked).max(0),
        percent,
    })
}
