use time::{Date, Duration, OffsetDateTime, PrimitiveDateTime, Time};
use uuid::Uuid;

use super::spec::{self, ChatState, DemoBookingSpec, DemoStaySpec, PaymentAttemptSpec, ReviewSpec};
use super::{SeedError, Team, Tx};

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct EngagementCounts {
    pub reservations: usize,
    pub bot_answers: usize,
    pub canned_replies: usize,
    pub chats: usize,
    pub reviews: usize,
    pub restrictions: usize,
    pub payment_attempts: usize,
    pub refunds: usize,
    pub analytics_events: usize,
}

struct NewStay<'a> {
    property: Uuid,
    listing: Uuid,
    source: &'a str,
    status: &'a str,
    guest_name: &'a str,
    guest_email: Option<&'a str>,
    guest_phone: Option<&'a str>,
    guest_user_id: Option<Uuid>,
    booking_ref: Option<&'a str>,
    check_in: Date,
    check_out: Date,
    total_minor: Option<i64>,
    payment_status: &'a str,
    payment_amount_minor: Option<i64>,
    payment_reference: Option<&'a str>,
    confirmed_at: Option<OffsetDateTime>,
    paid_at: Option<OffsetDateTime>,
    checked_in_at: Option<OffsetDateTime>,
    checked_out_at: Option<OffsetDateTime>,
    created_by: Uuid,
}

pub(super) async fn demo_org(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    today: Date,
) -> Result<EngagementCounts, SeedError> {
    widen_release_marker(tx).await?;
    let bot_answers = add_bot_answers(tx, org).await?;
    let canned_replies = add_canned_replies(tx, org).await?;
    let chats = add_chats(tx, org, team).await?;

    let mut reservations = 0;
    let reviews = add_reviews(
        tx,
        org,
        team,
        properties,
        listings,
        today,
        &mut reservations,
    )
    .await?;
    add_review_demo_stays(
        tx,
        org,
        team,
        properties,
        listings,
        today,
        &mut reservations,
    )
    .await?;
    let restrictions = add_restrictions(
        tx,
        org,
        team,
        properties,
        listings,
        today,
        &mut reservations,
    )
    .await?;
    let (payment_attempts, refunds) = add_payments(
        tx,
        org,
        team,
        properties,
        listings,
        today,
        &mut reservations,
    )
    .await?;
    let analytics_events = add_analytics(tx, org, properties, today).await?;

    Ok(EngagementCounts {
        reservations,
        bot_answers,
        canned_replies,
        chats,
        reviews,
        restrictions,
        payment_attempts,
        refunds,
        analytics_events,
    })
}

async fn widen_release_marker(tx: &mut Tx<'_>) -> Result<(), SeedError> {
    sqlx::query(
        "INSERT INTO app.release_markers (name, at)
         VALUES ('guest_engagement', now() - interval '30 days')
         ON CONFLICT (name) DO UPDATE
             SET at = LEAST(app.release_markers.at, EXCLUDED.at)",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn hash(tx: &mut Tx<'_>, seed: &str) -> Result<String, SeedError> {
    Ok(
        sqlx::query_scalar("SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')")
            .bind(seed)
            .fetch_one(&mut **tx)
            .await?,
    )
}

fn at(date: Date, hours: i64) -> OffsetDateTime {
    PrimitiveDateTime::new(date, Time::MIDNIGHT).assume_utc() + Duration::hours(hours)
}

// ---------------------------------------------------------------------------------------------
// Chat catalogue and conversations
// ---------------------------------------------------------------------------------------------

async fn add_bot_answers(tx: &mut Tx<'_>, org: Uuid) -> Result<usize, SeedError> {
    for (position, answer) in spec::BOT_ANSWERS.iter().enumerate() {
        sqlx::query(
            "INSERT INTO app.chat_bot_answers (org_id, question, answer, position)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(org)
        .bind(answer.question)
        .bind(answer.answer)
        .bind(i32::try_from(position).unwrap_or(i32::MAX))
        .execute(&mut **tx)
        .await?;
    }
    Ok(spec::BOT_ANSWERS.len())
}

async fn add_canned_replies(tx: &mut Tx<'_>, org: Uuid) -> Result<usize, SeedError> {
    for (position, reply) in spec::CANNED_REPLIES.iter().enumerate() {
        sqlx::query(
            "INSERT INTO app.chat_canned_replies (org_id, title, body, position)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(org)
        .bind(reply.title)
        .bind(reply.body)
        .bind(i32::try_from(position).unwrap_or(i32::MAX))
        .execute(&mut **tx)
        .await?;
    }
    Ok(spec::CANNED_REPLIES.len())
}

async fn add_chats(tx: &mut Tx<'_>, org: Uuid, team: &Team) -> Result<usize, SeedError> {
    let now = superhost_domain::dates::now_utc();
    for chat in &spec::CHATS {
        let token_hash = hash(tx, chat.token).await?;
        let created_at = match chat.state {
            ChatState::Waiting => now - Duration::hours(2) - Duration::minutes(5),
            ChatState::Answered => now - Duration::hours(25),
            ChatState::Closed => now - Duration::hours(49),
        };
        let visitor: Uuid = sqlx::query_scalar(
            "INSERT INTO app.chat_visitors (org_id, token_hash, created_at, last_seen_at)
             VALUES ($1, $2, $3, $3)
             RETURNING id",
        )
        .bind(org)
        .bind(token_hash)
        .bind(created_at)
        .fetch_one(&mut **tx)
        .await?;

        match chat.state {
            ChatState::Waiting => {
                let awaiting = now - Duration::hours(2) - Duration::minutes(5);
                let conversation = insert_conversation(
                    tx,
                    org,
                    visitor,
                    "open",
                    chat,
                    Some(awaiting),
                    Some(awaiting),
                    Some(awaiting),
                    None,
                    None,
                    created_at,
                    now - Duration::hours(2),
                    2,
                    2,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    1,
                    "visitor",
                    None,
                    "Hello, is the Osu garden flat available for the first weekend of next month?",
                    awaiting,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    2,
                    "bot",
                    None,
                    "Thanks. A member of the Ebaar Homes team will reply here.",
                    now - Duration::hours(2),
                )
                .await?;
            }
            ChatState::Answered => {
                let handoff = now - Duration::hours(25);
                let reply = now - Duration::hours(24);
                let conversation = insert_conversation(
                    tx,
                    org,
                    visitor,
                    "open",
                    chat,
                    None,
                    Some(handoff),
                    Some(handoff),
                    Some(reply),
                    None,
                    created_at,
                    reply,
                    3,
                    3,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    1,
                    "visitor",
                    None,
                    "How do I pay for my booking?",
                    handoff,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    2,
                    "bot",
                    None,
                    "Thanks. A member of the Ebaar Homes team will reply here.",
                    handoff + Duration::minutes(1),
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    3,
                    "staff",
                    Some(team.support),
                    "Open your booking page and choose Pay. The link is also in your confirmation email.",
                    reply,
                )
                .await?;
            }
            ChatState::Closed => {
                let handoff = now - Duration::hours(49);
                let reply = now - Duration::hours(47);
                let conversation = insert_conversation(
                    tx,
                    org,
                    visitor,
                    "closed",
                    chat,
                    None,
                    Some(handoff),
                    None,
                    Some(reply),
                    Some((now - Duration::hours(46), team.manager)),
                    created_at,
                    reply,
                    2,
                    2,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    1,
                    "visitor",
                    None,
                    "Can I add an extra night to my stay?",
                    handoff,
                )
                .await?;
                add_message(
                    tx,
                    org,
                    conversation,
                    2,
                    "staff",
                    Some(team.manager),
                    "We have added the extra night to your booking and sent the updated confirmation.",
                    reply,
                )
                .await?;
            }
        }
    }
    Ok(spec::CHATS.len())
}

#[allow(clippy::too_many_arguments)] // the columns of the one INSERT; a struct would only rename them
async fn insert_conversation(
    tx: &mut Tx<'_>,
    org: Uuid,
    visitor: Uuid,
    status: &str,
    chat: &spec::ChatSpec,
    awaiting_since: Option<OffsetDateTime>,
    handoff_at: Option<OffsetDateTime>,
    ack_for: Option<OffsetDateTime>,
    first_staff_reply_at: Option<OffsetDateTime>,
    closed: Option<(OffsetDateTime, Uuid)>,
    created_at: OffsetDateTime,
    last_message_at: OffsetDateTime,
    last_seq: i32,
    read_seq: i32,
) -> Result<Uuid, SeedError> {
    let (closed_at, closed_by) = match closed {
        Some((at, by)) => (Some(at), Some(by)),
        None => (None, None),
    };
    Ok(sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (
             org_id, visitor_id, status, contact_name, contact_email, handoff_at, awaiting_since,
             ack_for, escalated_for, last_seq, visitor_read_seq, visitor_notified_seq, first_page,
             first_staff_reply_at, last_message_at, closed_at, closed_by, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL, $9, $10, $10, $11, $12, $13, $14, $15, $16)
         RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(status)
    .bind(chat.contact_name)
    .bind(chat.contact_email)
    .bind(handoff_at)
    .bind(awaiting_since)
    .bind(ack_for)
    .bind(last_seq)
    .bind(read_seq)
    .bind(chat.first_page)
    .bind(first_staff_reply_at)
    .bind(last_message_at)
    .bind(closed_at)
    .bind(closed_by)
    .bind(created_at)
    .fetch_one(&mut **tx)
    .await?)
}

#[allow(clippy::too_many_arguments)] // one message's columns
async fn add_message(
    tx: &mut Tx<'_>,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    author_kind: &str,
    author_user_id: Option<Uuid>,
    body: &str,
    created_at: OffsetDateTime,
) -> Result<(), SeedError> {
    sqlx::query(
        "INSERT INTO app.chat_messages
             (org_id, conversation_id, seq, author_kind, author_user_id, body, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(author_kind)
    .bind(author_user_id)
    .bind(body)
    .bind(created_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Reviews and the two review demos
// ---------------------------------------------------------------------------------------------

async fn add_reviews(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    today: Date,
    reservations: &mut usize,
) -> Result<usize, SeedError> {
    for (index, review) in spec::REVIEWS.iter().enumerate() {
        let check_in = today + Duration::days(review.from);
        let check_out = today + Duration::days(review.to);
        let submitted_at = at(check_out, 11) + Duration::days(2);
        let requested_at = at(check_out, 11) + Duration::days(1);
        let reservation = insert_stay(
            tx,
            org,
            &NewStay {
                property: properties[review.property],
                listing: listings[review.listing],
                source: if review.website { "website" } else { "manual" },
                status: "checked_out",
                guest_name: review.guest_name,
                guest_email: Some(review.guest_email),
                guest_phone: None,
                guest_user_id: review.website.then_some(team.guest),
                booking_ref: review.website.then_some(review.booking_ref),
                check_in,
                check_out,
                total_minor: Some(review.total_minor),
                payment_status: "not_required",
                payment_amount_minor: None,
                payment_reference: None,
                confirmed_at: review.website.then(|| at(check_in, 10)),
                paid_at: None,
                checked_in_at: Some(at(check_in, 15)),
                checked_out_at: Some(at(check_out, 11)),
                created_by: if review.website {
                    team.guest
                } else {
                    team.owner
                },
            },
        )
        .await?;
        *reservations += 1;

        let token_hash = hash(tx, &format!("seed-review-{index}")).await?;
        let request = insert_review_request(
            tx,
            org,
            reservation,
            "manual",
            &token_hash,
            Some(team.owner),
            requested_at,
            requested_at + Duration::days(30),
            Some(submitted_at),
        )
        .await?;
        insert_review(
            tx,
            org,
            reservation,
            properties[review.property],
            request,
            review.website.then_some(team.guest),
            review,
            check_in,
            submitted_at,
        )
        .await?;
    }
    Ok(spec::REVIEWS.len())
}

#[allow(clippy::too_many_arguments)] // the columns of one review; a struct would only rename them
async fn insert_review(
    tx: &mut Tx<'_>,
    org: Uuid,
    reservation: Uuid,
    property: Uuid,
    request: Uuid,
    guest_user_id: Option<Uuid>,
    review: &ReviewSpec,
    check_in: Date,
    submitted_at: OffsetDateTime,
) -> Result<(), SeedError> {
    let (status, hidden_reason, hidden_by, hidden_at) = match review.hidden_reason {
        Some(reason) => (
            "hidden",
            Some(reason),
            Some(review_hidden_by(tx, org).await?),
            Some(submitted_at + Duration::hours(12)),
        ),
        None => ("published", None, None, None),
    };
    let [
        overall,
        cleanliness,
        accuracy,
        communication,
        location,
        value,
    ] = review.scores;
    sqlx::query(
        "INSERT INTO app.reviews (
             org_id, reservation_id, property_id, request_id, guest_user_id, display_name,
             overall, cleanliness, accuracy, communication, location, value, comment, stay_month,
             status, hidden_reason, hidden_by, hidden_at, submitted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                 date_trunc('month', $14::date)::date, $15, $16, $17, $18, $19)",
    )
    .bind(org)
    .bind(reservation)
    .bind(property)
    .bind(request)
    .bind(guest_user_id)
    .bind(review.display_name)
    .bind(overall)
    .bind(cleanliness)
    .bind(accuracy)
    .bind(communication)
    .bind(location)
    .bind(value)
    .bind(review.comment)
    .bind(check_in)
    .bind(status)
    .bind(hidden_reason)
    .bind(hidden_by)
    .bind(hidden_at)
    .bind(submitted_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn review_hidden_by(tx: &mut Tx<'_>, org: Uuid) -> Result<Uuid, SeedError> {
    Ok(sqlx::query_scalar(
        "SELECT user_id FROM app.members
          WHERE org_id = $1 AND role = 'owner'
          ORDER BY created_at, user_id
          LIMIT 1",
    )
    .bind(org)
    .fetch_one(&mut **tx)
    .await?)
}

async fn add_review_demo_stays(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    today: Date,
    reservations: &mut usize,
) -> Result<(), SeedError> {
    let now = superhost_domain::dates::now_utc();
    for stay in [&spec::AUTO_REVIEW_STAY, &spec::MANUAL_REQUEST_STAY] {
        let check_in = today + Duration::days(stay.from);
        let check_out = today + Duration::days(stay.to);
        let reservation = insert_stay(
            tx,
            org,
            &manual_stay(stay, properties, listings, team, check_in, check_out, now),
        )
        .await?;
        *reservations += 1;

        if stay.status == "checked_in" {
            let token_hash = hash(tx, "seed-review-open-manual").await?;
            insert_review_request(
                tx,
                org,
                reservation,
                "manual",
                &token_hash,
                Some(team.support),
                now - Duration::hours(1),
                now + Duration::days(30),
                None,
            )
            .await?;
        }
    }
    Ok(())
}

fn manual_stay<'a>(
    stay: &'a DemoStaySpec,
    properties: &[Uuid],
    listings: &[Uuid],
    team: &Team,
    check_in: Date,
    check_out: Date,
    now: OffsetDateTime,
) -> NewStay<'a> {
    NewStay {
        property: properties[stay.property],
        listing: listings[stay.listing],
        source: "manual",
        status: stay.status,
        guest_name: stay.guest_name,
        guest_email: Some(stay.guest_email),
        guest_phone: stay.guest_phone,
        guest_user_id: None,
        booking_ref: None,
        check_in,
        check_out,
        total_minor: Some(stay.total_minor),
        payment_status: "not_required",
        payment_amount_minor: None,
        payment_reference: None,
        confirmed_at: None,
        paid_at: None,
        checked_in_at: stay
            .checked_in_hours_ago
            .map(|hours| now - Duration::hours(hours))
            .or_else(|| {
                (stay.status == "checked_in" || stay.status == "checked_out")
                    .then(|| at(check_in, 15))
            }),
        checked_out_at: stay
            .checked_out_hours_ago
            .map(|hours| now - Duration::hours(hours))
            .or_else(|| (stay.status == "checked_out").then(|| at(check_out, 11))),
        created_by: team.owner,
    }
}

// ---------------------------------------------------------------------------------------------
// Restrictions
// ---------------------------------------------------------------------------------------------

async fn add_restrictions(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    today: Date,
    reservations: &mut usize,
) -> Result<usize, SeedError> {
    let stay = &spec::SUSPENDED_CONTACT_STAY;
    insert_stay(
        tx,
        org,
        &manual_stay(
            stay,
            properties,
            listings,
            team,
            today + Duration::days(stay.from),
            today + Duration::days(stay.to),
            superhost_domain::dates::now_utc(),
        ),
    )
    .await?;
    *reservations += 1;

    insert_contact_restriction(
        tx,
        org,
        team.owner,
        stay.guest_email,
        "suspended",
        Some(today + Duration::days(7)),
        "The guest moved a stay twice at short notice; new requests are paused while we review the next one.",
    )
    .await?;

    let booking = &spec::BANNED_BOOKING;
    insert_website_booking(
        tx,
        org,
        team,
        properties,
        listings,
        booking,
        today + Duration::days(booking.from),
        today + Duration::days(booking.to),
        superhost_domain::dates::now_utc(),
    )
    .await?;
    *reservations += 1;

    insert_contact_restriction(
        tx,
        org,
        team.manager,
        booking.guest_email,
        "banned",
        None,
        "A confirmed booking is unpaid; staff are reviewing the booking before accepting another.",
    )
    .await?;

    Ok(2)
}

async fn insert_contact_restriction(
    tx: &mut Tx<'_>,
    org: Uuid,
    actor: Uuid,
    email: &str,
    kind: &str,
    until_on: Option<Date>,
    reason: &str,
) -> Result<(), SeedError> {
    let (email_norm, guest_key): (String, String) =
        sqlx::query_as("SELECT app.normalise_email($1), 'e_' || md5(app.normalise_email($1))")
            .bind(email)
            .fetch_one(&mut **tx)
            .await?;
    sqlx::query(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, email_norm, kind, until_on, reason, created_by, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, now() - interval '2 days')",
    )
    .bind(org)
    .bind(guest_key)
    .bind(email_norm)
    .bind(kind)
    .bind(until_on)
    .bind(reason)
    .bind(actor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Payments and recorded refunds
// ---------------------------------------------------------------------------------------------

async fn add_payments(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    today: Date,
    reservations: &mut usize,
) -> Result<(usize, usize), SeedError> {
    let now = superhost_domain::dates::now_utc();
    let booking = &spec::PAID_BOOKING;
    insert_website_booking(
        tx,
        org,
        team,
        properties,
        listings,
        booking,
        today + Duration::days(booking.from),
        today + Duration::days(booking.to),
        now,
    )
    .await?;
    *reservations += 1;

    let paid_reservation: (Uuid,) = sqlx::query_as(
        "SELECT id FROM app.reservations
          WHERE org_id = $1 AND booking_ref = $2",
    )
    .bind(org)
    .bind(spec::PAID_BOOKING.booking_ref)
    .fetch_one(&mut **tx)
    .await?;

    let mut paid_attempt = None;
    for attempt in &spec::PAYMENT_ATTEMPTS {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO app.payment_attempts (
                 org_id, reservation_id, reference, amount_minor, currency, status,
                 provider_transaction_id, paid_at, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             RETURNING id",
        )
        .bind(org)
        .bind(paid_reservation.0)
        .bind(attempt.reference)
        .bind(attempt.amount_minor)
        .bind(spec::CURRENCY)
        .bind(attempt.status)
        .bind(provider_transaction_id(attempt))
        .bind(
            attempt
                .paid_minutes_ago
                .map(|minutes| now - Duration::minutes(minutes)),
        )
        .bind(now - Duration::minutes(attempt.created_minutes_ago))
        .fetch_one(&mut **tx)
        .await?;
        if attempt.status == "paid" {
            paid_attempt = Some(id);
        }
    }
    let Some(paid_attempt) = paid_attempt else {
        return Err(SeedError::refused(
            "the engagement seed needs one paid payment attempt",
        ));
    };

    insert_refund(
        tx,
        org,
        paid_reservation.0,
        paid_attempt,
        spec::PROCESSED_REFUND_ID,
        spec::PROCESSED_REFUND_MINOR,
        "processed",
        Some(now - Duration::hours(24)),
        now - Duration::hours(30),
        now - Duration::hours(24),
    )
    .await?;
    insert_refund(
        tx,
        org,
        paid_reservation.0,
        paid_attempt,
        spec::PENDING_REFUND_ID,
        spec::PENDING_REFUND_MINOR,
        "pending",
        None,
        now - Duration::hours(12),
        now,
    )
    .await?;

    Ok((spec::PAYMENT_ATTEMPTS.len(), 2))
}

fn provider_transaction_id(attempt: &PaymentAttemptSpec) -> Option<i64> {
    (attempt.status == "paid").then_some(spec::PAID_ATTEMPT_PROVIDER_ID)
}

#[allow(clippy::too_many_arguments)] // one refund's columns
async fn insert_refund(
    tx: &mut Tx<'_>,
    org: Uuid,
    reservation: Uuid,
    attempt: Uuid,
    provider_refund_id: i64,
    amount_minor: i64,
    status: &str,
    processed_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
    last_checked_at: OffsetDateTime,
) -> Result<(), SeedError> {
    sqlx::query(
        "INSERT INTO app.payment_refunds (
             org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
             status, processed_at, last_checked_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(org)
    .bind(reservation)
    .bind(attempt)
    .bind(provider_refund_id)
    .bind(amount_minor)
    .bind(spec::CURRENCY)
    .bind(status)
    .bind(processed_at)
    .bind(last_checked_at)
    .bind(created_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)] // the booking spec and the dates it binds
async fn insert_website_booking(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    properties: &[Uuid],
    listings: &[Uuid],
    booking: &DemoBookingSpec,
    check_in: Date,
    check_out: Date,
    now: OffsetDateTime,
) -> Result<Uuid, SeedError> {
    let confirmed_at = booking
        .confirmed_hours_ago
        .map(|hours| now - Duration::hours(hours));
    let paid_at = booking
        .paid_hours_ago
        .map(|hours| now - Duration::hours(hours));
    insert_stay(
        tx,
        org,
        &NewStay {
            property: properties[booking.property],
            listing: listings[booking.listing],
            source: "website",
            status: booking.status,
            guest_name: booking.guest_name,
            guest_email: Some(booking.guest_email),
            guest_phone: booking.guest_phone,
            guest_user_id: booking.link_guest.then_some(team.guest),
            booking_ref: Some(booking.booking_ref),
            check_in,
            check_out,
            total_minor: Some(booking.total_minor),
            payment_status: booking.payment_status,
            payment_amount_minor: (booking.payment_status == "paid").then_some(booking.total_minor),
            payment_reference: (booking.payment_status == "paid")
                .then_some(spec::PAID_ATTEMPT_REFERENCE),
            confirmed_at,
            paid_at,
            checked_in_at: None,
            checked_out_at: None,
            created_by: if booking.link_guest {
                team.guest
            } else {
                team.owner
            },
        },
    )
    .await
}

#[allow(clippy::too_many_arguments)] // the columns of one request; a struct would only rename them
async fn insert_review_request(
    tx: &mut Tx<'_>,
    org: Uuid,
    reservation: Uuid,
    kind: &str,
    token_hash: &str,
    requested_by: Option<Uuid>,
    created_at: OffsetDateTime,
    expires_at: OffsetDateTime,
    used_at: Option<OffsetDateTime>,
) -> Result<Uuid, SeedError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO app.review_requests (
             org_id, reservation_id, kind, token_hash, requested_by, email_status, expires_at,
             used_at, created_at)
         VALUES ($1, $2, $3, $4, $5, 'logged', $6, $7, $8)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(kind)
    .bind(token_hash)
    .bind(requested_by)
    .bind(expires_at)
    .bind(used_at)
    .bind(created_at)
    .fetch_one(&mut **tx)
    .await?)
}

async fn insert_stay(tx: &mut Tx<'_>, org: Uuid, stay: &NewStay<'_>) -> Result<Uuid, SeedError> {
    let currency = stay.total_minor.map(|_| spec::CURRENCY);
    let payment_currency = stay.payment_amount_minor.map(|_| spec::CURRENCY);
    Ok(sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, source, status, guest_name, guest_email, guest_phone,
             guest_count, check_in, check_out, total_minor, currency, created_by, guest_user_id,
             booking_ref, payment_status, payment_amount_minor, payment_currency, payment_reference,
             confirmed_at, paid_at, checked_in_at, checked_out_at)
         VALUES ($1, $2, $3, $4::app.calendar_source, $5::app.reservation_status, $6, $7, $8, 2,
                 $9, $10, $11, $12, $13, $14, $15, $16::app.payment_status, $17, $18, $19, $20,
                 $21, $22, $23)
         RETURNING id",
    )
    .bind(org)
    .bind(stay.property)
    .bind(stay.listing)
    .bind(stay.source)
    .bind(stay.status)
    .bind(stay.guest_name)
    .bind(stay.guest_email)
    .bind(stay.guest_phone)
    .bind(stay.check_in)
    .bind(stay.check_out)
    .bind(stay.total_minor)
    .bind(currency)
    .bind(stay.created_by)
    .bind(stay.guest_user_id)
    .bind(stay.booking_ref)
    .bind(stay.payment_status)
    .bind(stay.payment_amount_minor)
    .bind(payment_currency)
    .bind(stay.payment_reference)
    .bind(stay.confirmed_at)
    .bind(stay.paid_at)
    .bind(stay.checked_in_at)
    .bind(stay.checked_out_at)
    .fetch_one(&mut **tx)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Analytics
// ---------------------------------------------------------------------------------------------

async fn add_analytics(
    tx: &mut Tx<'_>,
    org: Uuid,
    properties: &[Uuid],
    today: Date,
) -> Result<usize, SeedError> {
    let mut written = 0;
    for day_offset in 0..spec::ANALYTICS_DAYS {
        let date = today - Duration::days(spec::ANALYTICS_DAYS - 1 - day_offset);
        for (index, path) in spec::ANALYTICS_PATHS.iter().enumerate() {
            let referrer = spec::ANALYTICS_REFERRERS[(usize::try_from(day_offset).unwrap_or(0)
                + index)
                % spec::ANALYTICS_REFERRERS.len()];
            let country = spec::ANALYTICS_COUNTRIES[(usize::try_from(day_offset).unwrap_or(0) * 2
                + index)
                % spec::ANALYTICS_COUNTRIES.len()];
            let device = spec::ANALYTICS_DEVICES[(usize::try_from(day_offset).unwrap_or(0)
                + index * 2)
                % spec::ANALYTICS_DEVICES.len()];
            let visitor_slot = i64::try_from(index % 4).unwrap_or(0);
            let property = path.property.map(|position| properties[position]);
            let hour = 8 + i64::try_from(index).unwrap_or(0);
            sqlx::query(
                "INSERT INTO app.analytics_events (
                     org_id, occurred_at, day, path, property_id, referrer_host, country_code,
                     device, visitor_hash)
                 VALUES ($1, (($2::date)::timestamp AT TIME ZONE 'UTC') + ($3::bigint * interval '1 hour'),
                         $2, $4, $5, $6, $7, $8, md5('seed:' || $2::text || ':' || $9::text))",
            )
            .bind(org)
            .bind(date)
            .bind(hour)
            .bind(path.path)
            .bind(property)
            .bind(referrer)
            .bind(country)
            .bind(device)
            .bind(visitor_slot)
            .execute(&mut **tx)
            .await?;
            written += 1;
        }
    }
    Ok(written)
}
