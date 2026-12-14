use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use superhost_domain::dates::now_utc;
use superhost_domain::ids::new_export_token;

use super::spec::{self, Assignee, Hold, StaySpec, WebsiteBookingSpec};
use super::{SeedError, SeedSummary, Team, Tx};

pub(super) async fn demo_org(tx: &mut Tx<'_>, team: &Team) -> Result<SeedSummary, SeedError> {
    let today = now_utc().date();
    let day = |offset: i64| today + Duration::days(offset);

    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, is_storefront, default_currency, timezone, created_by)
         VALUES ($1, true, $2, $3, $4) RETURNING id",
    )
    .bind(spec::ORG_NAME)
    .bind(spec::CURRENCY)
    .bind(spec::TIMEZONE)
    .bind(team.owner)
    .fetch_one(&mut **tx)
    .await?;

    let ids = [
        team.owner,
        team.manager,
        team.cleaner,
        team.fixit,
        team.guest,
        team.support,
    ];
    for (user, id) in spec::DEMO_USERS.iter().zip(ids) {
        if let Some(role) = user.role {
            add_member(tx, org, id, role).await?;
        }
    }

    let mut properties = Vec::with_capacity(spec::PROPERTIES.len());
    for property in &spec::PROPERTIES {
        let id = add_property(tx, org, property).await?;
        set_checklist(tx, org, id, property.checklist).await?;
        properties.push(id);
    }

    let mut listings = Vec::with_capacity(spec::LISTINGS.len() + 1);
    for listing in &spec::LISTINGS {
        listings.push(
            add_listing(
                tx,
                org,
                properties[listing.property],
                listing.channel,
                listing.title,
                listing.price_minor,
                listing.status,
            )
            .await?,
        );
    }
    let draft_listing = spec::DRAFT_LISTING;
    add_listing(
        tx,
        org,
        properties[draft_listing.property],
        draft_listing.channel,
        draft_listing.title,
        draft_listing.price_minor,
        draft_listing.status,
    )
    .await?;

    for stay in &spec::STAYS {
        let reservation = add_stay(
            tx,
            org,
            stay,
            properties[stay.property],
            listings[stay.listing],
            day(stay.from),
            day(stay.to),
            team.owner,
        )
        .await?;
        // The one finished stay: its turnover is done, with every checklist item ticked.
        if stay.status == "checked_out" {
            let task = add_turnover(
                tx,
                org,
                properties[stay.property],
                Some(reservation),
                day(stay.to),
                "done",
                Some(team.cleaner),
                team.owner,
            )
            .await?;
            mark_items_done(tx, task, team.cleaner).await?;
        }
    }

    for booking in &spec::WEBSITE_BOOKINGS {
        add_website_booking(
            tx,
            org,
            booking,
            properties[booking.property],
            listings[booking.listing],
            day(booking.from),
            day(booking.to),
            team.guest,
        )
        .await?;
    }

    for (property, listing, from, to, reason) in spec::BLOCKS {
        sqlx::query(
            "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(org)
        .bind(properties[property])
        .bind(listings[listing])
        .bind(day(from))
        .bind(day(to))
        .bind(reason)
        .bind(team.owner)
        .execute(&mut **tx)
        .await?;
    }

    // Two cleanings still to do for the cleaner: today at Labone, tomorrow at East Legon.
    add_turnover(
        tx,
        org,
        properties[1],
        None,
        day(0),
        "scheduled",
        Some(team.cleaner),
        team.owner,
    )
    .await?;
    add_turnover(
        tx,
        org,
        properties[2],
        None,
        day(1),
        "scheduled",
        Some(team.cleaner),
        team.owner,
    )
    .await?;

    let mut ticket_ids = Vec::with_capacity(spec::TICKETS.len());
    for ticket in &spec::TICKETS {
        let assignee = match ticket.assignee {
            Assignee::Nobody => None,
            Assignee::Fixit => Some(team.fixit),
        };
        let reporter = match ticket.assignee {
            Assignee::Nobody | Assignee::Fixit => team.owner,
        };
        let id = add_ticket(
            tx,
            org,
            properties[ticket.property],
            reporter,
            ticket,
            assignee,
        )
        .await?;
        add_ticket_comment(tx, org, id, reporter).await?;
        ticket_ids.push(id);
        if ticket.status == "resolved" {
            sqlx::query(
                "UPDATE app.maintenance_tickets
                    SET resolved_at = now() - interval '2 days'
                  WHERE id = $1",
            )
            .bind(id)
            .execute(&mut **tx)
            .await?;
        }
    }

    let expenses =
        super::expenses::demo_org(tx, org, team.owner, &properties, &ticket_ids, today).await?;
    let engagement =
        super::engagement::demo_org(tx, org, team, &properties, &listings, today).await?;
    let notification = super::notifications::demo_org(tx, org, team, now_utc()).await?;

    Ok(SeedSummary {
        org_id: org,
        deleted_orgs: 0,
        properties: spec::PROPERTIES.len(),
        listings: spec::LISTINGS.len() + 1,
        reservations: spec::STAYS.len() + spec::WEBSITE_BOOKINGS.len() + engagement.reservations,
        blocks: spec::BLOCKS.len(),
        turnovers: 3,
        tickets: spec::TICKETS.len(),
        expenses,
        bot_answers: engagement.bot_answers,
        canned_replies: engagement.canned_replies,
        chats: engagement.chats,
        reviews: engagement.reviews,
        restrictions: engagement.restrictions,
        payment_attempts: engagement.payment_attempts,
        refunds: engagement.refunds,
        analytics_events: engagement.analytics_events,
        providers: 0,
        notification_logs: notification.logs,
        notification_attempts: notification.attempts,
        notification_events: notification.events,
        notifications: notification.notifications,
    })
}

async fn add_member(tx: &mut Tx<'_>, org: Uuid, user: Uuid, role: &str) -> Result<(), SeedError> {
    sqlx::query(
        "INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, $3::app.member_role)",
    )
    .bind(org)
    .bind(user)
    .bind(role)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn add_property(
    tx: &mut Tx<'_>,
    org: Uuid,
    spec: &spec::PropertySpec,
) -> Result<Uuid, SeedError> {
    let (bedrooms, bathrooms, half, max_guests) = spec.layout;
    let (wifi_name, wifi_password, door_code) = spec.vault;
    let amenities: Vec<String> = spec.amenities.iter().map(|a| (*a).to_owned()).collect();
    let published_at: Option<OffsetDateTime> = spec.published.then(now_utc);
    Ok(sqlx::query_scalar(
        "INSERT INTO app.properties (
             org_id, name, address_line1, address_line2, city, region, postal_code, country_code,
             timezone, bedrooms, bathrooms, half_bathrooms, max_guests, wifi_name, wifi_password,
             door_code, parking_info, house_rules, amenities, notes, slug, published_at,
             public_title, public_summary, public_description, neighbourhood, min_nights, max_nights)
         VALUES ($1, $2, $3, $4, 'Accra', 'Greater Accra', $5, 'GH', $6, $7, $8, $9, $10, $11, $12,
                 $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25)
         RETURNING id",
    )
    .bind(org)
    .bind(spec.name)
    .bind(spec.address_line1)
    .bind(spec.address_line2)
    .bind(spec.postal_code)
    .bind(spec::TIMEZONE)
    .bind(bedrooms)
    .bind(bathrooms)
    .bind(half)
    .bind(max_guests)
    .bind(wifi_name)
    .bind(wifi_password)
    .bind(door_code)
    .bind("Secure parking for one car")
    .bind(spec.house_rules)
    .bind(amenities)
    .bind("Staff notes: keys are in the lockbox, spare linen in the hall cupboard.")
    .bind(spec.slug)
    .bind(published_at)
    .bind(spec.public_title)
    .bind(spec.public_summary)
    .bind(spec.public_description)
    .bind(spec.neighbourhood)
    .bind(spec.min_nights)
    .bind(spec.max_nights)
    .fetch_one(&mut **tx)
    .await?)
}

async fn set_checklist(
    tx: &mut Tx<'_>,
    org: Uuid,
    property: Uuid,
    items: &[&str],
) -> Result<(), SeedError> {
    for (position, label) in items.iter().enumerate() {
        sqlx::query(
            "INSERT INTO app.property_checklist_items (org_id, property_id, position, label)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(org)
        .bind(property)
        .bind(i32::try_from(position).unwrap_or(i32::MAX))
        .bind(label)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn add_listing(
    tx: &mut Tx<'_>,
    org: Uuid,
    property: Uuid,
    channel: &str,
    title: &str,
    price_minor: i64,
    status: &str,
) -> Result<Uuid, SeedError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO app.listings
             (org_id, property_id, channel, title, nightly_price_minor, currency, status,
              ical_export_token)
         VALUES ($1, $2, $3::app.channel, $4, $5, $6, $7::app.listing_status, $8)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(channel)
    .bind(title)
    .bind(price_minor)
    .bind(spec::CURRENCY)
    .bind(status)
    .bind(new_export_token())
    .fetch_one(&mut **tx)
    .await?)
}

#[allow(clippy::too_many_arguments)] // the dates and ids the insert binds; a struct would only rename them
async fn add_stay(
    tx: &mut Tx<'_>,
    org: Uuid,
    stay: &StaySpec,
    property: Uuid,
    listing: Uuid,
    check_in: Date,
    check_out: Date,
    created_by: Uuid,
) -> Result<Uuid, SeedError> {
    let currency = stay.total_minor.map(|_| spec::CURRENCY);
    Ok(sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, source, status, guest_name, guest_count, check_in,
             check_out, total_minor, currency, created_by, checked_in_at, checked_out_at,
             cancelled_at)
         VALUES ($1, $2, $3, 'manual', $4::app.reservation_status, $5, 2, $6, $7, $8, $9, $10,
                 CASE WHEN $4::text IN ('checked_in', 'checked_out')
                      THEN ($6::date)::timestamptz + interval '15 hours' END,
                 CASE WHEN $4::text = 'checked_out'
                      THEN ($7::date)::timestamptz + interval '11 hours' END,
                 CASE WHEN $4::text = 'cancelled' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(stay.status)
    .bind(stay.guest)
    .bind(check_in)
    .bind(check_out)
    .bind(stay.total_minor)
    .bind(currency)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await?)
}

#[allow(clippy::too_many_arguments)] // a struct would only rename the columns the insert needs
async fn add_website_booking(
    tx: &mut Tx<'_>,
    org: Uuid,
    booking: &WebsiteBookingSpec,
    property: Uuid,
    listing: Uuid,
    check_in: Date,
    check_out: Date,
    guest: Uuid,
) -> Result<Uuid, SeedError> {
    let now = now_utc();
    let (hold_expires_at, confirmed_at) = match booking.hold {
        Hold::Confirmed => (None, Some(now)),
        Hold::Live => (Some(now + Duration::hours(18)), None),
        Hold::Expired => (Some(now - Duration::hours(24)), None),
    };
    let guest_user = &spec::DEMO_USERS[4];
    Ok(sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, source, status, guest_name, guest_email, guest_phone,
             guest_count, check_in, check_out, total_minor, currency, created_by, guest_user_id,
             booking_ref, hold_expires_at, payment_status, confirmed_at)
         VALUES ($1, $2, $3, 'website', $4::app.reservation_status, $5, $6, $7, 2, $8, $9, $10,
                 $11, $12, $12, $13, $14, 'not_required', $15)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(booking.status)
    .bind(guest_user.name)
    .bind(guest_user.email)
    .bind(guest_user.phone)
    .bind(check_in)
    .bind(check_out)
    .bind(booking.total_minor)
    .bind(spec::CURRENCY)
    .bind(guest)
    .bind(booking.booking_ref)
    .bind(hold_expires_at)
    .bind(confirmed_at)
    .fetch_one(&mut **tx)
    .await?)
}

async fn mark_items_done(tx: &mut Tx<'_>, task: Uuid, cleaner: Uuid) -> Result<(), SeedError> {
    sqlx::query(
        "UPDATE app.cleaning_task_items
            SET done = true, done_at = now(), done_by = $2
          WHERE task_id = $1",
    )
    .bind(task)
    .bind(cleaner)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)] // mirrors the columns of app.cleaning_tasks
async fn add_turnover(
    tx: &mut Tx<'_>,
    org: Uuid,
    property: Uuid,
    reservation: Option<Uuid>,
    scheduled_for: Date,
    status: &str,
    assignee: Option<Uuid>,
    created_by: Uuid,
) -> Result<Uuid, SeedError> {
    let task: Uuid = sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks (
             org_id, property_id, reservation_id, kind, status, scheduled_for, assignee_user_id,
             completed_at, created_by)
         VALUES ($1, $2, $3, 'turnover', $4::app.cleaning_status, $5, $6,
                 CASE WHEN $4::text = 'done' THEN now() END, $7)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(reservation)
    .bind(status)
    .bind(scheduled_for)
    .bind(assignee)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO app.cleaning_task_items (org_id, task_id, position, label)
         SELECT c.org_id, $2, c.position, c.label
           FROM app.property_checklist_items c
          WHERE c.org_id = $1 AND c.property_id = $3
          ORDER BY c.position",
    )
    .bind(org)
    .bind(task)
    .bind(property)
    .execute(&mut **tx)
    .await?;
    Ok(task)
}

async fn add_ticket(
    tx: &mut Tx<'_>,
    org: Uuid,
    property: Uuid,
    reporter: Uuid,
    ticket: &spec::TicketSpec,
    assignee: Option<Uuid>,
) -> Result<Uuid, SeedError> {
    let currency = ticket.cost_minor.map(|_| spec::CURRENCY);
    Ok(sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (
             org_id, property_id, title, description, priority, status, assignee_user_id,
             vendor_name, cost_minor, cost_currency, reported_by, resolved_at)
         VALUES ($1, $2, $3, $4, $5::app.ticket_priority, $6::app.ticket_status, $7, $8, $9, $10,
                 $11, CASE WHEN $6::text = 'resolved' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(ticket.title)
    .bind(ticket.description)
    .bind(ticket.priority)
    .bind(ticket.status)
    .bind(assignee)
    .bind(ticket.vendor)
    .bind(ticket.cost_minor)
    .bind(currency)
    .bind(reporter)
    .fetch_one(&mut **tx)
    .await?)
}

async fn add_ticket_comment(
    tx: &mut Tx<'_>,
    org: Uuid,
    ticket: Uuid,
    author: Uuid,
) -> Result<(), SeedError> {
    sqlx::query(
        "INSERT INTO app.ticket_comments (org_id, ticket_id, author_user_id, body)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(org)
    .bind(ticket)
    .bind(author)
    .bind("On it, keep me posted.")
    .execute(&mut **tx)
    .await?;
    Ok(())
}
