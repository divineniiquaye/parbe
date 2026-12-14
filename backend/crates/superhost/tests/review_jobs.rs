// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use sqlx::PgPool;
use superhost::features::reviews::jobs::{AutoRequestsJob, JOB_NAME};
use superhost::features::reviews::service;
use superhost::jobs::{Cadence, Job, JobContext};
use superhost::state::AppState;
use time::macros::{date, datetime, time};
use time::{Date, Duration, OffsetDateTime};
use tokio::time::Instant;
use uuid::Uuid;

const WEB_URL: &str = "https://ebaarhomes.test";

// ---------------------------------------------------------------------------------------------
// The world: a storefront org with one published home and a direct listing.
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
}

async fn insert_property(
    pool: &PgPool,
    org: Uuid,
    name: &str,
    slug: &str,
    timezone: &str,
    check_out_time: time::Time,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.properties
           (org_id, name, public_title, slug, published_at, timezone, check_out_time,
            neighbourhood, city, max_guests)
         VALUES ($1, $2, $2, $3, now(), $4, $5, 'Osu', 'Accra', 4)
         RETURNING id",
    )
    .bind(org)
    .bind(name)
    .bind(slug)
    .bind(timezone)
    .bind(check_out_time)
    .fetch_one(pool)
    .await
    .expect("insert property")
}

async fn insert_listing(pool: &PgPool, org: Uuid, property: Uuid) -> Uuid {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, status, ical_export_token,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Direct', 'GHS', 'active', $3, 45000)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(&token)
    .fetch_one(pool)
    .await
    .expect("insert listing")
}

async fn env(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "job-owner", "owner@jobs.test", "Owen Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let property = insert_property(
        &pool,
        org,
        "Osu Garden Flat",
        "osu-garden-flat",
        "UTC",
        time!(11:00),
    )
    .await;
    let listing = insert_listing(&pool, org, property).await;
    // Act like a launch thirty days ago, so stays that ended days ago are inside the window. The
    // marker tests move it explicitly.
    set_marker(&pool, OffsetDateTime::now_utc() - Duration::days(30)).await;
    World {
        keys,
        pool,
        org,
        property,
        listing,
    }
}

impl World {
    fn state(&self) -> AppState {
        let mut state = state_with_db(self.pool.clone(), &self.keys).with_app_env("development");
        state.web_url = Some(WEB_URL.to_owned());
        state
    }
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_stay(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    guest_name: &str,
    status: &str,
    source: &str,
    check_in: Date,
    check_out: Date,
    same_day: bool,
    end_time: Option<time::Time>,
    guest_email: Option<&str>,
    guest_phone: Option<&str>,
    checked_out_at: Option<OffsetDateTime>,
) -> Uuid {
    let external_uid = (source == "ical").then(|| format!("ical-{}", Uuid::new_v4()));
    let booking_ref =
        (source == "website").then(|| format!("EB-{:06}", Uuid::new_v4().as_u128() % 1_000_000));
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, guest_name, status, source, external_uid, booking_ref,
            check_in, check_out, same_day, end_time, guest_email, guest_phone, checked_out_at,
            checked_in_at)
         VALUES ($1, $2, $3, $4, $5::app.reservation_status, $6::app.calendar_source, $7, $8, $9,
                 $10, $11, $12, $13, $14, $15,
                 CASE WHEN $5::text = 'checked_in' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(guest_name)
    .bind(status)
    .bind(source)
    .bind(external_uid)
    .bind(booking_ref)
    .bind(check_in)
    .bind(check_out)
    .bind(same_day)
    .bind(end_time)
    .bind(guest_email)
    .bind(guest_phone)
    .bind(checked_out_at)
    .fetch_one(pool)
    .await
    .expect("insert stay")
}

async fn due_stay(w: &World, name: &str, from: Date) -> Uuid {
    insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        name,
        "checked_out",
        "manual",
        from,
        from + Duration::days(2),
        false,
        None,
        Some("ama@example.com"),
        Some("0241234567"),
        Some(OffsetDateTime::now_utc() - Duration::hours(3)),
    )
    .await
}

async fn run_job(w: &World) -> u32 {
    run_job_in(&w.state(), &w.pool).await
}

async fn run_job_in(state: &AppState, pool: &PgPool) -> u32 {
    let job = AutoRequestsJob;
    let deadline = Instant::now() + std::time::Duration::from_secs(30);
    job.run(
        JobContext {
            state,
            pool,
            started_at: OffsetDateTime::now_utc(),
        },
        deadline,
    )
    .await
    .expect("the job succeeds")
}

async fn auto_requests(pool: &PgPool, reservation: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.review_requests WHERE reservation_id = $1 AND kind = 'auto'",
    )
    .bind(reservation)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn notification_rows(pool: &PgPool, reservation: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.notification_log WHERE reservation_id = $1")
        .bind(reservation)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn set_marker(pool: &PgPool, at: OffsetDateTime) {
    sqlx::query("UPDATE app.release_markers SET at = $1 WHERE name = 'guest_engagement'")
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
}

// =============================================================================================
// Negative first: the refusals of `data-model.md` §10.4 rule 6, in the card's order.
// =============================================================================================

#[sqlx::test]
async fn a_confirmed_stay_that_never_checked_in_is_never_requested(pool: PgPool) {
    let w = env(pool).await;
    // Checkout passed, but the guest never checked in: a possible no-show.
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Kofi Boateng",
        "confirmed",
        "manual",
        date!(2026 - 11 - 01),
        date!(2026 - 11 - 03),
        false,
        None,
        Some("kofi@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, stay)
            .await
            .unwrap(),
        None
    );
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
    assert_eq!(notification_rows(&w.pool, stay).await, 0);
}

#[sqlx::test]
async fn a_cancelled_stay_is_never_requested(pool: PgPool) {
    let w = env(pool).await;
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Yaa Asantewaa",
        "cancelled",
        "manual",
        date!(2026 - 11 - 05),
        date!(2026 - 11 - 07),
        false,
        None,
        Some("yaa@example.com"),
        None,
        Some(OffsetDateTime::now_utc() - Duration::hours(3)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
    assert_eq!(notification_rows(&w.pool, stay).await, 0);
}

#[sqlx::test]
async fn an_ical_stay_is_never_requested(pool: PgPool) {
    let w = env(pool).await;
    // Channel guests review on the channel; an imported stay has no website guest to write to.
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Airbnb Guest",
        "checked_out",
        "ical",
        date!(2026 - 11 - 10),
        date!(2026 - 11 - 12),
        false,
        None,
        Some("airbnb@example.com"),
        None,
        Some(OffsetDateTime::now_utc() - Duration::hours(3)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
}

#[sqlx::test]
async fn a_stay_with_a_review_is_never_requested(pool: PgPool) {
    let w = env(pool).await;
    let stay = due_stay(&w, "Ama Mensah", date!(2026 - 11 - 15)).await;
    let request: Uuid = sqlx::query_scalar(
        "INSERT INTO app.review_requests
           (org_id, reservation_id, kind, token_hash, expires_at, used_at)
         VALUES ($1, $2, 'manual', repeat('a', 64), now() + interval '30 days', now())
         RETURNING id",
    )
    .bind(w.org)
    .bind(stay)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status)
         VALUES ($1, $2, $3, $4, 'Ama', 5, 5, 4, 5, 4, 5, 'Lovely stay.', '2026-11-01',
                 'published')",
    )
    .bind(w.org)
    .bind(stay)
    .bind(w.property)
    .bind(request)
    .execute(&w.pool)
    .await
    .unwrap();

    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
    assert_eq!(notification_rows(&w.pool, stay).await, 0);
}

#[sqlx::test]
async fn a_stay_due_before_the_release_marker_is_never_requested(pool: PgPool) {
    let w = env(pool).await;
    // The marker is two days old, so the seven-day floor cannot be the reason this stay is skipped:
    // the due instant (an hour before the marker) is inside the window but before launch.
    let marker = OffsetDateTime::now_utc() - Duration::days(2);
    set_marker(&w.pool, marker).await;
    // Checked out three hours before the marker: due an hour before it.
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Old Guest",
        "checked_out",
        "manual",
        date!(2026 - 11 - 18),
        date!(2026 - 11 - 20),
        false,
        None,
        Some("old@example.com"),
        None,
        Some(marker - Duration::hours(3)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
}

#[sqlx::test]
async fn a_stay_due_more_than_seven_days_ago_is_skipped(pool: PgPool) {
    let w = env(pool).await;
    // The launch marker is old, so only the seven-day floor can exclude this stay: an outage
    // longer than a week skips rather than floods.
    set_marker(&w.pool, OffsetDateTime::now_utc() - Duration::days(30)).await;
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Stale Guest",
        "checked_out",
        "manual",
        date!(2026 - 11 - 21),
        date!(2026 - 11 - 23),
        false,
        None,
        Some("stale@example.com"),
        None,
        Some(OffsetDateTime::now_utc() - Duration::days(8)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);

    // Two days ago is inside the window: the floor, not the marker, decided the case above.
    let recent = due_stay(&w, "Recent Guest", date!(2026 - 11 - 25)).await;
    sqlx::query(
        "UPDATE app.reservations SET checked_out_at = now() - interval '2 days' WHERE id = $1",
    )
    .bind(recent)
    .execute(&w.pool)
    .await
    .unwrap();
    assert_eq!(run_job(&w).await, 1);
    assert_eq!(auto_requests(&w.pool, recent).await, 1);
}

#[sqlx::test]
async fn a_stay_not_yet_due_waits_for_its_two_hour_mark(pool: PgPool) {
    let w = env(pool).await;
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "Just Left",
        "checked_out",
        "manual",
        date!(2026 - 11 - 27),
        date!(2026 - 11 - 28),
        false,
        None,
        Some("just@example.com"),
        None,
        Some(OffsetDateTime::now_utc() - Duration::hours(1)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);

    sqlx::query(
        "UPDATE app.reservations SET checked_out_at = now() - interval '3 hours' WHERE id = $1",
    )
    .bind(stay)
    .execute(&w.pool)
    .await
    .unwrap();
    assert_eq!(run_job(&w).await, 1);
    assert_eq!(auto_requests(&w.pool, stay).await, 1);
}

#[sqlx::test]
async fn a_stay_without_a_usable_contact_is_skipped(pool: PgPool) {
    let w = env(pool).await;
    let stay = insert_stay(
        &w.pool,
        w.org,
        w.property,
        w.listing,
        "No Contact",
        "checked_out",
        "manual",
        date!(2026 - 12 - 01),
        date!(2026 - 12 - 02),
        false,
        None,
        None,
        None,
        Some(OffsetDateTime::now_utc() - Duration::hours(3)),
    )
    .await;
    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 0);
}

// =============================================================================================
// Claiming: two runs, one send; a crash leaves no resend.
// =============================================================================================

#[sqlx::test]
async fn two_overlapping_runs_claim_one_auto_request_and_send_once(pool: PgPool) {
    let w = env(pool).await;
    let stay = due_stay(&w, "Ama Mensah", date!(2026 - 12 - 03)).await;
    let state = w.state();
    let job = AutoRequestsJob;
    let deadline = Instant::now() + std::time::Duration::from_secs(30);
    let ctx = JobContext {
        state: &state,
        pool: &w.pool,
        started_at: OffsetDateTime::now_utc(),
    };
    let (left, right) = tokio::join!(job.run(ctx, deadline), job.run(ctx, deadline));
    assert!(left.expect("left run") + right.expect("right run") <= 1);

    assert_eq!(auto_requests(&w.pool, stay).await, 1, "unique auto index");
    assert_eq!(
        notification_rows(&w.pool, stay).await,
        2,
        "one email and one SMS, never two of either"
    );
}

#[sqlx::test]
async fn a_claim_left_by_a_crash_is_never_resent(pool: PgPool) {
    let w = env(pool).await;
    let stay = due_stay(&w, "Ama Mensah", date!(2026 - 12 - 05)).await;
    // The crash shape: the auto row committed, the send and its statuses never happened.
    sqlx::query(
        "INSERT INTO app.review_requests
           (org_id, reservation_id, kind, token_hash, expires_at)
         VALUES ($1, $2, 'auto', repeat('b', 64), now() + interval '30 days')",
    )
    .bind(w.org)
    .bind(stay)
    .execute(&w.pool)
    .await
    .unwrap();

    assert_eq!(run_job(&w).await, 0);
    assert_eq!(auto_requests(&w.pool, stay).await, 1);
    assert_eq!(notification_rows(&w.pool, stay).await, 0);
}

// =============================================================================================
// Due instants (`data-model.md` §10.4 rule 6): table-driven, two timezones and the same-day case.
// =============================================================================================

#[sqlx::test]
async fn the_due_instant_follows_the_status_and_the_property_timezone(pool: PgPool) {
    let w = env(pool).await;
    let accra = insert_property(
        &w.pool,
        w.org,
        "Accra House",
        "accra-house",
        "Africa/Accra",
        time!(11:00),
    )
    .await;
    let accra_listing = insert_listing(&w.pool, w.org, accra).await;
    let tokyo = insert_property(
        &w.pool,
        w.org,
        "Tokyo House",
        "tokyo-house",
        "Asia/Tokyo",
        time!(10:00),
    )
    .await;
    let tokyo_listing = insert_listing(&w.pool, w.org, tokyo).await;

    // Checked out: the instant plus two hours, whatever the dates say.
    let checked_out_at = datetime!(2026-05-01 10:00 UTC);
    let out = insert_stay(
        &w.pool,
        w.org,
        accra,
        accra_listing,
        "Out Guest",
        "checked_out",
        "manual",
        date!(2026 - 04 - 28),
        date!(2026 - 05 - 01),
        false,
        None,
        Some("out@example.com"),
        None,
        Some(checked_out_at),
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, out)
            .await
            .unwrap(),
        Some(datetime!(2026-05-01 12:00 UTC))
    );

    // Checked in, Accra (UTC+0): 11:00 checkout + 2 h.
    let accra_stay = insert_stay(
        &w.pool,
        w.org,
        accra,
        accra_listing,
        "Accra Guest",
        "checked_in",
        "manual",
        date!(2027 - 01 - 08),
        date!(2027 - 01 - 10),
        false,
        Some(time!(11:00)),
        Some("accra@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, accra_stay)
            .await
            .unwrap(),
        Some(datetime!(2027-01-10 13:00 UTC))
    );

    // Checked in, Tokyo (UTC+9): 11:00 local is 02:00 UTC, + 2 h.
    let tokyo_stay = insert_stay(
        &w.pool,
        w.org,
        tokyo,
        tokyo_listing,
        "Tokyo Guest",
        "checked_in",
        "website",
        date!(2027 - 01 - 08),
        date!(2027 - 01 - 10),
        false,
        Some(time!(11:00)),
        Some("tokyo@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, tokyo_stay)
            .await
            .unwrap(),
        Some(datetime!(2027-01-10 04:00 UTC)),
        "a non-UTC property timezone shifts the instant"
    );

    // A missing end_time falls back to the property's check-out time.
    let fallback = insert_stay(
        &w.pool,
        w.org,
        accra,
        accra_listing,
        "Fallback Guest",
        "checked_in",
        "manual",
        date!(2027 - 02 - 08),
        date!(2027 - 02 - 10),
        false,
        None,
        Some("fallback@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, fallback)
            .await
            .unwrap(),
        Some(datetime!(2027-02-10 13:00 UTC)),
        "coalesce(end_time, property.check_out_time)"
    );

    // A same-day space uses the check-in date, not the occupancy check-out date.
    let same_day = insert_stay(
        &w.pool,
        w.org,
        accra,
        accra_listing,
        "Same Day Guest",
        "checked_in",
        "manual",
        date!(2027 - 03 - 10),
        date!(2027 - 03 - 11),
        true,
        Some(time!(18:00)),
        Some("sameday@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, same_day)
            .await
            .unwrap(),
        Some(datetime!(2027-03-10 20:00 UTC))
    );

    // Confirmed stays have no due instant at all.
    let confirmed = insert_stay(
        &w.pool,
        w.org,
        accra,
        accra_listing,
        "Confirmed Guest",
        "confirmed",
        "manual",
        date!(2027 - 04 - 08),
        date!(2027 - 04 - 10),
        false,
        None,
        Some("confirmed@example.com"),
        None,
        None,
    )
    .await;
    assert_eq!(
        service::auto_request_due_at(&w.pool, w.org, confirmed)
            .await
            .unwrap(),
        None
    );
}

// =============================================================================================
// Batch and the send path.
// =============================================================================================

#[sqlx::test]
async fn the_job_takes_twenty_stays_per_tick(pool: PgPool) {
    let w = env(pool).await;
    for index in 0..21 {
        let from = date!(2020 - 01 - 01) + Duration::days(index * 3);
        due_stay(&w, &format!("Guest {index}"), from).await;
    }
    assert_eq!(run_job(&w).await, 20);
    let first: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.review_requests WHERE kind = 'auto'")
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert_eq!(first, 20);
    assert_eq!(
        run_job(&w).await,
        1,
        "the twenty-first waits for the next tick"
    );
}

#[sqlx::test]
async fn the_job_sends_email_and_ghana_sms_and_records_the_statuses(pool: PgPool) {
    let w = env(pool).await;
    let stay = due_stay(&w, "Ama Mensah", date!(2026 - 12 - 10)).await;
    assert_eq!(run_job(&w).await, 1);

    // The auto request exists once, with the contract's kind and a hashed token.
    let row = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT kind, token_hash, email_status::text, sms_status::text
           FROM app.review_requests WHERE reservation_id = $1",
    )
    .bind(stay)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(row.0, "auto");
    assert_eq!(row.1.len(), 64, "only the sha256 hex is stored");
    assert_eq!(
        row.2.as_deref(),
        Some("logged"),
        "the log sender in development"
    );
    assert_eq!(row.3.as_deref(), Some("logged"));

    // Both channels went through GE-07's send path and wrote their log rows.
    let templates: Vec<String> = sqlx::query_scalar(
        "SELECT template FROM app.notification_log WHERE reservation_id = $1 ORDER BY template",
    )
    .bind(stay)
    .fetch_all(&w.pool)
    .await
    .unwrap();
    assert_eq!(templates, vec!["review_request", "review_request_sms"]);

    // The system write is audited once.
    let audit = sqlx::query_as::<_, (String, Option<Uuid>, serde_json::Value)>(
        "SELECT action, actor_user_id, changes FROM app.audit_log WHERE org_id = $1
          ORDER BY id DESC LIMIT 1",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(audit.0, "review.request");
    assert_eq!(audit.1, None, "an automatic request has no staff actor");
    assert_eq!(audit.2["after"]["kind"], "auto");
    assert_eq!(audit.2["after"]["emailStatus"], "logged");
    assert_eq!(audit.2["after"]["smsStatus"], "logged");
}

#[sqlx::test]
async fn the_job_is_registered_with_its_contract_name() {
    assert_eq!(JOB_NAME, "reviews.auto_requests");
    assert_eq!(AutoRequestsJob.name(), JOB_NAME);
    assert_eq!(AutoRequestsJob.cadence(), Cadence::EveryTick);
}
