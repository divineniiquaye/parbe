// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct Fixture {
    app: axum::Router,
    owner_token: String,
    org: Uuid,
    property: Uuid,
    reservation: Uuid,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "web-owner", "web-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, max_guests) VALUES ($1, 'Dune House', 4) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Dune House direct', 'GHS', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("7".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let reservation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, guest_email, guest_count,
            check_in, check_out, booking_ref)
         VALUES ($1, $2, $3, 'website', 'confirmed', 'Ama Mensah', 'ama@example.com', 2,
                 CURRENT_DATE + 5, CURRENT_DATE + 8, 'EB-7KQ2MN')
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let owner_token = token_for(&keys, "web-owner", "web-owner@example.com", "Owen");
    Fixture {
        app: app(state_with_db(pool, &keys)),
        owner_token,
        org,
        property,
        reservation,
    }
}

#[sqlx::test]
async fn website_reservation_reads_back_through_the_list(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/reservations",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let row = find(&body, f.reservation).expect("the website booking is listed");
    assert_eq!(row["source"], "website");
    assert_eq!(row["channel"], "direct");
    assert_eq!(row["guestName"], "Ama Mensah");
}

#[sqlx::test]
async fn website_reservation_reads_back_by_id(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}", f.reservation),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["source"], "website");
    assert_eq!(body["status"], "confirmed");
}

#[sqlx::test]
async fn website_reservation_shows_in_availability_with_its_source(pool: PgPool) {
    let f = fixture(pool).await;
    // The booking is 5–8 days from today; the window covers it.
    let today = time::OffsetDateTime::now_utc().date();
    let from = today + time::Duration::days(1);
    let to = today + time::Duration::days(14);
    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!(
            "/availability?propertyId={}&from={from}&to={to}",
            f.property
        ),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let entry = body["entries"]
        .as_array()
        .and_then(|entries| {
            entries
                .iter()
                .find(|e| e["id"] == f.reservation.to_string())
        })
        .expect("the website stay is an availability entry");
    assert_eq!(entry["type"], "reservation");
    assert_eq!(entry["source"], "website");
    assert_eq!(entry["channel"], "direct");
    assert_eq!(entry["label"], "Ama Mensah");
}

#[sqlx::test]
async fn website_stay_blocks_the_public_export_without_guest_data(pool: PgPool) {
    let f = fixture(pool).await;
    // The listing's export token is the fixture's (`7` × 64).
    let token = "7".repeat(64);
    let response = f
        .app
        .clone()
        .oneshot(
            Request::get(format!("/public/ical/{token}.ics"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/calendar; charset=utf-8"
    );
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let feed = String::from_utf8(bytes.to_vec()).unwrap();
    assert_eq!(
        feed.matches("BEGIN:VEVENT").count(),
        1,
        "the website stay is exported"
    );
    assert!(!feed.contains("Ama Mensah"), "no guest name in the feed");
    assert!(
        !feed.contains("ama@example.com"),
        "no guest email in the feed"
    );
}

fn find(page: &Value, id: Uuid) -> Option<&Value> {
    page["data"]
        .as_array()?
        .iter()
        .find(|row| row["id"] == id.to_string())
}
