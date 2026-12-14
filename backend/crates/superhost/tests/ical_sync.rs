// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost_domain::dates::now_utc;
use time::{Date, Duration};
use uuid::Uuid;

type Route = (String, u16, Option<String>, String);

fn spawn_server(routes: Vec<Route>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().unwrap();
    let routes = Arc::new(routes);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let routes = Arc::clone(&routes);
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, location, body) = routes
                    .iter()
                    .find(|r| r.0 == path)
                    .map(|r| (r.1, r.2.clone(), r.3.clone()))
                    .unwrap_or((404, None, String::new()));
                let mut response = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nContent-Type: text/calendar\r\nConnection: close\r\n",
                    body.len()
                );
                if let Some(location) = location {
                    response.push_str(&format!("Location: {location}\r\n"));
                }
                response.push_str("\r\n");
                response.push_str(&body);
                let _ = stream.write_all(response.as_bytes());
            });
        }
    });
    format!("http://{addr}")
}

fn ics_day(d: Date) -> String {
    format!("{:04}{:02}{:02}", d.year(), u8::from(d.month()), d.day())
}

struct Ev(&'static str, i64, i64, &'static str);

fn feed(events: &[Ev]) -> String {
    let today = now_utc().date();
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\n");
    for Ev(uid, start, end, summary) in events {
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!(
            "DTSTART;VALUE=DATE:{}\r\n",
            ics_day(today + Duration::days(*start))
        ));
        out.push_str(&format!(
            "DTEND;VALUE=DATE:{}\r\n",
            ics_day(today + Duration::days(*end))
        ));
        out.push_str(&format!("UID:{uid}\r\nSUMMARY:{summary}\r\n"));
        out.push_str("DESCRIPTION:Reservation URL: https://www.airbnb.com/hosting/reservations/details/HM1\\nPhone Number (Last 4 Digits): 8821\r\n");
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

struct Env {
    app: axum::Router,
    state: superhost::state::AppState,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    owner: String,
    cleaner: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "s-owner", "s-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let cleaner = insert_user(&pool, "s-cln", "s-cln@example.com", "Casey").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune') RETURNING id",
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
    .bind("1".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut state = state_with_db(pool, &keys);
    state.allow_private_hosts = true;
    Env {
        app: app(state.clone()),
        state,
        org,
        property,
        listing,
        owner: token_for(&keys, "s-owner", "s-owner@example.com", "Owen"),
        cleaner: token_for(&keys, "s-cln", "s-cln@example.com", "Casey"),
    }
}

async fn point_import_at(e: &Env, pool: &PgPool, url: &str) {
    sqlx::query("UPDATE app.listings SET ical_import_url = $2 WHERE id = $1")
        .bind(e.listing)
        .bind(url)
        .execute(pool)
        .await
        .unwrap();
}

async fn sync(e: &Env) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::POST,
        &format!("/listings/{}/ical/sync", e.listing),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await
}

fn ok_route(path: &str, body: String) -> Route {
    (path.to_owned(), 200, None, body)
}

#[sqlx::test]
async fn first_sync_creates_then_a_second_sync_is_a_no_op(pool: PgPool) {
    let e = env(pool.clone()).await;
    let body = feed(&[
        Ev("HMRES1@airbnb.com", 3, 6, "Reserved"),
        Ev("HMRES2@airbnb.com", 10, 12, "Reserved"),
        Ev("blk-1@airbnb.com", 20, 22, "Airbnb (Not available)"),
    ]);
    let origin = spawn_server(vec![ok_route("/feed.ics", body)]);
    point_import_at(&e, &pool, &format!("{origin}/feed.ics")).await;

    let (status, first) = sync(&e).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["listingId"], e.listing.to_string());
    assert_eq!(first["reservationsCreated"], 2);
    assert_eq!(first["blocksCreated"], 1);
    assert_eq!(first["reservationsUpdated"], 0);
    assert_eq!(first["conflicts"], json!([]));

    let (status, second) = sync(&e).await;
    assert_eq!(status, StatusCode::OK);
    for key in [
        "reservationsCreated",
        "reservationsUpdated",
        "reservationsCancelled",
        "blocksCreated",
        "blocksDeleted",
    ] {
        assert_eq!(second[key], 0, "{key} on an unchanged feed");
    }

    let (guest, notes, source): (String, String, String) = sqlx::query_as(
        "SELECT guest_name, notes, source::text FROM app.reservations WHERE external_uid = 'HMRES1@airbnb.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(guest, "Airbnb guest");
    assert_eq!(source, "ical");
    assert!(notes.starts_with("Reserved\nReservation URL:"), "{notes}");
    assert!(notes.contains("Phone Number (Last 4 Digits): 8821"));
}

#[sqlx::test]
async fn changed_dates_update_and_vanished_future_events_are_cancelled_or_deleted(pool: PgPool) {
    let e = env(pool.clone()).await;
    let first = feed(&[
        Ev("KEEP@airbnb.com", 3, 6, "Reserved"),
        Ev("GONE@airbnb.com", 10, 12, "Reserved"),
        Ev("BLK-GONE@airbnb.com", 20, 22, "Blocked"),
    ]);
    let server = spawn_server(vec![ok_route("/feed.ics", first)]);
    point_import_at(&e, &pool, &format!("{server}/feed.ics")).await;
    assert_eq!(sync(&e).await.0, StatusCode::OK);

    let second = feed(&[Ev("KEEP@airbnb.com", 3, 7, "Reserved")]);
    let server = spawn_server(vec![ok_route("/feed.ics", second)]);
    point_import_at(&e, &pool, &format!("{server}/feed.ics")).await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["reservationsUpdated"], 1,
        "the kept stay moved one night"
    );
    assert_eq!(
        body["reservationsCancelled"], 1,
        "a future stay that left the feed is cancelled"
    );
    assert_eq!(
        body["blocksDeleted"], 1,
        "a future block that left the feed is deleted"
    );

    let status_gone: String = sqlx::query_scalar(
        "SELECT status::text FROM app.reservations WHERE external_uid = 'GONE@airbnb.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status_gone, "cancelled", "the row is kept for history");
}

#[sqlx::test]
async fn overlap_with_a_manual_booking_is_a_conflict_not_a_failure(pool: PgPool) {
    let e = env(pool.clone()).await;
    let manual: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out)
         SELECT $1, $2, $3, 'Manual Guest', CURRENT_DATE + 4, CURRENT_DATE + 5 RETURNING id",
    )
    .bind(e.org)
    .bind(e.property)
    .bind(e.listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let body = feed(&[
        Ev("CLASH@airbnb.com", 3, 6, "Reserved"),
        Ev("FREE@airbnb.com", 10, 11, "Reserved"),
    ]);
    let server = spawn_server(vec![ok_route("/feed.ics", body)]);
    point_import_at(&e, &pool, &format!("{server}/feed.ics")).await;

    let (status, result) = sync(&e).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["reservationsCreated"], 1);
    let conflicts = result["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["uid"], "CLASH@airbnb.com");
    assert_eq!(
        conflicts[0]["reason"],
        format!("overlaps reservation {manual}")
    );
    let clash_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.reservations WHERE external_uid = 'CLASH@airbnb.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        clash_rows, 0,
        "the conflicting event was rolled back to its savepoint"
    );
}

#[sqlx::test]
async fn a_failed_fetch_is_502_and_is_recorded_on_the_listing(pool: PgPool) {
    let e = env(pool.clone()).await;
    let server = spawn_server(vec![("/feed.ics".into(), 500, None, "boom".into())]);
    point_import_at(&e, &pool, &format!("{server}/feed.ics")).await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body["error"]["code"], "UPSTREAM_ERROR");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("HTTP 500")
    );

    let (last, error): (String, Option<String>) = sqlx::query_as(
        "SELECT last_sync_status::text, last_sync_error FROM app.listings WHERE id = $1",
    )
    .bind(e.listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        last, "error",
        "the failure is persisted even though the request failed"
    );
    assert!(error.unwrap().contains("HTTP 500"));
}

#[sqlx::test]
async fn a_listing_without_an_import_url_is_422(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "ical_not_configured");
}

#[sqlx::test]
async fn private_destinations_are_refused_without_the_test_hook(pool: PgPool) {
    let mut e = env(pool.clone()).await;
    e.state.allow_private_hosts = false;
    e.app = app(e.state.clone());
    point_import_at(&e, &pool, "https://127.0.0.1/feed.ics").await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("private or local")
    );

    point_import_at(&e, &pool, "http://example.com/feed.ics").await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(body["error"]["message"].as_str().unwrap().contains("https"));
}

#[sqlx::test]
async fn redirects_are_followed_up_to_three_hops(pool: PgPool) {
    let e = env(pool.clone()).await;
    let body = feed(&[Ev("HOP@airbnb.com", 3, 4, "Reserved")]);
    let server = spawn_server(vec![
        ("/a".into(), 302, Some("/b".into()), String::new()),
        ("/b".into(), 301, Some("/c".into()), String::new()),
        ok_route("/c", body),
    ]);
    point_import_at(&e, &pool, &format!("{server}/a")).await;
    let (status, result) = sync(&e).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["reservationsCreated"], 1);

    let looping = spawn_server(vec![(
        "/loop".into(),
        302,
        Some("/loop".into()),
        String::new(),
    )]);
    point_import_at(&e, &pool, &format!("{looping}/loop")).await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("redirected")
    );
}

#[sqlx::test]
async fn sync_writes_one_audit_row_with_counts(pool: PgPool) {
    let e = env(pool.clone()).await;
    let server = spawn_server(vec![ok_route(
        "/feed.ics",
        feed(&[
            Ev("AUD1@airbnb.com", 3, 5, "Reserved"),
            Ev("AUD2@airbnb.com", 8, 9, "Blocked"),
        ]),
    )]);
    point_import_at(&e, &pool, &format!("{server}/feed.ics")).await;
    assert_eq!(sync(&e).await.0, StatusCode::OK);

    let (actor, changes): (Option<Uuid>, Value) = sqlx::query_as(
        "SELECT actor_user_id, changes FROM app.audit_log WHERE action = 'ical.sync'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(actor.is_some(), "the caller is the actor");
    assert_eq!(changes["after"]["reservationsCreated"], 1);
    assert_eq!(changes["after"]["blocksCreated"], 1);
}

#[sqlx::test]
async fn cleaners_cannot_sync(pool: PgPool) {
    let e = env(pool.clone()).await;
    point_import_at(&e, &pool, "https://example.com/feed.ics").await;
    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/listings/{}/ical/sync", e.listing),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn a_200_body_that_is_not_icalendar_is_502_and_cancels_nothing(pool: PgPool) {
    let e = env(pool.clone()).await;
    let good = feed(&[
        Ev("STAY-KEEP@airbnb.com", 3, 6, "Reserved"),
        Ev("BLOCK-KEEP@airbnb.com", 20, 22, "Blocked"),
    ]);
    let server = spawn_server(vec![
        ok_route("/good.ics", good),
        ok_route(
            "/html.ics",
            "<html><body>Please sign in to continue</body></html>".into(),
        ),
        ok_route("/empty.ics", String::new()),
        ok_route(
            "/truncated.ics",
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:CUT@airbnb.com\r\nDTSTART;VALUE=DATE:20991201\r\nDTEND;VALUE=DATE:20991204\r\n".into(),
        ),
    ]);
    point_import_at(&e, &pool, &format!("{server}/good.ics")).await;
    let (status, first) = sync(&e).await;
    assert_eq!(status, StatusCode::OK, "{first}");

    for path in ["/html.ics", "/empty.ics", "/truncated.ics"] {
        point_import_at(&e, &pool, &format!("{server}{path}")).await;
        let (status, body) = sync(&e).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{path}: {body}");
        assert_eq!(body["error"]["code"], "UPSTREAM_ERROR", "{path}");

        let (last, error): (String, Option<String>) = sqlx::query_as(
            "SELECT last_sync_status::text, last_sync_error FROM app.listings WHERE id = $1",
        )
        .bind(e.listing)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(last, "error", "{path}");
        assert!(
            error.unwrap().contains("not a valid calendar"),
            "{path}: the recorded reason names the problem"
        );
    }

    let stay: String = sqlx::query_scalar(
        "SELECT status::text FROM app.reservations WHERE external_uid = 'STAY-KEEP@airbnb.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        stay, "confirmed",
        "a non-calendar feed must not cancel the stay"
    );
    let blocks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.blocks WHERE external_uid = 'BLOCK-KEEP@airbnb.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(blocks, 1, "a non-calendar feed must not delete the block");
}

#[sqlx::test]
async fn an_empty_but_valid_calendar_still_reconciles(pool: PgPool) {
    let e = env(pool.clone()).await;
    let server = spawn_server(vec![
        ok_route(
            "/full.ics",
            feed(&[
                Ev("GONE-STAY@airbnb.com", 3, 6, "Reserved"),
                Ev("GONE-BLOCK@airbnb.com", 20, 22, "Blocked"),
            ]),
        ),
        ok_route(
            "/none.ics",
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nEND:VCALENDAR\r\n".into(),
        ),
    ]);
    point_import_at(&e, &pool, &format!("{server}/full.ics")).await;
    assert_eq!(sync(&e).await.0, StatusCode::OK);

    point_import_at(&e, &pool, &format!("{server}/none.ics")).await;
    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reservationsCancelled"], 1);
    assert_eq!(body["blocksDeleted"], 1);
}

struct LoopbackDns;

impl reqwest::dns::Resolve for LoopbackDns {
    fn resolve(&self, _name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async {
            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
            Ok(Box::new(std::iter::once(addr)) as reqwest::dns::Addrs)
        })
    }
}

#[sqlx::test]
async fn a_host_name_that_resolves_to_loopback_is_refused_at_connect_time(pool: PgPool) {
    let mut e = env(pool.clone()).await;
    e.state.allow_private_hosts = false;
    e.state.ical = Some(
        superhost::features::ical::fetch::client(Arc::new(LoopbackDns)).expect("client builds"),
    );
    e.app = app(e.state.clone());
    point_import_at(&e, &pool, "https://feed.example.test/feed.ics").await;

    let (status, body) = sync(&e).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(body["error"]["code"], "UPSTREAM_ERROR");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("private or local")
    );

    let error: Option<String> =
        sqlx::query_scalar("SELECT last_sync_error FROM app.listings WHERE id = $1")
            .bind(e.listing)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(error.unwrap().contains("private or local"));
}
