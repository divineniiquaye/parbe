// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Env {
    app: axum::Router,
    keys: TestKeys,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    maintenance: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "c-owner", "c-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    for (sub, role) in [
        ("c-mgr", "manager"),
        ("c-cln", "cleaner"),
        ("c-fix", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, &format!("{sub}@example.com"), sub).await;
        add_member(&pool, org, user, role).await;
    }
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, max_guests) VALUES ($1, 'Dune House', 4) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', 'Dune on Airbnb', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("f".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        property,
        listing,
        owner: token_for(&keys, "c-owner", "c-owner@example.com", "Owen"),
        manager: token_for(&keys, "c-mgr", "c-mgr@example.com", "c-mgr"),
        cleaner: token_for(&keys, "c-cln", "c-cln@example.com", "c-cln"),
        maintenance: token_for(&keys, "c-fix", "c-fix@example.com", "c-fix"),
        keys,
    }
}

async fn book(e: &Env, check_in: &str, check_out: &str) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::POST,
        "/reservations",
        Some(&e.owner),
        Some(e.org),
        Some(json!({
            "listingId": e.listing, "guestName": "Jordan Lee", "guestCount": 2,
            "checkIn": check_in, "checkOut": check_out
        })),
    )
    .await
}

async fn block(e: &Env, starts: &str, ends: &str) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::POST,
        "/blocks",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "listingId": e.listing, "startsOn": starts, "endsOn": ends, "reason": "Owner stay" })),
    )
    .await
}

#[sqlx::test]
async fn overlapping_reservations_are_409_with_conflict_details(pool: PgPool) {
    let e = env(pool).await;
    assert_eq!(
        book(&e, "2026-12-01", "2026-12-04").await.0,
        StatusCode::CREATED
    );
    let (status, body) = book(&e, "2026-12-02", "2026-12-05").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "CALENDAR_CONFLICT");
    let conflicts = &body["error"]["details"]["conflicts"];
    assert_eq!(conflicts[0]["type"], "reservation");
    assert_eq!(conflicts[0]["start"], "2026-12-01");
    assert_eq!(conflicts[0]["end"], "2026-12-04");
}

#[sqlx::test]
async fn reservation_and_block_overlap_is_refused_both_ways(pool: PgPool) {
    let e = env(pool).await;
    assert_eq!(
        block(&e, "2026-12-10", "2026-12-12").await.0,
        StatusCode::CREATED
    );
    let (status, body) = book(&e, "2026-12-11", "2026-12-13").await;
    assert_eq!(status, StatusCode::CONFLICT, "reservation over a block");
    assert_eq!(body["error"]["details"]["conflicts"][0]["type"], "block");

    assert_eq!(
        book(&e, "2026-12-20", "2026-12-23").await.0,
        StatusCode::CREATED
    );
    let (status, body) = block(&e, "2026-12-22", "2026-12-24").await;
    assert_eq!(status, StatusCode::CONFLICT, "block over a reservation");
    assert_eq!(
        body["error"]["details"]["conflicts"][0]["type"],
        "reservation"
    );
}

#[sqlx::test]
async fn back_to_back_stays_and_blocks_are_allowed(pool: PgPool) {
    let e = env(pool).await;
    assert_eq!(
        book(&e, "2026-12-01", "2026-12-04").await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        book(&e, "2026-12-04", "2026-12-06").await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        block(&e, "2026-12-06", "2026-12-08").await.0,
        StatusCode::CREATED
    );
}

#[sqlx::test]
async fn cancelling_frees_the_dates(pool: PgPool) {
    let e = env(pool).await;
    let (_, first) = book(&e, "2026-12-01", "2026-12-04").await;
    let id = first["id"].as_str().unwrap();
    assert_eq!(
        book(&e, "2026-12-02", "2026-12-03").await.0,
        StatusCode::CONFLICT
    );
    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/cancel"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "cancelled");
    assert!(body["cancelledAt"].is_string());
    assert_eq!(
        book(&e, "2026-12-02", "2026-12-03").await.0,
        StatusCode::CREATED
    );
}

#[sqlx::test]
async fn moving_a_reservation_ignores_its_own_dates(pool: PgPool) {
    let e = env(pool).await;
    let (_, first) = book(&e, "2026-12-01", "2026-12-04").await;
    let path = format!("/reservations/{}", first["id"].as_str().unwrap());
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "checkOut": "2026-12-05" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "extending into free nights is fine (own row excluded)"
    );
    assert_eq!(body["nights"], 4);

    book(&e, "2026-12-08", "2026-12-10").await;
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "checkOut": "2026-12-09" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["error"]["details"]["conflicts"][0]["start"],
        "2026-12-08"
    );
}

#[sqlx::test]
async fn check_out_must_follow_check_in(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = book(&e, "2026-12-04", "2026-12-04").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["checkOut"].is_string());
}

#[sqlx::test]
async fn status_transitions_follow_the_contract_matrix(pool: PgPool) {
    let e = env(pool).await;
    let (_, created) = book(&e, "2026-12-01", "2026-12-04").await;
    let id = created["id"].as_str().unwrap().to_owned();

    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/check-in"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "checked_in");
    assert!(body["checkedInAt"].is_string());

    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/cancel"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "checked-in stays cannot be cancelled"
    );

    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["reservation"]["status"], "checked_out");
    assert_eq!(
        body["cleaningTask"]["status"], "scheduled",
        "the turnover is created in the same transaction"
    );
    assert_eq!(body["cleaningTask"]["scheduledFor"], "2026-12-04");

    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "second check-out is not a valid transition"
    );
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/reservations/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "guestName": "Late edit" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "checked-out stays are closed"
    );
}

#[sqlx::test]
async fn check_out_from_tentative_is_refused_and_confirmed_can_skip_check_in(pool: PgPool) {
    let e = env(pool).await;
    let (_, tentative) = send(
        &e.app,
        Method::POST,
        "/reservations",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "listingId": e.listing, "guestName": "Maybe", "checkIn": "2026-12-01", "checkOut": "2026-12-03", "status": "tentative" })),
    )
    .await;
    let t_id = tentative["id"].as_str().unwrap();
    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{t_id}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (_, confirmed) = book(&e, "2026-12-10", "2026-12-12").await;
    let c_id = confirmed["id"].as_str().unwrap();
    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{c_id}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "missed check-in: confirmed may check out directly"
    );
}

#[sqlx::test]
async fn ical_rows_are_read_only_except_notes(pool: PgPool) {
    let e = env(pool.clone()).await;
    let ical: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, external_uid, status, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'ical', 'abc@airbnb.com', 'confirmed', 'Airbnb guest', '2026-12-01', '2026-12-04')
         RETURNING id",
    )
    .bind(e.org)
    .bind(e.property)
    .bind(e.listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let path = format!("/reservations/{ical}");
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "guestName": "Edited" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "ical_managed");

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "notes": "Early key pickup" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["notes"], "Early key pickup");
    assert_eq!(body["source"], "ical");
}

#[sqlx::test]
async fn guest_count_is_capped_by_property_capacity(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/reservations",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "listingId": e.listing, "guestName": "Big Group", "guestCount": 5, "checkIn": "2026-12-01", "checkOut": "2026-12-03" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "too_many_guests");
}

#[sqlx::test]
async fn cleaner_and_maintenance_are_forbidden_from_the_calendar(pool: PgPool) {
    let e = env(pool).await;
    let (_, created) = book(&e, "2026-12-01", "2026-12-04").await;
    let path = format!("/reservations/{}", created["id"].as_str().unwrap());
    for token in [&e.cleaner, &e.maintenance] {
        let (status, _) = send(
            &e.app,
            Method::GET,
            "/reservations",
            Some(token),
            Some(e.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send(&e.app, Method::GET, &path, Some(token), Some(e.org), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send(
            &e.app,
            Method::GET,
            "/blocks",
            Some(token),
            Some(e.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send(&e.app, Method::GET, "/availability?propertyId=00000000-0000-0000-0000-000000000000&from=2026-12-01&to=2026-12-02", Some(token), Some(e.org), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send(
            &e.app,
            Method::POST,
            &format!("/reservations/{}/check-in", created["id"].as_str().unwrap()),
            Some(token),
            Some(e.org),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, _) = send(
        &e.app,
        Method::GET,
        "/reservations",
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "managers see the calendar");
}

#[sqlx::test]
async fn reservations_page_by_check_in_with_a_cursor(pool: PgPool) {
    let e = env(pool).await;
    for (i, o) in [
        ("2026-12-01", "2026-12-02"),
        ("2026-12-05", "2026-12-06"),
        ("2026-12-09", "2026-12-10"),
    ] {
        assert_eq!(book(&e, i, o).await.0, StatusCode::CREATED);
    }
    let (status, first) = send(
        &e.app,
        Method::GET,
        "/reservations?limit=2",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["data"].as_array().unwrap().len(), 2);
    let cursor = first["nextCursor"].as_str().expect("more pages").to_owned();
    let (_, second) = send(
        &e.app,
        Method::GET,
        &format!("/reservations?limit=2&cursor={cursor}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(second["data"].as_array().unwrap().len(), 1);
    assert!(second["nextCursor"].is_null());
    assert_eq!(second["data"][0]["checkIn"], "2026-12-09");

    let (status, body) = send(
        &e.app,
        Method::GET,
        "/reservations?cursor=%%%",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[sqlx::test]
async fn availability_grid_marks_booked_blocked_free_and_turnovers(pool: PgPool) {
    let e = env(pool).await;
    assert_eq!(
        book(&e, "2026-12-01", "2026-12-04").await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        block(&e, "2026-12-10", "2026-12-12").await.0,
        StatusCode::CREATED
    );

    let (status, body) = send(
        &e.app,
        Method::GET,
        &format!(
            "/availability?listingId={}&from=2026-12-01&to=2026-12-13",
            e.listing
        ),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["propertyId"], e.property.to_string());
    let days = body["days"].as_array().unwrap();
    assert_eq!(days.len(), 12, "one element per night in [from, to)");
    let by_date = |d: &str| days.iter().find(|x| x["date"] == d).unwrap().clone();

    assert_eq!(by_date("2026-12-01")["state"], "booked");
    assert_eq!(by_date("2026-12-01")["checkIn"], true);
    assert_eq!(by_date("2026-12-03")["state"], "booked");
    assert_eq!(
        by_date("2026-12-04")["state"],
        "free",
        "check-out night is free"
    );
    assert_eq!(by_date("2026-12-04")["checkOut"], true);
    assert_eq!(by_date("2026-12-10")["state"], "blocked");
    assert_eq!(by_date("2026-12-12")["state"], "free");

    let entries = body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["type"], "reservation");
    assert_eq!(entries[0]["label"], "Jordan Lee");
    assert_eq!(entries[1]["type"], "block");
    assert_eq!(entries[1]["label"], "Owner stay");
}

#[sqlx::test]
async fn availability_window_is_bounded(pool: PgPool) {
    let e = env(pool).await;
    let url = |to: &str| {
        format!(
            "/availability?propertyId={}&from=2026-01-01&to={to}",
            e.property
        )
    };
    let (status, _) = send(
        &e.app,
        Method::GET,
        &url("2026-01-01"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "zero days");
    let (status, _) = send(
        &e.app,
        Method::GET,
        &url("2027-01-07"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "371 days");
    let (status, _) = send(
        &e.app,
        Method::GET,
        &url("2027-01-06"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "370 days is the maximum");
    let (status, _) = send(
        &e.app,
        Method::GET,
        "/availability?from=2026-01-01&to=2026-01-02",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a property or listing is required"
    );
}

#[sqlx::test]
async fn archived_property_refuses_new_bookings_and_blocks(pool: PgPool) {
    let e = env(pool.clone()).await;
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(e.property)
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = book(&e, "2026-12-01", "2026-12-04").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "property_archived");
    let (status, _) = block(&e, "2026-12-01", "2026-12-04").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn ical_blocks_cannot_be_deleted_by_hand_but_manual_ones_can(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, manual) = block(&e, "2026-12-10", "2026-12-12").await;
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &format!("/blocks/{}", manual["id"].as_str().unwrap()),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let ical: Uuid = sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, source, external_uid, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, 'ical', 'blk@vrbo.com', '2026-12-20', '2026-12-22', 'Blocked') RETURNING id",
    )
    .bind(e.org)
    .bind(e.property)
    .bind(e.listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (status, body) = send(
        &e.app,
        Method::DELETE,
        &format!("/blocks/{ical}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "ical_managed");
}

#[sqlx::test]
async fn another_orgs_reservation_is_404(pool: PgPool) {
    let e = env(pool.clone()).await;
    let stranger = insert_user(&pool, "c-out", "c-out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, stranger, "Other").await;
    let (property, listing): (Uuid, Uuid) = sqlx::query_as(
        "WITH p AS (
             INSERT INTO app.properties (org_id, name) VALUES ($1, 'Their House') RETURNING id
         )
         INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         SELECT $1, p.id, 'airbnb', 'Theirs', 'USD', $2 FROM p
         RETURNING property_id, id",
    )
    .bind(other_org)
    .bind("e".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let reservation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'Their Guest', '2026-12-01', '2026-12-04') RETURNING id",
    )
    .bind(other_org)
    .bind(property)
    .bind(listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let block: Uuid = sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on)
         VALUES ($1, $2, $3, '2026-12-10', '2026-12-12') RETURNING id",
    )
    .bind(other_org)
    .bind(property)
    .bind(listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    // The storefront owner, through the storefront header: every verb is 404.
    let path = format!("/reservations/{reservation}");
    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (Method::PATCH, path.clone(), Some(json!({ "notes": "x" }))),
        (Method::POST, format!("{path}/check-in"), None),
        (Method::POST, format!("{path}/check-out"), None),
        (Method::POST, format!("{path}/cancel"), None),
        (Method::DELETE, format!("/blocks/{block}"), None),
    ] {
        let what = format!("{method} {path}");
        let (status, body) = send(&e.app, method, &path, Some(&e.owner), Some(e.org), body).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "another org's row is 404, never 403: {what} {body}"
        );
    }

    // Naming the other org in the header is 403, even for its own owner.
    let token = token_for(&e.keys, "c-out", "c-out@example.com", "Out");
    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (Method::PATCH, path.clone(), Some(json!({ "notes": "x" }))),
        (Method::DELETE, format!("/blocks/{block}"), None),
    ] {
        let what = format!("{method} {path}");
        let (status, body) = send(&e.app, method, &path, Some(&token), Some(other_org), body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what} {body}");
    }

    let untouched: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM app.reservations
                  WHERE id = $1 AND notes = '' AND status = 'confirmed')
              + (SELECT count(*) FROM app.blocks WHERE id = $2)",
    )
    .bind(reservation)
    .bind(block)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(untouched, 2, "the foreign rows are unchanged");
}

#[sqlx::test]
async fn patch_cannot_move_a_stay_through_its_lifecycle(pool: PgPool) {
    let e = env(pool).await;
    let (_, created) = book(&e, "2026-12-01", "2026-12-04").await;
    let id = created["id"].as_str().unwrap().to_owned();

    for lifecycle in ["checked_in", "checked_out", "cancelled"] {
        let (status, body) = send(
            &e.app,
            Method::PATCH,
            &format!("/reservations/{id}"),
            Some(&e.owner),
            Some(e.org),
            Some(json!({ "status": lifecycle })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{lifecycle}: {body}");
        assert!(
            body["error"]["details"]["fields"]["status"].is_string(),
            "{lifecycle}: the status field is named"
        );
    }

    let (_, body) = send(
        &e.app,
        Method::GET,
        &format!("/reservations/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        body["status"], "confirmed",
        "a refused PATCH changes nothing"
    );
    assert!(body["checkedInAt"].is_null());
    assert!(body["checkedOutAt"].is_null());
    assert!(body["cancelledAt"].is_null());

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/reservations/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "status": "tentative" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "tentative");
}

/* ---- GET /v1/availability/timeline (api.md §17.2, EB-12) ---- */

struct TimelineEnv {
    app: axum::Router,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    maintenance: String,
    accra: Uuid,
    zanzibar: Uuid,
    archived: Uuid,
    foreign: Uuid,
    accra_stay: Uuid,
    live_request: Uuid,
    expired_request: Uuid,
    block_id: Uuid,
}

async fn insert_property(pool: &PgPool, org: Uuid, name: &str, published: bool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, max_guests, published_at, slug)
         VALUES ($1, $2, 4, CASE WHEN $3 THEN now() ELSE NULL END,
                 CASE WHEN $3 THEN lower(replace($2, ' ', '-')) ELSE NULL END)
         RETURNING id",
    )
    .bind(org)
    .bind(name)
    .bind(published)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_listing(pool: &PgPool, org: Uuid, property: Uuid, token: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Direct', 'GHS', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(token)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn timeline_env(pool: PgPool) -> TimelineEnv {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "t-owner", "t-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    for (sub, role) in [
        ("t-mgr", "manager"),
        ("t-cln", "cleaner"),
        ("t-fix", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, &format!("{sub}@example.com"), sub).await;
        add_member(&pool, org, user, role).await;
    }

    let accra = insert_property(&pool, org, "Accra Flat", true).await;
    let accra_listing = insert_listing(&pool, org, accra, &"a".repeat(64)).await;
    let zanzibar = insert_property(&pool, org, "Zanzibar Loft", false).await;
    let zanzibar_listing = insert_listing(&pool, org, zanzibar, &"b".repeat(64)).await;
    let archived = insert_property(&pool, org, "Old House", false).await;
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(archived)
        .execute(&pool)
        .await
        .unwrap();

    let foreign_owner = insert_user(&pool, "t-else", "t-else@example.com", "Else").await;
    let foreign_org = insert_other_org(&pool, foreign_owner, "Coastline Stays").await;
    let foreign = insert_property(&pool, foreign_org, "Foreign House", true).await;

    let accra_stay: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, guest_count, check_in, check_out)
         VALUES ($1, $2, $3, 'manual', 'confirmed', 'Jordan Lee', 2, '2026-12-02', '2026-12-05')
         RETURNING id",
    )
    .bind(org)
    .bind(accra)
    .bind(accra_listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    let live_request: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, guest_email, guest_count,
            check_in, check_out, booking_ref, hold_expires_at)
         VALUES ($1, $2, $3, 'website', 'tentative', 'Ama Mensah', 'ama@example.com', 2,
                 '2026-12-08', '2026-12-11', 'EB-7KQ2MN', now() + interval '6 hours')
         RETURNING id",
    )
    .bind(org)
    .bind(zanzibar)
    .bind(zanzibar_listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    let expired_request: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, guest_email, guest_count,
            check_in, check_out, booking_ref, hold_expires_at)
         VALUES ($1, $2, $3, 'website', 'tentative', 'Kofi Boateng', 'kofi@example.com', 1,
                 '2026-12-02', '2026-12-04', 'EB-2M8XZQ', now() - interval '1 hour')
         RETURNING id",
    )
    .bind(org)
    .bind(zanzibar)
    .bind(zanzibar_listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    let block_id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, source, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, 'manual', '2026-12-12', '2026-12-14', 'Owner stay')
         RETURNING id",
    )
    .bind(org)
    .bind(zanzibar)
    .bind(zanzibar_listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    TimelineEnv {
        app: app(state_with_db(pool, &keys)),
        org,
        owner: token_for(&keys, "t-owner", "t-owner@example.com", "Owen"),
        manager: token_for(&keys, "t-mgr", "t-mgr@example.com", "t-mgr"),
        cleaner: token_for(&keys, "t-cln", "t-cln@example.com", "t-cln"),
        maintenance: token_for(&keys, "t-fix", "t-fix@example.com", "t-fix"),
        accra,
        zanzibar,
        archived,
        foreign,
        accra_stay,
        live_request,
        expired_request,
        block_id,
    }
}

fn timeline_url(from: &str, to: &str, ids: &[Uuid]) -> String {
    let mut url = format!("/availability/timeline?from={from}&to={to}");
    for id in ids {
        url.push_str(&format!("&propertyId={id}"));
    }
    url
}

#[sqlx::test]
async fn timeline_defaults_to_every_non_archived_property_by_name(pool: PgPool) {
    let e = timeline_env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &timeline_url("2026-12-01", "2026-12-15", &[]),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["from"], "2026-12-01");
    assert_eq!(body["to"], "2026-12-15");

    let properties = body["properties"].as_array().unwrap();
    assert_eq!(properties.len(), 2, "the archived property is left out");
    assert_eq!(properties[0]["name"], "Accra Flat");
    assert_eq!(properties[1]["name"], "Zanzibar Loft");
    assert_eq!(properties[0]["id"], e.accra.to_string());
    assert_ne!(properties[1]["id"], e.archived.to_string());
    assert_eq!(properties[0]["published"], true);
    assert_eq!(properties[1]["published"], false);

    let stay = &properties[0]["entries"][0];
    assert_eq!(stay["type"], "reservation");
    assert_eq!(stay["id"], e.accra_stay.to_string());
    assert_eq!(stay["source"], "manual");
    assert_eq!(stay["status"], "confirmed");
    assert_eq!(stay["start"], "2026-12-02");
    assert_eq!(stay["end"], "2026-12-05");
    assert!(
        stay.get("bookingRef").is_some(),
        "bookingRef is always sent"
    );
    assert!(stay["bookingRef"].is_null());
    assert!(
        stay.get("holdExpiresAt").is_some(),
        "holdExpiresAt is always sent"
    );
    assert!(stay["holdExpiresAt"].is_null());
    assert!(stay.get("days").is_none(), "the timeline sends no day grid");
}

#[sqlx::test]
async fn timeline_takes_repeated_property_ids_in_name_order(pool: PgPool) {
    let e = timeline_env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &timeline_url("2026-12-01", "2026-12-15", &[e.zanzibar, e.accra]),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let properties = body["properties"].as_array().unwrap();
    assert_eq!(properties.len(), 2, "order of the ids does not matter");
    assert_eq!(properties[0]["name"], "Accra Flat");
    assert_eq!(properties[1]["name"], "Zanzibar Loft");

    let (status, body) = send(
        &e.app,
        Method::GET,
        &timeline_url("2026-12-01", "2026-12-15", &[e.zanzibar, e.zanzibar]),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["properties"].as_array().unwrap().len(),
        1,
        "a repeated id is one row"
    );
}

#[sqlx::test]
async fn timeline_excludes_expired_holds_and_carries_the_request_fields(pool: PgPool) {
    let e = timeline_env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &timeline_url("2026-12-01", "2026-12-15", &[e.zanzibar]),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let entries = body["properties"][0]["entries"].as_array().unwrap();
    let ids: Vec<&str> = entries
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert!(
        !ids.contains(&e.expired_request.to_string().as_str()),
        "an expired hold reads as free"
    );
    assert_eq!(entries.len(), 2, "the live request and the block");

    let request = &entries[0];
    assert_eq!(request["id"], e.live_request.to_string());
    assert_eq!(request["source"], "website");
    assert_eq!(request["status"], "tentative");
    assert_eq!(request["bookingRef"], "EB-7KQ2MN");
    assert!(
        request["holdExpiresAt"].as_str().unwrap().contains('T'),
        "the hold is an RFC 3339 instant"
    );

    let block = &entries[1];
    assert_eq!(block["id"], e.block_id.to_string());
    assert_eq!(block["type"], "block");
    assert_eq!(block["label"], "Owner stay");
    assert_eq!(block["source"], "manual");
    assert!(block["bookingRef"].is_null());
}

#[sqlx::test]
async fn timeline_window_is_one_to_ninety_three_days(pool: PgPool) {
    let e = timeline_env(pool).await;
    let get = async |url: String| {
        send(&e.app, Method::GET, &url, Some(&e.owner), Some(e.org), None).await
    };

    let (status, _) = get(timeline_url("2026-12-01", "2026-12-01", &[])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "zero days");
    let (status, _) = get(timeline_url("2026-12-01", "2027-03-05", &[])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "94 days");
    let (status, _) = get(timeline_url("2026-12-01", "2027-03-04", &[])).await;
    assert_eq!(status, StatusCode::OK, "93 days is the maximum");
    let (status, body) = get("/availability/timeline?to=2026-12-15".to_owned()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "from is required");
    assert!(body["error"]["details"]["fields"]["from"].is_string());
    let (status, body) = send(
        &e.app,
        Method::GET,
        "/availability/timeline?from=2026-12-01&to=2026-12-15&propertyId=not-a-uuid",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["error"]["details"]["fields"]["propertyId"].is_string());
}

#[sqlx::test]
async fn timeline_another_orgs_property_is_404_for_the_whole_request(pool: PgPool) {
    let e = timeline_env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &timeline_url("2026-12-01", "2026-12-15", &[e.accra, e.foreign]),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], "NOT_FOUND");
    assert!(
        body["properties"].is_null(),
        "no property of the request is returned"
    );
}

#[sqlx::test]
async fn timeline_is_for_owners_and_managers_only(pool: PgPool) {
    let e = timeline_env(pool).await;
    let url = timeline_url("2026-12-01", "2026-12-15", &[e.accra]);
    for token in [&e.cleaner, &e.maintenance] {
        let (status, body) = send(&e.app, Method::GET, &url, Some(token), Some(e.org), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    }
    let (status, body) = send(&e.app, Method::GET, &url, None, Some(e.org), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
}
