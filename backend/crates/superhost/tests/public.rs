// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

fn day(offset: i64) -> Date {
    today() + Duration::days(offset)
}

fn iso(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn month_of(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), u8::from(date.month()))
}

struct Env {
    app: axum::Router,
    org: Uuid,
    owner: String,
    osu: Uuid,
    osu_listing: Uuid,
    labone: Uuid,
    labone_listing: Uuid,
    draft: Uuid,
    draft_listing: Uuid,
}

async fn insert_home(
    pool: &PgPool,
    org: Uuid,
    slug: Option<&str>,
    name: &str,
    public_title: &str,
    published: bool,
    archived: bool,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.properties (
             org_id, name, address_line1, address_line2, city, region, postal_code, country_code,
             timezone, bedrooms, bathrooms, half_bathrooms, max_guests, check_in_time, check_out_time,
             wifi_name, wifi_password, door_code, parking_info, house_rules, amenities, notes,
             slug, published_at, public_title, public_summary, public_description, neighbourhood,
             min_nights, max_nights, archived_at)
         VALUES ($1, $2, '12 Dune Rd', 'Flat 2B', 'Accra', 'Greater Accra', 'GA-123', 'GH',
                 'UTC', 2, 1, 0, 4, '15:00', '11:00',
                 'DuneHouseNet', 'sandy-toes-42', '4821', 'Driveway, 2 cars', 'No parties.',
                 '{wifi,air_conditioning,parking}', 'Team only: the gate sticks',
                 $3, CASE WHEN $4 THEN now() - interval '2 hours' END, $5,
                 'Two bedrooms around a shaded garden.', 'Long, plain description.',
                 'Osu', 2, 30, CASE WHEN $6 THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(name)
    .bind(slug)
    .bind(published)
    .bind(public_title)
    .bind(archived)
    .fetch_one(pool)
    .await
    .expect("insert home")
}

async fn insert_direct_listing(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    price: i64,
    status: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.listings (
             org_id, property_id, channel, title, external_url, nightly_price_minor, currency,
             status, ical_import_url, ical_export_token)
         VALUES ($1, $2, 'direct', 'Direct', 'https://www.airbnb.com/rooms/secret-1', $3, 'GHS',
                 $4::app.listing_status, 'https://www.airbnb.com/calendar/ical/1.ics?s=secret',
                 $5)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(price)
    .bind(status)
    .bind(Uuid::new_v4().simple().to_string())
    .fetch_one(pool)
    .await
    .expect("insert direct listing")
}

async fn insert_photo(pool: &PgPool, org: Uuid, property: Uuid, caption: &str, position: i32) {
    let name = format!("garden-{position}.jpg");
    let pathname = format!("org/{org}/property/{property}/{name}");
    sqlx::query(
        "INSERT INTO app.uploads (
             org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes,
             original_name, caption, uploaded_by, is_public, position)
         SELECT $1, 'property', $2, 'image', $3, $4, 'image/jpeg', 120000, $5, $6,
                (SELECT id FROM app.users ORDER BY created_at, id LIMIT 1), true, $7",
    )
    .bind(org)
    .bind(property)
    .bind(format!(
        "https://abc123xyz.public.blob.vercel-storage.com/{pathname}"
    ))
    .bind(&pathname)
    .bind(&name)
    .bind(caption)
    .bind(position)
    .execute(pool)
    .await
    .expect("insert photo");
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_reservation(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    from: Date,
    to: Date,
    status: &str,
    source: &str,
    guest: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, status, source, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, $4::app.reservation_status, $5::app.calendar_source, $6, $7, $8)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(status)
    .bind(source)
    .bind(guest)
    .bind(from)
    .bind(to)
    .fetch_one(pool)
    .await
    .expect("insert reservation")
}

async fn insert_expired_hold(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    from: Date,
    to: Date,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, status, source, guest_name, guest_count,
             check_in, check_out, booking_ref, hold_expires_at)
         VALUES ($1, $2, $3, 'tentative', 'website', 'Expired Person', 2, $4, $5,
                 'EB-7K3Q9P', now() - interval '1 hour')
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(from)
    .bind(to)
    .fetch_one(pool)
    .await
    .expect("insert expired hold")
}

async fn insert_live_hold(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    from: Date,
    to: Date,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (
             org_id, property_id, listing_id, status, source, guest_name, guest_count,
             check_in, check_out, booking_ref, hold_expires_at)
         VALUES ($1, $2, $3, 'tentative', 'website', 'Live Person', 2, $4, $5,
                 'EB-7K3Q9Q', now() + interval '1 hour')
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(from)
    .bind(to)
    .fetch_one(pool)
    .await
    .expect("insert live hold")
}

async fn insert_block(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    from: Date,
    to: Date,
) {
    sqlx::query(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, $4, $5, 'Owner stay')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(from)
    .bind(to)
    .execute(pool)
    .await
    .expect("insert block");
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_review(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    guest_name: &str,
    display_name: &str,
    from: Date,
    overall: i16,
    comment: &str,
    status: &str,
    submitted_hours_ago: i64,
) -> Uuid {
    let reservation = insert_reservation(
        pool,
        org,
        property,
        listing,
        from,
        from + Duration::days(2),
        "checked_out",
        "manual",
        guest_name,
    )
    .await;
    let request: Uuid = sqlx::query_scalar(
        "INSERT INTO app.review_requests
           (org_id, reservation_id, kind, token_hash, expires_at, used_at)
         VALUES ($1, $2, 'manual',
                 encode(sha256(convert_to(gen_random_uuid()::text, 'UTF8')), 'hex'),
                 now() + interval '30 days', now())
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .fetch_one(pool)
    .await
    .expect("insert review request");
    let submitted_at = OffsetDateTime::now_utc() - Duration::hours(submitted_hours_ago);
    sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status, submitted_at,
            hidden_reason, hidden_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6, $6, $6, $6, $6, $7,
                 date_trunc('month', $8::date)::date, $9, $10,
                 CASE WHEN $9 = 'hidden' THEN 'Test hide' END,
                 CASE WHEN $9 = 'hidden' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(property)
    .bind(request)
    .bind(display_name)
    .bind(overall)
    .bind(comment)
    .bind(from)
    .bind(status)
    .bind(submitted_at)
    .fetch_one(pool)
    .await
    .expect("insert review")
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "pub-owner", "pub-owner@example.com", "Owen").await;
    let owner_token = token_for(&keys, "pub-owner", "pub-owner@example.com", "Owen");
    let org = insert_org(&pool, owner, "Ebaar Homes").await;

    let osu = insert_home(
        &pool,
        org,
        Some("osu-garden-flat"),
        "Osu Garden Flat",
        "Osu Garden Flat",
        true,
        false,
    )
    .await;
    let osu_listing = insert_direct_listing(&pool, org, osu, 95_000, "active").await;
    insert_photo(&pool, org, osu, "Garden", 0).await;

    let labone = insert_home(
        &pool,
        org,
        Some("labone-courtyard-house"),
        "Labone Courtyard House",
        "",
        true,
        false,
    )
    .await;
    sqlx::query("UPDATE app.properties SET max_guests = 6, published_at = now() - interval '1 hour' WHERE id = $1")
        .bind(labone)
        .execute(&pool)
        .await
        .unwrap();
    let labone_listing = insert_direct_listing(&pool, org, labone, 160_000, "active").await;

    let draft = insert_home(
        &pool,
        org,
        Some("east-legon-studio"),
        "East Legon Studio",
        "East Legon Studio",
        false,
        false,
    )
    .await;
    let draft_listing = insert_direct_listing(&pool, org, draft, 60_000, "active").await;

    let archived = insert_home(
        &pool,
        org,
        Some("old-cantonments"),
        "Cantonments Penthouse",
        "Cantonments Penthouse",
        true,
        true,
    )
    .await;
    insert_direct_listing(&pool, org, archived, 200_000, "active").await;

    let other_owner = insert_user(&pool, "pub-other", "pub-other@example.com", "Other").await;
    let foreign_org = insert_other_org(&pool, other_owner, "Coastline Stays").await;
    let foreign = insert_home(
        &pool,
        foreign_org,
        Some("other-home"),
        "Other Home",
        "Other Home",
        true,
        false,
    )
    .await;
    insert_direct_listing(&pool, foreign_org, foreign, 50_000, "active").await;

    // A confirmed stay, an owner block, an expired hold and a live hold on the published home.
    insert_reservation(
        &pool,
        org,
        osu,
        osu_listing,
        day(5),
        day(7),
        "confirmed",
        "manual",
        "Jordan Lee",
    )
    .await;
    insert_block(&pool, org, osu, osu_listing, day(10), day(12)).await;
    insert_expired_hold(&pool, org, osu, osu_listing, day(20), day(22)).await;
    insert_live_hold(&pool, org, osu, osu_listing, day(25), day(27)).await;

    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        owner: owner_token,
        osu,
        osu_listing,
        labone,
        labone_listing,
        draft,
        draft_listing,
    }
}

async fn public_call(app: &axum::Router, uri: &str) -> (StatusCode, axum::http::HeaderMap, Value) {
    use tower::ServiceExt;
    let request = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, headers, body)
}

#[sqlx::test]
async fn list_has_only_published_homes_of_the_storefront_sorted_by_publication(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (status, headers, body) = public_call(&e.app, "/public/properties").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("cache-control").unwrap(), "public, max-age=60");
    assert!(body["nextCursor"].is_null());
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|home| home["slug"].as_str().unwrap())
        .collect();
    assert_eq!(
        slugs,
        vec!["osu-garden-flat", "labone-courtyard-house"],
        "unpublished, archived and other-org homes stay private, oldest publication first"
    );
    let osu = &body["data"][0];
    assert_eq!(osu["title"], "Osu Garden Flat");
    assert_eq!(osu["nightlyPriceMinor"], 95_000);
    assert_eq!(osu["currency"], "GHS");
    assert_eq!(osu["location"]["neighbourhood"], "Osu");
    assert_eq!(osu["coverPhoto"]["caption"], "Garden");
    assert_eq!(
        body["data"][1]["title"], "Labone Courtyard House",
        "an empty public title falls back to the property name"
    );
    assert!(body["data"][1]["coverPhoto"].is_null());
}

#[sqlx::test]
async fn list_filters_by_free_stay_and_guest_count(pool: PgPool) {
    let e = env(pool.clone()).await;

    let uri = format!(
        "/public/properties?checkIn={}&checkOut={}&guests=4",
        iso(day(30)),
        iso(day(33))
    );
    let (status, _, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 2, "{body}");

    // The stay overlaps the confirmed reservation at Osu.
    let uri = format!(
        "/public/properties?checkIn={}&checkOut={}",
        iso(day(4)),
        iso(day(9))
    );
    let (_, _, body) = public_call(&e.app, &uri).await;
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|home| home["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, vec!["labone-courtyard-house"], "{body}");

    // Osu sleeps 4; 5 guests leave only Labone (6).
    let (_, _, body) = public_call(&e.app, "/public/properties?guests=5").await;
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|home| home["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, vec!["labone-courtyard-house"]);

    let (status, _, _) = public_call(
        &e.app,
        &format!(
            "/public/properties?checkIn={}&checkOut={}",
            iso(day(9)),
            iso(day(4))
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "reversed range");
    let (status, _, _) = public_call(&e.app, "/public/properties?checkIn=not-a-date").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "malformed date");
}

#[sqlx::test]
async fn detail_is_public_only_for_published_homes(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (status, headers, body) = public_call(&e.app, "/public/properties/osu-garden-flat").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("cache-control").unwrap(), "public, max-age=60");
    assert_eq!(body["description"], "Long, plain description.");
    assert_eq!(body["location"]["city"], "Accra");
    assert_eq!(body["checkInTime"], "15:00");
    assert_eq!(body["minNights"], 2);
    assert_eq!(body["maxNights"], 30);
    assert_eq!(
        body["amenities"],
        json!(["wifi", "air_conditioning", "parking"])
    );
    assert_eq!(body["photos"].as_array().unwrap().len(), 1);
    assert_eq!(body["photos"][0]["caption"], "Garden");

    for slug in [
        "east-legon-studio",
        "old-cantonments",
        "other-home",
        "no-such-home",
    ] {
        let (status, _, _) = public_call(&e.app, &format!("/public/properties/{slug}")).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "{slug} must not exist publicly"
        );
    }
}

#[sqlx::test]
async fn no_storefront_means_no_homes(pool: PgPool) {
    let keys = TestKeys::new();
    let router = app(state_with_db(pool, &keys));
    let (status, _, body) = public_call(&router, "/public/properties").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"], json!([]));
    let (status, _, _) = public_call(&router, "/public/properties/osu-garden-flat").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn availability_shows_booked_blocked_and_expired_hold_nights(pool: PgPool) {
    let e = env(pool.clone()).await;
    let uri = format!(
        "/public/properties/osu-garden-flat/availability?from={}&to={}",
        iso(day(4)),
        iso(day(13))
    );
    let (status, headers, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("cache-control").unwrap(), "private, max-age=30");
    assert_eq!(body["from"], iso(day(4)));
    assert_eq!(body["to"], iso(day(13)));
    let days = body["days"].as_array().unwrap();
    assert_eq!(days.len(), 9);
    let free = |date: Date| {
        days.iter()
            .find(|day| day["date"] == iso(date))
            .map(|day| day["available"].as_bool().unwrap())
            .unwrap()
    };
    assert!(free(day(4)));
    assert!(!free(day(5)), "check-in night is booked");
    assert!(!free(day(6)));
    assert!(free(day(7)), "check-out day is free again");
    assert!(!free(day(10)), "blocked night");
    assert!(free(day(12)));

    // Yesterday is in the past, so it is never available.
    let uri = format!(
        "/public/properties/osu-garden-flat/availability?from={}&to={}",
        iso(day(-1)),
        iso(day(1))
    );
    let (status, _, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["days"][0]["available"], false);
    assert_eq!(body["days"][1]["available"], true);

    // Expired holds and live holds: the first is free, the second is not.
    let uri = format!(
        "/public/properties/osu-garden-flat/availability?from={}&to={}",
        iso(day(20)),
        iso(day(27))
    );
    let (_, _, body) = public_call(&e.app, &uri).await;
    let by_date: Vec<bool> = body["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| day["available"].as_bool().unwrap())
        .collect();
    assert_eq!(
        by_date,
        vec![true, true, true, true, true, false, false],
        "expired hold (20-21) is free, live hold (25-26) is not"
    );

    let (status, _, _) = public_call(
        &e.app,
        &format!(
            "/public/properties/osu-garden-flat/availability?from={}&to={}",
            iso(day(-2)),
            iso(day(1))
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "before today - 1");
    let (status, _, _) = public_call(
        &e.app,
        &format!(
            "/public/properties/osu-garden-flat/availability?from={}&to={}",
            iso(day(1)),
            iso(day(1) + Duration::days(187))
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "more than 186 days");
    let (status, _, _) = public_call(
        &e.app,
        "/public/properties/old-cantonments/availability?from=2026-12-01&to=2026-12-03",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn quote_returns_line_items_payment_shape_and_problems(pool: PgPool) {
    let e = env(pool.clone()).await;
    let uri = format!(
        "/public/properties/osu-garden-flat/quote?checkIn={}&checkOut={}&guests=2",
        iso(day(40)),
        iso(day(43))
    );
    let (status, headers, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
    assert_eq!(body["available"], true);
    assert_eq!(body["nights"], 3);
    assert_eq!(body["guests"], 2);
    assert_eq!(body["nightlyPriceMinor"], 95_000);
    assert_eq!(body["totalMinor"], 285_000);
    assert_eq!(
        body["lineItems"],
        json!([{ "kind": "nights", "label": "3 nights × GHS 950.00", "amountMinor": 285000 }])
    );
    assert_eq!(
        body["payment"],
        json!({ "required": false, "provider": null })
    );
    assert_eq!(body["problems"], json!([]));

    let quote = |check_in: Date, check_out: Date, guests: i16| {
        let app = e.app.clone();
        async move {
            let uri = format!(
                "/public/properties/osu-garden-flat/quote?checkIn={}&checkOut={}&guests={guests}",
                iso(check_in),
                iso(check_out)
            );
            public_call(&app, &uri).await
        }
    };

    let (status, _, body) = quote(day(40), day(41), 2).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["problems"], json!(["stay_length"]));
    assert_eq!(body["available"], false);

    let (_, _, body) = quote(day(40), day(43), 9).await;
    assert_eq!(body["problems"], json!(["too_many_guests"]));

    let (_, _, body) = quote(day(-3), day(-1), 2).await;
    assert_eq!(body["problems"], json!(["date_out_of_range"]));

    // The confirmed reservation at days 5..7 blocks those nights.
    let (_, _, body) = quote(day(5), day(7), 2).await;
    assert_eq!(body["problems"], json!(["unavailable"]));

    // An expired hold is free; a live hold is not.
    let (_, _, body) = quote(day(20), day(22), 2).await;
    assert_eq!(body["problems"], json!([]));
    assert_eq!(body["available"], true);
    let (_, _, body) = quote(day(25), day(27), 2).await;
    assert_eq!(body["problems"], json!(["unavailable"]));

    let (status, _, _) = public_call(
        &e.app,
        &format!(
            "/public/properties/osu-garden-flat/quote?checkIn={}&checkOut={}",
            iso(day(40)),
            iso(day(40))
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "checkOut must follow checkIn"
    );
    let (status, _, _) = public_call(
        &e.app,
        "/public/properties/osu-garden-flat/quote?checkIn=2026-13-01&checkOut=2026-12-04",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "malformed date");
    let (status, _, _) = public_call(
        &e.app,
        "/public/properties/east-legon-studio/quote?checkIn=2026-12-01&checkOut=2026-12-04",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

const FORBIDDEN_KEYS: [&str; 11] = [
    "wifiName",
    "wifiPassword",
    "doorCode",
    "parkingInfo",
    "notes",
    "line2",
    "icalImportUrl",
    "icalExportPath",
    "externalUrl",
    "guestName",
    "listingId",
];

fn collect_keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                out.push(key.clone());
                collect_keys(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_keys(item, out)),
        _ => {}
    }
}

#[sqlx::test]
async fn every_public_response_is_inside_the_allow_list(pool: PgPool) {
    let e = env(pool.clone()).await;
    // One published review (whose stay carries every private value) and one hidden review.
    let review = insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Private Guest Full Name",
        "Ama",
        day(70),
        5,
        "Great place.",
        "published",
        1,
    )
    .await;
    sqlx::query(
        "UPDATE app.reservations
            SET booking_ref = 'EB-NEVER1', guest_email = 'secret@example.com',
                guest_phone = '+233241110000'
          WHERE id = (SELECT reservation_id FROM app.reviews WHERE id = $1)",
    )
    .bind(review)
    .execute(&pool)
    .await
    .unwrap();
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Hidden Guest Full Name",
        "Hidden",
        day(73),
        1,
        "Hidden words must never appear.",
        "hidden",
        0,
    )
    .await;

    let uris = [
        "/public/properties".to_owned(),
        "/public/properties/osu-garden-flat".to_owned(),
        "/public/properties/osu-garden-flat/reviews".to_owned(),
        format!(
            "/public/properties/osu-garden-flat/availability?from={}&to={}",
            iso(day(1)),
            iso(day(5))
        ),
        format!(
            "/public/properties/osu-garden-flat/quote?checkIn={}&checkOut={}&guests=2",
            iso(day(40)),
            iso(day(43))
        ),
    ];
    let mut all = Vec::new();
    for uri in uris {
        let (status, _, body) = public_call(&e.app, &uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {body}");
        all.push(body);
    }

    let mut keys = Vec::new();
    for body in &all {
        collect_keys(body, &mut keys);
    }
    for forbidden in FORBIDDEN_KEYS {
        assert!(
            !keys.iter().any(|key| key == forbidden),
            "{forbidden} must never appear in a public response: {keys:?}"
        );
    }
    // `data-model.md` §10.10: the review, guest and chat "never" keys of every L11 public response.
    const REVIEW_NEVER_KEYS: [&str; 15] = [
        "email",
        "phone",
        "guestEmail",
        "guestPhone",
        "userId",
        "guestUserId",
        "bookingRef",
        "hiddenReason",
        "hiddenBy",
        "visitorId",
        "contactEmail",
        "contactPhone",
        "hiddenAt",
        "liftReason",
        "untilOn",
    ];
    for forbidden in REVIEW_NEVER_KEYS {
        assert!(
            !keys.iter().any(|key| key == forbidden),
            "{forbidden} must never appear in a public response: {keys:?}"
        );
    }

    // The values themselves must not leak either, even under an innocent key.
    let text = serde_json::to_string(&all).unwrap();
    for secret in [
        "sandy-toes-42",
        "4821",
        "DuneHouseNet",
        "Driveway, 2 cars",
        "Team only: the gate sticks",
        "Flat 2B",
        "12 Dune Rd",
        "https://www.airbnb.com/rooms/secret-1",
        "Jordan Lee",
        // The review's stay is private beyond its display name (`data-model.md` §10.10).
        "Private Guest Full Name",
        "Hidden Guest Full Name",
        "EB-NEVER1",
        "secret@example.com",
        "+233241110000",
        "Hidden words must never appear.",
        // The listing id must not appear. The property id does appear inside public photo URLs
        // (`org/<org>/property/<id>/…`), which is how the blob path is built (api.md §11).
        &e.osu_listing.to_string(),
    ] {
        assert!(
            !text.contains(secret),
            "{secret} leaked into a public response"
        );
    }
}

#[sqlx::test]
async fn kind_separates_apartments_from_spaces_and_space_quotes_use_days(pool: PgPool) {
    let db = pool.clone();
    let e = env(pool.clone()).await;
    let org: Uuid =
        sqlx::query_scalar("SELECT id FROM app.organizations WHERE name = 'Ebaar Homes'")
            .fetch_one(&db)
            .await
            .unwrap();
    let labone: Uuid = sqlx::query_scalar(
        "SELECT id FROM app.properties WHERE org_id = $1 AND slug = 'labone-courtyard-house'",
    )
    .bind(org)
    .fetch_one(&db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE app.properties SET kind = 'space', space_type = 'pool', min_nights = 1 WHERE id = $1",
    )
        .bind(labone)
        .execute(&db)
        .await
        .unwrap();

    let (status, _, body) = public_call(&e.app, "/public/properties?kind=space").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|property| property["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, vec!["labone-courtyard-house"]);
    assert_eq!(body["data"][0]["kind"], "space");
    assert_eq!(body["data"][0]["spaceType"], "pool");

    let (_, _, body) = public_call(&e.app, "/public/properties?kind=apartment").await;
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|property| property["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, vec!["osu-garden-flat"]);

    let (status, _, body) = public_call(&e.app, "/public/properties/labone-courtyard-house").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["kind"], "space");
    assert_eq!(body["spaceType"], "pool");

    let uri = format!(
        "/public/properties/labone-courtyard-house/quote?checkIn={}&checkOut={}&guests=2",
        iso(day(120)),
        iso(day(123))
    );
    let (status, _, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["lineItems"][0]["label"], "3 days × GHS 1600.00");

    let uri = format!(
        "/public/properties/labone-courtyard-house/quote?checkIn={}&checkOut={}&guests=2",
        iso(day(140)),
        iso(day(140))
    );
    let (status, _, body) = public_call(&e.app, &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["nights"], 1);
    assert_eq!(body["lineItems"][0]["label"], "1 day × GHS 1600.00");
}

// ---------------------------------------------------------------------------------------------
// Reviews, ratings and badges (GE-10, `api.md` §25.3, `data-model.md` §10.4 rule 9).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_home_without_published_reviews_has_no_rating_and_no_badge(pool: PgPool) {
    let e = env(pool.clone()).await;

    let (status, _, body) = public_call(&e.app, "/public/properties").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for home in body["data"].as_array().unwrap() {
        assert!(home["rating"].is_null(), "no reviews, no rating: {home}");
        assert!(home["badge"].is_null(), "no reviews, no badge: {home}");
    }

    let (status, _, body) = public_call(&e.app, "/public/properties/osu-garden-flat").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["rating"].is_null());
    assert!(body["badge"].is_null());

    let (status, _, body) = public_call(&e.app, "/public/properties/osu-garden-flat/reviews").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!([]));
    assert!(body["nextCursor"].is_null());
}

#[sqlx::test]
async fn the_review_list_is_published_only_newest_first_paged_and_cacheable(pool: PgPool) {
    let e = env(pool.clone()).await;
    // Three published reviews and a newer hidden one that must not appear.
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Ama Mensah",
        "Ama",
        day(60),
        5,
        "Older stay.",
        "published",
        3,
    )
    .await;
    let newest_from = day(66);
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Efua Owusu",
        "Efua",
        day(63),
        4,
        "Middle stay.",
        "published",
        2,
    )
    .await;
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Yaa Asantewaa",
        "Yaa",
        newest_from,
        5,
        "Newer stay.",
        "published",
        1,
    )
    .await;
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Hidden Guest",
        "Hidden",
        day(69),
        1,
        "Hidden words must never appear.",
        "hidden",
        0,
    )
    .await;

    let (status, headers, body) =
        public_call(&e.app, "/public/properties/osu-garden-flat/reviews").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers.get("cache-control").unwrap(), "public, max-age=60");
    let comments: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|review| review["comment"].as_str().unwrap())
        .collect();
    assert_eq!(
        comments,
        vec!["Newer stay.", "Middle stay.", "Older stay."],
        "newest first and the hidden review excluded"
    );
    assert!(!body.to_string().contains("Hidden words"));
    let first = &body["data"][0];
    let mut keys: Vec<&str> = first
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["comment", "displayName", "overall", "stayMonth"],
        "only the §10.10 review columns"
    );
    assert_eq!(first["displayName"], "Yaa");
    assert_eq!(first["stayMonth"], month_of(newest_from));
    assert_eq!(first["overall"], 5);

    // limit and cursor.
    let (status, _, page) =
        public_call(&e.app, "/public/properties/osu-garden-flat/reviews?limit=2").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["data"].as_array().unwrap().len(), 2);
    let cursor = page["nextCursor"].as_str().unwrap().to_owned();
    let (status, _, rest) = public_call(
        &e.app,
        &format!("/public/properties/osu-garden-flat/reviews?limit=2&cursor={cursor}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rest}");
    assert_eq!(rest["data"].as_array().unwrap().len(), 1);
    assert!(rest["nextCursor"].is_null());

    for limit in ["0", "21"] {
        let (status, _, _) = public_call(
            &e.app,
            &format!("/public/properties/osu-garden-flat/reviews?limit={limit}"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "limit {limit}");
    }
    let (status, _, _) = public_call(&e.app, "/public/properties/east-legon-studio/reviews").await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "an unpublished home has none"
    );
}

#[sqlx::test]
async fn ratings_and_badges_use_published_reviews_and_published_homes_only(pool: PgPool) {
    let e = env(pool.clone()).await;
    // Osu: three published fives and one hidden one. Labone: three published fours. Draft: three
    // published fives on an unpublished home, which must not earn a badge.
    for (index, from) in [day(60), day(63), day(66)].into_iter().enumerate() {
        insert_review(
            &pool,
            e.org,
            e.osu,
            e.osu_listing,
            "Ama Mensah",
            &format!("Ama {index}"),
            from,
            5,
            "Excellent.",
            "published",
            3,
        )
        .await;
    }
    insert_review(
        &pool,
        e.org,
        e.osu,
        e.osu_listing,
        "Unhappy Guest",
        "Unhappy",
        day(69),
        1,
        "Hidden rating.",
        "hidden",
        0,
    )
    .await;
    for from in [day(60), day(63), day(66)] {
        insert_review(
            &pool,
            e.org,
            e.labone,
            e.labone_listing,
            "Efua Owusu",
            "Efua",
            from,
            4,
            "Good.",
            "published",
            3,
        )
        .await;
    }
    for from in [day(60), day(63), day(66)] {
        insert_review(
            &pool,
            e.org,
            e.draft,
            e.draft_listing,
            "Draft Guest",
            "Draft",
            from,
            5,
            "Not public.",
            "published",
            3,
        )
        .await;
    }

    // List: rating without categories; the unpublished home is absent and earns no badge.
    let (status, _, body) = public_call(&e.app, "/public/properties").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let osu = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|home| home["slug"] == "osu-garden-flat")
        .unwrap();
    assert_eq!(osu["rating"]["average"], 5.0);
    assert_eq!(osu["rating"]["count"], 3, "the hidden review is excluded");
    assert!(
        osu["rating"].get("categories").is_none(),
        "categories are detail only: {osu}"
    );
    assert_eq!(osu["badge"], "guest_choice");
    let labone = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|home| home["slug"] == "labone-courtyard-house")
        .unwrap();
    assert_eq!(labone["rating"]["average"], 4.0);
    assert_eq!(labone["badge"], "second_favourite");
    assert!(
        !body.to_string().contains("east-legon-studio"),
        "an unpublished home never appears"
    );

    // Detail: the same rating plus the category averages, one decimal each.
    let (status, _, detail) = public_call(&e.app, "/public/properties/osu-garden-flat").await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["rating"]["average"], 5.0);
    assert_eq!(detail["rating"]["count"], 3);
    assert_eq!(detail["rating"]["categories"]["cleanliness"], 5.0);
    assert_eq!(detail["rating"]["categories"]["value"], 5.0);

    // The public review list still hides the hidden review's comment.
    let (_, _, list) = public_call(&e.app, "/public/properties/osu-garden-flat/reviews").await;
    assert!(
        !list.to_string().contains("Hidden rating."),
        "hidden reviews never appear publicly"
    );

    // Summary: badges for the staff screen; the draft home is published: false with no badge.
    let (status, summary) = send(
        &e.app,
        Method::GET,
        "/reviews/summary",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    let row = |property: Uuid| {
        summary["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["propertyId"] == property.to_string())
            .unwrap()
            .clone()
    };
    let osu_row = row(e.osu);
    assert_eq!(osu_row["count"], 3, "hidden reviews are excluded");
    assert_eq!(osu_row["badge"], "guest_choice");
    let labone_row = row(e.labone);
    assert_eq!(labone_row["badge"], "second_favourite");
    let draft_row = row(e.draft);
    assert_eq!(draft_row["published"], false);
    assert_eq!(draft_row["count"], 3, "staff see a draft home's reviews");
    assert!(
        draft_row["badge"].is_null(),
        "an unpublished home earns none"
    );
}

#[sqlx::test]
async fn sort_recommended_puts_the_badged_homes_first(pool: PgPool) {
    let e = env(pool.clone()).await;
    for from in [day(60), day(63), day(66)] {
        insert_review(
            &pool,
            e.org,
            e.labone,
            e.labone_listing,
            "Efua Owusu",
            "Efua",
            from,
            5,
            "Lovely.",
            "published",
            3,
        )
        .await;
    }

    // The default stays publication order: Osu was published first.
    let (status, _, body) = public_call(&e.app, "/public/properties").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|home| home["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, vec!["osu-garden-flat", "labone-courtyard-house"]);

    // Recommended puts the Guest choice home first.
    let (status, _, body) = public_call(&e.app, "/public/properties?sort=recommended").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let slugs: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|home| home["slug"].as_str().unwrap())
        .collect();
    assert_eq!(
        slugs,
        vec!["labone-courtyard-house", "osu-garden-flat"],
        "badge rank first, then publication order"
    );
    assert_eq!(body["data"][0]["badge"], "guest_choice");

    let (status, _, _) = public_call(&e.app, "/public/properties?sort=price").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "an unknown sort value");
}

// ---------------------------------------------------------------------------------------------
// Capabilities follow the routing rules (NT-04, `api.md` §32.10). No provider is reached: every
// save is a database write, and a code or a push is never sent by these calls.
// ---------------------------------------------------------------------------------------------

const CAP_PLUNK_KEY: &str = "re_live_capability_KEYVALUE_1111";
const CAP_SMS_KEY: &str = "appstract_capability_KEYVALUE_2222";
const CAP_OS_KEY: &str = "os_v2_app_capability_KEYVALUE_3333333";
const CAP_APP_ID: &str = "7f1d2c3a-4b5e-4f60-8a71-92b3c4d5e6f7";

async fn capability_world(pool: PgPool) -> (TestKeys, Uuid, String) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes Limited").await;
    let token = token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen");
    (keys, org, token)
}

fn capability_app(pool: &PgPool, keys: &TestKeys) -> axum::Router {
    app(state_with_db(pool.clone(), keys)
        .with_app_env("production")
        .with_encryption_key(Some(superhost::crypto::EncryptionKey::from_bytes(
            [0x77; 32],
        ))))
}

async fn capabilities_now(app: &axum::Router) -> Value {
    let (status, body) = send(app, Method::GET, "/public/capabilities", None, None, None).await;
    assert_eq!(status, StatusCode::OK);
    body
}

#[sqlx::test]
async fn capabilities_with_nothing_saved_are_today_s_answers_plus_the_new_keys(pool: PgPool) {
    let (keys, _org, _) = capability_world(pool.clone()).await;
    let app = capability_app(&pool, &keys);

    let body = capabilities_now(&app).await;

    assert_eq!(
        body,
        json!({
            "emailCodes": false,
            "smsCodes": false,
            "smsCodeCountries": [],
            "bookings": false,
            "push": null
        })
    );
}

#[sqlx::test]
async fn a_saved_live_provider_turns_on_its_code_channel_and_nothing_else(pool: PgPool) {
    let (keys, org, owner) = capability_world(pool.clone()).await;
    let app = capability_app(&pool, &keys);
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&owner),
        Some(org),
        Some(json!({
            "config": { "fromEmail": "bookings@ebaarhomes.com", "fromName": null, "replyTo": null },
            "secrets": { "apiKey": CAP_PLUNK_KEY },
            "enabled": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let body = capabilities_now(&app).await;

    assert_eq!(body["emailCodes"], true);
    assert_eq!(body["smsCodes"], false);
    assert_eq!(body["smsCodeCountries"], json!([]));
    assert_eq!(body["push"], Value::Null);
}

#[sqlx::test]
async fn international_codes_and_web_push_follow_the_switches_and_live_providers(pool: PgPool) {
    let (keys, org, owner) = capability_world(pool.clone()).await;
    let app = capability_app(&pool, &keys);
    let saved = [
        (
            Method::PUT,
            "/integrations/appstract_sms",
            json!({ "config": { "senderId": "EbaarHomes" }, "secrets": { "apiKey": CAP_SMS_KEY }, "enabled": true }),
        ),
        (
            Method::PUT,
            "/integrations/onesignal",
            json!({
                "config": {
                    "appId": CAP_APP_ID,
                    "emailFromAddress": null,
                    "smsFrom": "MG0123456789abcdef0123456789abcdef"
                },
                "secrets": { "apiKey": CAP_OS_KEY },
                "enabled": true
            }),
        ),
        (
            Method::PUT,
            "/notifications/settings",
            json!({
                "emailProvider": "plunk",
                "ghanaSmsProvider": "appstract_sms",
                "fallbackEnabled": true,
                "internationalSms": { "enabled": true, "dailyCap": 100, "countryPrefixes": ["+44"] },
                "otp": { "viaOnesignal": true, "internationalEnabled": true },
                "pushEnabled": true
            }),
        ),
    ];
    for (method, path, body) in saved {
        let (status, reply) = send(&app, method, path, Some(&owner), Some(org), Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {reply}");
    }

    let body = capabilities_now(&app).await;

    assert_eq!(body["smsCodes"], true);
    assert_eq!(body["smsCodeCountries"], json!(["+233", "+44"]));
    assert_eq!(body["push"], json!({ "appId": CAP_APP_ID }));
}
