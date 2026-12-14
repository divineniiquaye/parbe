// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::*;
use sqlx::PgPool;
use superhost::features::ical::parse::parse_events;
use superhost::features::ical::write::{ExportEvent, write_calendar};
use time::macros::{date, datetime};
use uuid::Uuid;

#[test]
fn write_then_parse_round_trips_every_field() {
    let events = vec![
        ExportEvent {
            uid: "res-1@superhost.app".into(),
            start: date!(2026 - 12 - 01),
            end: date!(2026 - 12 - 04),
            summary: "Reserved".into(),
        },
        ExportEvent {
            uid: "blk-2@superhost.app".into(),
            start: date!(2026 - 12 - 20),
            end: date!(2026 - 12 - 23),
            summary: "Blocked".into(),
        },
    ];
    let text = write_calendar(&events, datetime!(2026-11-27 12:00:00 UTC));
    let parsed = parse_events(&text, date!(2000 - 01 - 01)).expect("valid calendar");
    assert_eq!(parsed.len(), events.len());
    for (out, input) in parsed.iter().zip(&events) {
        assert_eq!(out.uid, input.uid);
        assert_eq!(out.start, input.start);
        assert_eq!(out.end, input.end);
        assert_eq!(out.summary, input.summary);
    }
}

#[test]
fn round_trip_survives_escaping_and_long_summaries() {
    let summary = format!("Reserved; for, the \\ party {}", "x".repeat(120));
    let events = vec![ExportEvent {
        uid: "long@superhost.app".into(),
        start: date!(2026 - 12 - 01),
        end: date!(2026 - 12 - 02),
        summary: summary.clone(),
    }];
    let text = write_calendar(&events, datetime!(2026-11-27 12:00:00 UTC));
    let parsed = parse_events(&text, date!(2000 - 01 - 01)).expect("valid calendar");
    assert_eq!(parsed[0].summary, summary);
}

#[test]
fn an_empty_export_is_valid_and_imports_as_nothing() {
    // Vrbo refuses a VCALENDAR with no component; the writer adds a stand-in far in the past,
    // which importers (ours included, via the today-30 cut-off) skip.
    let text = write_calendar(&[], datetime!(2026-12-10 12:00:00 UTC));
    assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
    let parsed = parse_events(&text, date!(2026 - 11 - 10)).expect("valid calendar");
    assert!(parsed.is_empty(), "the stand-in blocks nothing");
}

#[sqlx::test]
async fn export_feed_publishes_reserved_and_blocked_without_guest_data(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "ic-owner", "ic@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let token = "d".repeat(64);
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', 'Dune', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(&token)
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'vrbo', 'Dune on Vrbo', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("e".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();

    // Manual reservation with a guest name, an iCal row from this listing (excluded),
    // an iCal row from the other listing (included), a cancelled stay (excluded), and a block.
    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, guest_email, check_in, check_out)
         VALUES ($1, $2, $3, 'Jordan Secret', 'jordan@example.com', CURRENT_DATE + 5, CURRENT_DATE + 8)",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, external_uid, status, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'ical', 'self@airbnb', 'confirmed', 'Airbnb guest', CURRENT_DATE + 10, CURRENT_DATE + 12)",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, external_uid, status, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'ical', 'vrbo@vrbo', 'confirmed', 'Vrbo guest', CURRENT_DATE + 14, CURRENT_DATE + 16)",
    )
    .bind(org)
    .bind(property)
    .bind(other_listing)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out, status)
         VALUES ($1, $2, $3, 'Cancelled Guest', CURRENT_DATE + 20, CURRENT_DATE + 22, 'cancelled')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, CURRENT_DATE + 30, CURRENT_DATE + 32, 'Owner stay with family')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();

    let app = app(state_with_db(pool.clone(), &keys));
    let request = axum::http::Request::get(format!("/public/ical/{token}.ics"))
        .body(axum::body::Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.clone(), request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/calendar; charset=utf-8"
    );
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, max-age=300"
    );
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();

    assert!(body.starts_with("BEGIN:VCALENDAR\r\n"));
    assert!(
        body.contains("PRODID:-//Ebaar Homes//Calendar//EN\r\n"),
        "the feed names the brand, not the internal package"
    );
    assert_eq!(
        body.matches("BEGIN:VEVENT").count(),
        3,
        "manual reservation, block, and the other listing's import"
    );
    assert!(body.contains("SUMMARY:Reserved\r\n"));
    assert!(body.contains("SUMMARY:Blocked\r\n"));
    assert!(!body.contains("Jordan"), "no guest names");
    assert!(!body.contains("jordan@example.com"), "no guest email");
    assert!(!body.contains("Owner stay"), "no block reasons");
    assert!(
        !body.contains("self@airbnb"),
        "this listing's own import is excluded"
    );
    assert!(body.contains("@superhost.app\r\n"));

    let (status, json) = send(
        &app,
        Method::GET,
        &format!("/public/ical/{}.ics", "0".repeat(64)),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        json["error"]["code"], "NOT_FOUND",
        "unknown token is the envelope 404"
    );

    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/public/ical/{token}"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "the .ics suffix is required");

    let (status, _) = send(
        &app,
        Method::GET,
        "/public/ical/not-a-token.ics",
        None,
        None,
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "malformed tokens never reach the database"
    );
}
