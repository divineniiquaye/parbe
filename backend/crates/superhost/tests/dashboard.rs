// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

struct Env {
    app: axum::Router,
    org: Uuid,
    prop_a: Uuid,
    prop_b: Uuid,
    listing_a: Uuid,
    listing_b: Uuid,
    owner: String,
    cleaner: String,
    maintenance: String,
}

async fn listing(pool: &PgPool, org: Uuid, property: Uuid, channel: &str, token: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, $3::app.channel, $4, 'USD', $5) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(channel)
    .bind(format!("{channel} listing"))
    .bind(token)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "d-owner", "d-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let cleaner = insert_user(&pool, "d-cln", "d-cln@example.com", "Casey").await;
    let cleaner2 = insert_user(&pool, "d-cln2", "d-cln2@example.com", "Riley").await;
    let fixit = insert_user(&pool, "d-fix", "d-fix@example.com", "Frank").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    add_member(&pool, org, cleaner2, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;

    let prop_a: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let prop_b: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Harbor') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let archived: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, archived_at) VALUES ($1, 'Old Cabin', now()) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing_a = listing(&pool, org, prop_a, "airbnb", &"a".repeat(64)).await;
    let listing_b = listing(&pool, org, prop_b, "airbnb", &"b".repeat(64)).await;
    let listing_c = listing(&pool, org, archived, "airbnb", &"c".repeat(64)).await;

    // Stays. Window for the dashboard date 2026-12-01 is [12-01, 12-31): 30 nights.
    for (property, listing_id, status, from, to) in [
        (prop_a, listing_a, "confirmed", "2026-12-01", "2026-12-04"), // 3 booked nights, arrives today
        (prop_a, listing_a, "confirmed", "2026-12-20", "2026-12-25"), // 5 booked nights
        (prop_b, listing_b, "confirmed", "2026-11-28", "2026-12-01"), // departs today, 0 in window
        (prop_b, listing_b, "confirmed", "2026-12-28", "2027-01-02"), // 3 nights inside the window
        (prop_b, listing_b, "cancelled", "2026-12-10", "2026-12-12"), // cancelled: never counted
        (archived, listing_c, "confirmed", "2026-12-05", "2026-12-09"), // archived property: excluded
    ] {
        sqlx::query(
            "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, status, check_in, check_out)
             VALUES ($1, $2, $3, 'Guest', $4::app.reservation_status, $5::date, $6::date)",
        )
        .bind(org)
        .bind(property)
        .bind(listing_id)
        .bind(status)
        .bind(from)
        .bind(to)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, '2026-12-10', '2026-12-13', 'Owner stay')",
    )
    .bind(org)
    .bind(prop_b)
    .bind(listing_b)
    .execute(&pool)
    .await
    .unwrap();

    let user = |sub: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM app.users WHERE auth_user_id = $1")
                .bind(sub)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let cleaner_id = user("d-cln").await;
    let fixit_id = user("d-fix").await;
    let owner_id = user("d-owner").await;

    // Cleaning tasks: two due (one overdue), one future, one done, then ten more due for the cap.
    for (property, day, status, assignee) in [
        (prop_a, "2026-11-30", "scheduled", Some(cleaner_id)),
        (prop_a, "2026-12-02", "in_progress", None),
        (prop_b, "2026-12-03", "scheduled", None),
        (prop_b, "2026-11-20", "done", None),
    ] {
        sqlx::query(
            "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, status, scheduled_for, assignee_user_id, completed_at)
             VALUES ($1, $2, 'adhoc', $3::app.cleaning_status, $4::date, $5,
                     CASE WHEN $3 = 'done' THEN now() END)",
        )
        .bind(org)
        .bind(property)
        .bind(status)
        .bind(day)
        .bind(assignee)
        .execute(&pool)
        .await
        .unwrap();
    }
    for _ in 0..10 {
        sqlx::query(
            "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, status, scheduled_for)
             VALUES ($1, $2, 'adhoc', 'scheduled', '2026-11-25')",
        )
        .bind(org)
        .bind(prop_a)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Tickets: urgent (owner), high (assigned to fixit), low, resolved, and one reported by the cleaner.
    for (property, title, priority, reporter, assignee, status) in [
        (prop_a, "Water heater", "urgent", owner_id, None, "open"),
        (
            prop_b,
            "Dishwasher",
            "high",
            owner_id,
            Some(fixit_id),
            "in_progress",
        ),
        (prop_a, "Squeaky door", "low", owner_id, None, "open"),
        (prop_a, "Old leak", "medium", owner_id, None, "resolved"),
        (prop_a, "Cleaner report", "medium", cleaner_id, None, "open"),
    ] {
        sqlx::query(
            "INSERT INTO app.maintenance_tickets (org_id, property_id, title, priority, status, reported_by, assignee_user_id,
                                                  resolved_at)
             VALUES ($1, $2, $3, $4::app.ticket_priority, $5::app.ticket_status, $6, $7,
                     CASE WHEN $5 = 'resolved' THEN now() END)",
        )
        .bind(org)
        .bind(property)
        .bind(title)
        .bind(priority)
        .bind(status)
        .bind(reporter)
        .bind(assignee)
        .execute(&pool)
        .await
        .unwrap();
    }

    let keys_owner = token_for(&keys, "d-owner", "d-owner@example.com", "Owen");
    Env {
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        prop_a,
        prop_b,
        listing_a,
        listing_b,
        owner: keys_owner,
        cleaner: token_for(&keys, "d-cln", "d-cln@example.com", "Casey"),
        maintenance: token_for(&keys, "d-fix", "d-fix@example.com", "Frank"),
    }
}

async fn dashboard(e: &Env, token: &str, date: &str) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::GET,
        &format!("/dashboard?date={date}"),
        Some(token),
        Some(e.org),
        None,
    )
    .await
}

#[sqlx::test]
async fn owner_dashboard_lists_arrivals_departures_and_occupancy(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = dashboard(&e, &e.owner, "2026-12-01").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["date"], "2026-12-01");

    let arrivals = body["checkIns"].as_array().unwrap();
    assert_eq!(arrivals.len(), 1);
    assert_eq!(arrivals[0]["propertyName"], "Dune");
    assert_eq!(arrivals[0]["channel"], "airbnb");
    assert_eq!(arrivals[0]["checkIn"], "2026-12-01");

    let departures = body["checkOuts"].as_array().unwrap();
    assert_eq!(departures.len(), 1);
    assert_eq!(departures[0]["propertyName"], "Harbor");

    assert_eq!(body["occupancy"]["from"], "2026-12-01");
    assert_eq!(body["occupancy"]["to"], "2026-12-31");
    assert_eq!(
        body["occupancy"]["bookedNights"], 11,
        "3 + 5 + 3, cancelled and archived excluded"
    );
    assert_eq!(
        body["occupancy"]["availableNights"], 57,
        "60 capacity minus 3 blocked nights"
    );
    assert_eq!(body["occupancy"]["percent"], 18.3, "11 of 60 nights");
}

#[sqlx::test]
async fn cleanings_due_include_overdue_and_cap_items_at_ten(pool: PgPool) {
    let e = env(pool).await;
    let (_, body) = dashboard(&e, &e.owner, "2026-12-01").await;
    // 2 real due tasks plus the 10 ad-hoc ones (overdue), but not the future or done task.
    assert_eq!(body["cleaningsDue"]["count"], 12);
    assert_eq!(body["cleaningsDue"]["items"].as_array().unwrap().len(), 10);
    assert!(body["cleaningsDue"]["items"][0]["scheduledFor"].is_string());
    assert_eq!(
        body["cleaningsDue"]["items"][0]["scheduledFor"], "2026-11-25",
        "oldest first"
    );
}

#[sqlx::test]
async fn open_tickets_are_urgent_first_and_resolved_ones_are_excluded(pool: PgPool) {
    let e = env(pool).await;
    let (_, body) = dashboard(&e, &e.owner, "2026-12-01").await;
    assert_eq!(
        body["openTickets"]["count"], 4,
        "four open tickets; the resolved one is excluded"
    );
    assert_eq!(body["openTickets"]["urgent"], 1);
    let titles: Vec<&str> = body["openTickets"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        vec![
            "Water heater",
            "Dishwasher",
            "Cleaner report",
            "Squeaky door"
        ]
    );
}

#[sqlx::test]
async fn cleaners_see_their_own_work_and_no_occupancy(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = dashboard(&e, &e.cleaner, "2026-12-01").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["checkIns"], serde_json::json!([]));
    assert_eq!(body["checkOuts"], serde_json::json!([]));
    assert!(body["occupancy"].is_null());
    assert_eq!(
        body["cleaningsDue"]["count"], 1,
        "only the task assigned to Casey"
    );
    assert_eq!(
        body["openTickets"]["count"], 1,
        "only the ticket Casey reported"
    );
    assert_eq!(body["openTickets"]["items"][0]["title"], "Cleaner report");
}

#[sqlx::test]
async fn maintenance_sees_only_tickets_assigned_to_them(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = dashboard(&e, &e.maintenance, "2026-12-01").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["occupancy"].is_null());
    assert_eq!(body["cleaningsDue"]["count"], 0);
    assert_eq!(body["openTickets"]["count"], 1);
    assert_eq!(body["openTickets"]["items"][0]["title"], "Dishwasher");
}

#[sqlx::test]
async fn a_bad_date_is_400_and_the_default_date_is_today(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = dashboard(&e, &e.owner, "2026-02-30").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["date"].is_string());
    let (status, body) = send(
        &e.app,
        Method::GET,
        "/dashboard",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["date"].is_string());
}

#[sqlx::test]
async fn an_archived_property_is_not_in_the_capacity(pool: PgPool) {
    let e = env(pool.clone()).await;
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(e.prop_b)
        .execute(&pool)
        .await
        .unwrap();
    let (_, body) = dashboard(&e, &e.owner, "2026-12-01").await;
    assert_eq!(
        body["occupancy"]["bookedNights"], 8,
        "Harbor's 3 nights no longer count"
    );
    assert_eq!(
        body["occupancy"]["availableNights"], 30,
        "one property, no blocks left in its window"
    );
    assert_eq!(body["occupancy"]["percent"], 26.7, "8 of 30 nights");
    let _ = (e.prop_a, e.listing_a, e.listing_b);
}

#[sqlx::test]
async fn audit_is_newest_first_paged_and_filterable_for_writers_only(pool: PgPool) {
    let e = env(pool.clone()).await;
    sqlx::query(
        "INSERT INTO app.audit_log (org_id, actor_user_id, action, entity_type, entity_id, changes)
         VALUES ($1, NULL, 'ical.sync', 'listing', $2, '{}'::jsonb)",
    )
    .bind(e.org)
    .bind(e.listing_a)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.audit_log (org_id, actor_user_id, action, entity_type, entity_id, changes)
         SELECT $1, id, 'property.update', 'property', $2, '{\"after\":{\"notes\":\"hi\"}}'::jsonb
           FROM app.users WHERE auth_user_id = 'd-owner'",
    )
    .bind(e.org)
    .bind(e.prop_a)
    .execute(&pool)
    .await
    .unwrap();

    let (status, first) = send(
        &e.app,
        Method::GET,
        "/audit?limit=1",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["data"].as_array().unwrap().len(), 1);
    let cursor = first["nextCursor"].as_str().expect("more pages").to_owned();

    let mut seen = first["data"].as_array().unwrap().clone();
    let mut next = Some(cursor);
    while let Some(c) = next.take() {
        let (_, page) = send(
            &e.app,
            Method::GET,
            &format!("/audit?limit=1&cursor={c}"),
            Some(&e.owner),
            Some(e.org),
            None,
        )
        .await;
        seen.extend(page["data"].as_array().unwrap().iter().cloned());
        next = page["nextCursor"].as_str().map(str::to_owned);
    }
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE org_id = $1")
        .bind(e.org)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        seen.len() as i64,
        total,
        "paging visits every row exactly once"
    );
    let ids: Vec<i64> = seen.iter().map(|r| r["id"].as_i64().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(ids, sorted, "newest first");

    let system = seen.iter().find(|r| r["action"] == "ical.sync").unwrap();
    assert!(system["actor"].is_null(), "system rows have a null actor");
    let human = seen
        .iter()
        .find(|r| r["action"] == "property.update")
        .unwrap();
    assert_eq!(human["actor"]["name"], "Owen");

    let (_, filtered) = send(
        &e.app,
        Method::GET,
        &format!("/audit?entityType=listing&entityId={}", e.listing_a),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(filtered["data"].as_array().unwrap().len(), 1);

    let (status, _) = send(
        &e.app,
        Method::GET,
        "/audit",
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(
        &e.app,
        Method::GET,
        "/audit",
        Some(&e.maintenance),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
