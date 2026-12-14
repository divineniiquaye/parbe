// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::{Aad, EncryptionKey, SecretMap};
use superhost::features::integrations::ProviderEndpoints;
use time::{Date, Duration, OffsetDateTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use uuid::Uuid;

const SLUG: &str = "osu-garden-flat";
const NIGHTLY: i64 = 95_000;
const FIXED_PRICE: i64 = 25_000;
const QUOTED_PRICE: i64 = 45_000;
const STAY_TOTAL: i64 = NIGHTLY * 2;
const PAYSTACK_KEY: &str = "sk_test_1234567890abcdef";

struct Fixture {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner_id: Uuid,
    owner: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    guest: String,
    guest_id: Uuid,
    keys: TestKeys,
    fixed: Uuid,
    dynamic: Uuid,
    inactive: Uuid,
    usd: Uuid,
    stand_in: StandIn,
}

struct StandIn {
    base: String,
    initialised: Arc<Mutex<Vec<Value>>>,
    handle: JoinHandle<()>,
}

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

async fn seed_paystack(pool: &PgPool, org: Uuid) {
    let key = master_key();
    let secrets = SecretMap::from_pairs([("testApiKey", PAYSTACK_KEY)]);
    let sealed = key
        .seal_secrets(&secrets, &Aad::provider_settings(org, "paystack"))
        .unwrap();
    sqlx::query(
        "INSERT INTO app.provider_settings
             (org_id, provider, status, config, secret_ciphertext, secret_nonce)
         VALUES ($1, 'paystack', 'active', '{\"mode\":\"test\"}', $2, $3)",
    )
    .bind(org)
    .bind(sealed.ciphertext())
    .bind(sealed.nonce().as_slice())
    .execute(pool)
    .await
    .unwrap();
}

async fn stand_in() -> StandIn {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let initialised = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&initialised);
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = vec![0_u8; 16_384];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let line = request.lines().next().unwrap_or_default().to_owned();
            let body = request.split("\r\n\r\n").nth(1).unwrap_or("{}");
            let payload: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let answer = if line.starts_with("POST /transaction/initialize") {
                captured.lock().unwrap().push(payload.clone());
                json!({ "status": true, "message": "ok", "data": {
                    "authorization_url": "https://checkout.paystack.com/test",
                    "access_code": "test-access",
                    "reference": payload["reference"],
                }})
            } else {
                json!({ "status": true, "message": "ok", "data": [] })
            };
            let text = answer.to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                text.len(),
                text
            );
            let _ = stream.write_all(response.as_bytes()).await;
        }
    });
    StandIn {
        base,
        initialised,
        handle,
    }
}

async fn insert_experience(
    pool: &PgPool,
    org: Uuid,
    title: &str,
    mode: &str,
    price_minor: Option<i64>,
    currency: &str,
    active: bool,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.experiences
             (org_id, title, summary, pricing_mode, price_minor, currency, position, active)
         VALUES ($1, $2, 'Something arranged for your stay.', $3, $4, $5, 0, $6)
         RETURNING id",
    )
    .bind(org)
    .bind(title)
    .bind(mode)
    .bind(price_minor)
    .bind(currency)
    .bind(active)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "x-owner", "owner@x.test", "Owen Owner").await;
    verify_email(&pool, owner_id).await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes").await;
    sqlx::query("UPDATE app.organizations SET default_currency = 'GHS' WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    for (sub, role) in [
        ("x-manager", "manager"),
        ("x-support", "support"),
        ("x-cleaner", "cleaner"),
        ("x-maintenance", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, &format!("{sub}@x.test"), sub).await;
        add_member(&pool, org, user, role).await;
    }
    let guest_id = insert_user(&pool, "x-guest", "ama@x.test", "Ama Guest").await;
    verify_email(&pool, guest_id).await;

    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Osu Garden Flat', $2, now(), 'Accra', 'Greater Accra', 'Osu',
             '12 Oxford Street', 'GA-123', 4, 2, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(org)
    .bind(SLUG)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu Garden Flat', $3, 'GHS', 'active', $4)",
    )
    .bind(org)
    .bind(property)
    .bind(NIGHTLY)
    .bind("b".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let fixed = insert_experience(
        &pool,
        org,
        "Airport pickup",
        "fixed",
        Some(FIXED_PRICE),
        "GHS",
        true,
    )
    .await;
    let dynamic = insert_experience(&pool, org, "Private chef", "dynamic", None, "GHS", true).await;
    let inactive = insert_experience(
        &pool,
        org,
        "Spa and wellness",
        "fixed",
        Some(30_000),
        "GHS",
        false,
    )
    .await;
    let usd = insert_experience(
        &pool,
        org,
        "Private transfer",
        "fixed",
        Some(5_000),
        "USD",
        true,
    )
    .await;

    seed_paystack(&pool, org).await;
    let stand_in = stand_in().await;
    let endpoints = ProviderEndpoints {
        plunk: stand_in.base.clone(),
        appstract_sms: stand_in.base.clone(),
        onesignal: stand_in.base.clone(),
        paystack: stand_in.base.clone(),
    };
    let app = app(state_with_db(pool.clone(), &keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(endpoints)
        .with_app_env("test"));

    Fixture {
        app,
        pool,
        org,
        owner_id,
        owner: token_for(&keys, "x-owner", "owner@x.test", "Owen Owner"),
        manager: token_for(&keys, "x-manager", "x-manager@x.test", "x-manager"),
        support: token_for(&keys, "x-support", "x-support@x.test", "x-support"),
        cleaner: token_for(&keys, "x-cleaner", "x-cleaner@x.test", "x-cleaner"),
        maintenance: token_for(
            &keys,
            "x-maintenance",
            "x-maintenance@x.test",
            "x-maintenance",
        ),
        guest: token_for(&keys, "x-guest", "ama@x.test", "Ama Guest"),
        guest_id,
        keys,
        fixed,
        dynamic,
        inactive,
        usd,
        stand_in,
    }
}

async fn extra_guest(f: &Fixture, sub: &str) -> (Uuid, String) {
    let email = format!("{sub}@x.test");
    let id = insert_user(&f.pool, sub, &email, sub).await;
    verify_email(&f.pool, id).await;
    (id, token_for(&f.keys, sub, &email, sub))
}

fn soon() -> Date {
    OffsetDateTime::now_utc().date() + Duration::days(10)
}

fn body(check_in: Date, key: Uuid, experiences: Option<Value>) -> Value {
    let mut body = json!({
        "propertySlug": SLUG,
        "checkIn": check_in.to_string(),
        "checkOut": (check_in + Duration::days(2)).to_string(),
        "guestCount": 2,
        "guestName": "Ama Guest",
        "idempotencyKey": key,
    });
    if let Some(experiences) = experiences {
        body["experiences"] = experiences;
    }
    body
}

fn pick(id: Uuid) -> Value {
    json!({ "experienceId": id })
}

fn pick_note(id: Uuid, note: &str) -> Value {
    json!({ "experienceId": id, "note": note })
}

async fn create_with(
    f: &Fixture,
    token: &str,
    check_in: Date,
    key: Uuid,
    experiences: Option<Value>,
) -> (StatusCode, Value) {
    send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(token),
        None,
        Some(body(check_in, key, experiences)),
    )
    .await
}

async fn create_booking(f: &Fixture, experiences: Option<Value>) -> (StatusCode, Value) {
    let token = f.guest.clone();
    create_with(f, &token, soon(), Uuid::new_v4(), experiences).await
}

async fn book(f: &Fixture, experiences: Option<Value>) -> (String, Uuid) {
    let (status, created) = create_booking(f, experiences).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id = reservation_id(f, &reference).await;
    (reference, id)
}

async fn reservation_id(f: &Fixture, reference: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM app.reservations WHERE org_id = $1 AND booking_ref = $2")
        .bind(f.org)
        .bind(reference)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

async fn confirm(f: &Fixture, reference: &str) -> Value {
    let id = reservation_id(f, reference).await;
    let (status, json) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    json
}

async fn staff_view(f: &Fixture, id: Uuid) -> Value {
    let (status, json) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{id}"),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    json
}

fn addon_id(view: &Value, title: &str) -> String {
    view["experiences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["title"] == title)
        .unwrap_or_else(|| panic!("no add-on titled {title}: {view}"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn addon<'a>(view: &'a Value, title: &str) -> &'a Value {
    view["experiences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["title"] == title)
        .unwrap_or_else(|| panic!("no add-on titled {title}: {view}"))
}

async fn quote(
    f: &Fixture,
    token: &str,
    reservation: Uuid,
    addon: &str,
    body: Value,
) -> (StatusCode, Value) {
    send(
        &f.app,
        Method::PATCH,
        &format!("/reservations/{reservation}/experiences/{addon}"),
        Some(token),
        Some(f.org),
        Some(body),
    )
    .await
}

async fn pay(f: &Fixture, reference: &str) -> (StatusCode, Value) {
    let guest = f.guest.clone();
    send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{reference}/pay"),
        Some(&guest),
        None,
        None,
    )
    .await
}

async fn audits(f: &Fixture, action: &str) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT changes FROM app.audit_log WHERE org_id = $1 AND action = $2 ORDER BY id",
    )
    .bind(f.org)
    .bind(action)
    .fetch_all(&f.pool)
    .await
    .unwrap()
}

async fn money(f: &Fixture, id: Uuid) -> (i64, Option<i64>) {
    sqlx::query_as("SELECT experiences_minor, total_minor FROM app.reservations WHERE id = $1")
        .bind(id)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

async fn attempt_count(f: &Fixture) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.payment_attempts WHERE org_id = $1")
        .bind(f.org)
        .fetch_one(&f.pool)
        .await
        .unwrap()
}

async fn restrict(f: &Fixture, user: Uuid, kind: &str, until: Option<Date>) {
    sqlx::query(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, user_id, kind, until_on, reason, created_by)
         VALUES ($1, 'u_' || $2::text, $2, $3, $4, 'Test restriction', $5)",
    )
    .bind(f.org)
    .bind(user)
    .bind(kind)
    .bind(until)
    .bind(f.owner_id)
    .execute(&f.pool)
    .await
    .unwrap();
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn selections_that_are_not_available_are_one_neutral_422(pool: PgPool) {
    let f = fixture(pool).await;
    let foreign_owner = insert_user(&f.pool, "x-foreign", "other@org.test", "Other Owner").await;
    let foreign = insert_other_org(&f.pool, foreign_owner, "Other Stays").await;
    let foreign_experience = insert_experience(
        &f.pool,
        foreign,
        "Private chef",
        "dynamic",
        None,
        "GHS",
        true,
    )
    .await;

    let cases = [
        ("unknown id", vec![pick(Uuid::new_v4())]),
        ("inactive", vec![pick(f.inactive)]),
        ("another org's row", vec![pick(foreign_experience)]),
        ("another currency", vec![pick(f.usd)]),
        (
            "one good and one inactive",
            vec![pick(f.fixed), pick(f.inactive)],
        ),
    ];
    for (what, selection) in cases {
        let (status, json) = create_booking(&f, Some(json!(selection))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{what}: {json}");
        assert_eq!(json["error"]["code"], "BUSINESS_RULE", "{what}: {json}");
        assert_eq!(
            json["error"]["details"]["rule"], "experience_unavailable",
            "{what}: {json}"
        );
        assert_eq!(
            json["error"]["message"], "One of those experiences is not available for these dates.",
            "{what} never says which or why: {json}"
        );
    }

    // No stay and no add-on was written for any of the refusals.
    let stays: i64 = sqlx::query_scalar("SELECT count(*) FROM app.reservations WHERE org_id = $1")
        .bind(f.org)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(stays, 0);
    let addons: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.reservation_experiences WHERE org_id = $1")
            .bind(f.org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(addons, 0);
}

#[sqlx::test]
async fn selection_shape_rules_are_400(pool: PgPool) {
    let f = fixture(pool).await;
    let nine: Vec<Value> = (0..9).map(|_| pick(Uuid::new_v4())).collect();
    let cases = [
        ("nine entries", json!(nine)),
        ("a repeated id", json!([pick(f.fixed), pick(f.fixed)])),
        (
            "a 501-character note",
            json!([pick_note(f.fixed, &"x".repeat(501))]),
        ),
        (
            "an unknown field",
            json!([{ "experienceId": f.fixed, "colour": "clay" }]),
        ),
    ];
    for (what, selection) in cases {
        let (status, json) = create_booking(&f, Some(json!(selection))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {json}");
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR", "{what}: {json}");
    }
    let (_, json) = create_booking(&f, Some(json!([pick_note(f.fixed, &"x".repeat(501))]))).await;
    assert_eq!(
        json["error"]["details"]["fields"]["experiences[0].note"],
        "must be at most 500 characters"
    );
    let (_, json) = create_booking(&f, Some(json!([pick(f.fixed), pick(f.fixed)]))).await;
    assert_eq!(
        json["error"]["details"]["fields"]["experiences"],
        "must not repeat an experience"
    );

    // The boundary passes: a 500-character note, padded, is trimmed to exactly 500.
    let note = format!("  {}  ", "y".repeat(500));
    let (status, created) = create_booking(&f, Some(json!([pick_note(f.fixed, &note)]))).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["experiences"][0]["note"], "y".repeat(500));
}

#[sqlx::test]
async fn restrictions_still_stop_an_experience_selection(pool: PgPool) {
    let f = fixture(pool).await;
    restrict(&f, f.guest_id, "banned", None).await;

    let (status, json) = create_booking(&f, Some(json!([pick(f.fixed)]))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "guest_restricted");

    let (suspended_id, suspended) = extra_guest(&f, "x-suspended").await;
    let until = OffsetDateTime::now_utc().date() + Duration::days(5);
    restrict(&f, suspended_id, "suspended", Some(until)).await;
    let (status, json) = create_with(
        &f,
        &suspended,
        soon(),
        Uuid::new_v4(),
        Some(json!([pick(f.fixed)])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "guest_restricted");

    // No selection reached the database.
    let addons: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.reservation_experiences WHERE org_id = $1")
            .bind(f.org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(addons, 0);

    // Lifting the ban lets the same call through.
    sqlx::query(
        "UPDATE app.guest_restrictions SET lifted_at = now(), lifted_by = $2,
                lift_reason = 'Lifted for the test'
          WHERE org_id = $1 AND user_id = $3",
    )
    .bind(f.org)
    .bind(f.owner_id)
    .bind(f.guest_id)
    .execute(&f.pool)
    .await
    .unwrap();
    let (status, created) = create_booking(&f, Some(json!([pick(f.fixed)]))).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
}

#[sqlx::test]
async fn only_owner_admin_and_manager_may_quote(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    for (who, token) in [
        ("support", &f.support),
        ("cleaner", &f.cleaner),
        ("maintenance", &f.maintenance),
    ] {
        let (status, json) = quote(
            &f,
            token,
            id,
            &addon_ref,
            json!({ "priceMinor": QUOTED_PRICE }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{who}: {json}");
        assert_eq!(json["error"]["code"], "FORBIDDEN", "{who}");
    }

    // Nothing moved.
    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, 0);
    assert_eq!(total, Some(STAY_TOTAL));

    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (status, json) = quote(&f, &f.manager, id, &addon_ref, json!({ "decline": true })).await;
    // The manager is allowed too, but the item is no longer pending.
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "invalid_transition");
}

#[sqlx::test]
async fn another_orgs_stay_or_addon_is_404(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, mine) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, mine).await;
    let my_addon = addon_id(&view, "Private chef");

    let foreign_owner = insert_user(&f.pool, "x-foreign", "other@org.test", "Other Owner").await;
    let foreign = insert_other_org(&f.pool, foreign_owner, "Other Stays").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Foreign Flat', 'foreign-flat', now(), 'Kumasi', 'Ashanti', 'Adum',
             '1 Road', 'KS-1', 2, 1, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(foreign)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Foreign Flat', 50000, 'GHS', 'active', $3)
         RETURNING id",
    )
    .bind(foreign)
    .bind(property)
    .bind("c".repeat(64))
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let foreign_stay: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, status, guest_name,
             check_in, check_out, total_minor, currency, payment_status, booking_ref, created_by)
         VALUES ($1, $2, $3, 'website', 'confirmed', 'Foreign Guest', current_date + 10,
                 current_date + 12, 100000, 'GHS', 'awaiting_payment', 'EB-ZZZZZZ', $4)
         RETURNING id",
    )
    .bind(foreign)
    .bind(property)
    .bind(listing)
    .bind(foreign_owner)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let foreign_addon: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservation_experiences
             (org_id, reservation_id, title, pricing_mode, currency, quote_status)
         VALUES ($1, $2, 'Foreign extra', 'dynamic', 'GHS', 'pending')
         RETURNING id",
    )
    .bind(foreign)
    .bind(foreign_stay)
    .fetch_one(&f.pool)
    .await
    .unwrap();

    let (status, json) = quote(
        &f,
        &f.owner,
        foreign_stay,
        &foreign_addon.to_string(),
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    let (status, json) = quote(
        &f,
        &f.owner,
        foreign_stay,
        &my_addon,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    let (status, json) = quote(
        &f,
        &f.owner,
        mine,
        &foreign_addon.to_string(),
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    let (status, json) = quote(
        &f,
        &f.owner,
        mine,
        &Uuid::new_v4().to_string(),
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    // The foreign row was not touched.
    let status: String =
        sqlx::query_scalar("SELECT quote_status FROM app.reservation_experiences WHERE id = $1")
            .bind(foreign_addon)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(status, "pending");
}

#[sqlx::test]
async fn a_fixed_addon_cannot_be_quoted(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.fixed)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Airport pickup");

    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "experience_not_dynamic");

    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, FIXED_PRICE);
    assert_eq!(total, Some(STAY_TOTAL + FIXED_PRICE));
}

#[sqlx::test]
async fn a_stay_that_is_not_confirmed_cannot_be_quoted(pool: PgPool) {
    let f = fixture(pool).await;
    let (_, id) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "invalid_transition");

    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, 0);
    assert_eq!(total, Some(STAY_TOTAL));
}

#[sqlx::test]
async fn a_live_payment_attempt_blocks_a_quote_but_a_failed_one_does_not(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    sqlx::query(
        "INSERT INTO app.payment_attempts
             (org_id, reservation_id, reference, amount_minor, currency, status)
         VALUES ($1, $2, 'PAY-EX03-ONE', $3, 'GHS', 'initialized')",
    )
    .bind(f.org)
    .bind(id)
    .bind(STAY_TOTAL)
    .execute(&f.pool)
    .await
    .unwrap();

    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["error"]["code"], "payment_started");

    // The guest must not be charged a stale amount, so nothing moved.
    let (experiences_minor, _) = money(&f, id).await;
    assert_eq!(experiences_minor, 0);

    sqlx::query(
        "UPDATE app.payment_attempts SET status = 'failed' WHERE reference = 'PAY-EX03-ONE'",
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(addon(&json, "Private chef")["status"], "quoted");
}

#[sqlx::test]
async fn a_bad_quote_body_is_400(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    let cases = [
        ("zero", json!({ "priceMinor": 0 })),
        ("negative", json!({ "priceMinor": -5 })),
        (
            "both fields",
            json!({ "priceMinor": QUOTED_PRICE, "decline": true }),
        ),
        ("neither field", json!({})),
        ("decline false", json!({ "decline": false })),
        (
            "unknown field",
            json!({ "priceMinor": QUOTED_PRICE, "note": "hi" }),
        ),
    ];
    for (what, body) in cases {
        let (status, json) = quote(&f, &f.owner, id, &addon_ref, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {json}");
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR", "{what}: {json}");
    }

    // The item is still pending and no money moved.
    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, 0);
    assert_eq!(total, Some(STAY_TOTAL));
    let view = staff_view(&f, id).await;
    assert_eq!(addon(&view, "Private chef")["status"], "pending");
}

// ---------------------------------------------------------------------------------------------
// Good twins: the booking request and its snapshot.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_fixed_addon_joins_the_total_and_a_dynamic_one_starts_pending(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, created) = create_booking(
        &f,
        Some(json!([
            pick_note(f.fixed, "  Please meet us at Terminal 3.  "),
            pick(f.dynamic),
        ])),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["totalMinor"], STAY_TOTAL + FIXED_PRICE);
    assert_eq!(created["currency"], "GHS");
    assert_eq!(created["experiencesPending"], true);
    assert!(
        created.get("guestRestriction").is_none(),
        "a guest response never carries the restriction: {created}"
    );
    assert_eq!(created["experiences"].as_array().unwrap().len(), 2);

    let fixed = addon(&created, "Airport pickup");
    assert_eq!(fixed["pricingMode"], "fixed");
    assert_eq!(fixed["priceMinor"], FIXED_PRICE);
    assert_eq!(fixed["currency"], "GHS");
    assert_eq!(fixed["note"], "Please meet us at Terminal 3.");
    assert_eq!(fixed["status"], "fixed");
    let dynamic = addon(&created, "Private chef");
    assert_eq!(dynamic["pricingMode"], "dynamic");
    assert_eq!(dynamic["priceMinor"], Value::Null);
    assert_eq!(dynamic["note"], Value::Null);
    assert_eq!(dynamic["status"], "pending");

    // The money columns and the snapshots in the database.
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id = reservation_id(&f, &reference).await;
    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, FIXED_PRICE);
    assert_eq!(total, Some(STAY_TOTAL + FIXED_PRICE));
    let rows: Vec<(String, String, Option<i64>, String, String)> = sqlx::query_as(
        "SELECT title, pricing_mode, unit_price_minor, currency, quote_status
           FROM app.reservation_experiences
          WHERE org_id = $1 AND reservation_id = $2
          ORDER BY created_at, id",
    )
    .bind(f.org)
    .bind(id)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    let airport = rows.iter().find(|row| row.0 == "Airport pickup").unwrap();
    assert_eq!(
        (
            airport.1.as_str(),
            airport.2,
            airport.3.as_str(),
            airport.4.as_str()
        ),
        ("fixed", Some(FIXED_PRICE), "GHS", "fixed")
    );
    let chef = rows.iter().find(|row| row.0 == "Private chef").unwrap();
    assert_eq!(
        (chef.1.as_str(), chef.2, chef.3.as_str(), chef.4.as_str()),
        ("dynamic", None, "GHS", "pending")
    );

    // The guest read and the list agree with the create response.
    let (status, read) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["totalMinor"], STAY_TOTAL + FIXED_PRICE);
    assert_eq!(read["experiencesPending"], true);
    assert_eq!(addon(&read, "Private chef")["status"], "pending");
    assert!(read.get("guestRestriction").is_none());
    let (status, list) = send(
        &f.app,
        Method::GET,
        "/guest/bookings",
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["data"][0]["experiences"].as_array().unwrap().len(), 2);
    assert!(list["data"][0].get("guestRestriction").is_none());

    // The `booking.request` audit names the selected experience ids.
    let audits = audits(&f, "booking.request").await;
    assert_eq!(audits.len(), 1);
    let ids: Vec<&str> = audits[0]["after"]["experienceIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    assert_eq!(ids, [f.fixed.to_string(), f.dynamic.to_string()]);
    assert_eq!(audits[0]["after"]["experiencesMinor"], FIXED_PRICE);

    // A later catalogue edit changes only future bookings: the add-on keeps its snapshot.
    let (status, json) = send(
        &f.app,
        Method::PATCH,
        &format!("/experiences/{}", f.fixed),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "title": "Airport pickup and drop-off", "priceMinor": 99_000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (status, read) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let fixed = addon(&read, "Airport pickup");
    assert_eq!(fixed["priceMinor"], FIXED_PRICE);
    assert_eq!(read["totalMinor"], STAY_TOTAL + FIXED_PRICE);

    // The staff view carries the same array plus the quote provenance and the pending flag.
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    assert_eq!(view["experiencesPending"], true);
    assert_eq!(addon(&view, "Airport pickup")["quotedBy"], Value::Null);
    assert_eq!(addon(&view, "Airport pickup")["quotedAt"], Value::Null);
    assert_eq!(addon(&view, "Private chef")["status"], "pending");
}

#[sqlx::test]
async fn the_idempotency_replay_compares_the_selection_and_notes(pool: PgPool) {
    let f = fixture(pool).await;
    let key = Uuid::new_v4();
    let selection = json!([
        pick_note(f.fixed, "Meet us at Terminal 3."),
        pick(f.dynamic),
    ]);
    let (status, created) = create_with(&f, &f.guest, soon(), key, Some(selection.clone())).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let reference = created["ref"].as_str().unwrap().to_owned();

    let (status, replayed) = create_with(&f, &f.guest, soon(), key, Some(selection.clone())).await;
    assert_eq!(status, StatusCode::OK, "{replayed}");
    assert_eq!(replayed["ref"], reference.as_str());
    assert_eq!(replayed["experiences"].as_array().unwrap().len(), 2);

    // The same ids with a different note are a different request.
    let changed_note = json!([
        pick_note(f.fixed, "Meet us at Terminal 1."),
        pick(f.dynamic),
    ]);
    let (status, json) = create_with(&f, &f.guest, soon(), key, Some(changed_note)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "idempotency_key_reused");

    // An extra experience is a different request too.
    let extra = json!([
        pick_note(f.fixed, "Meet us at Terminal 3."),
        pick(f.dynamic),
        pick(f.inactive),
    ]);
    let (status, json) = create_with(&f, &f.guest, soon(), key, Some(extra)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "idempotency_key_reused");

    // The same ids without a note are not the same request when a note was sent.
    let no_note = json!([pick(f.fixed), pick(f.dynamic)]);
    let (status, json) = create_with(&f, &f.guest, soon(), key, Some(no_note)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "idempotency_key_reused");

    // One stay, two add-ons, however many replays.
    let stays: i64 = sqlx::query_scalar("SELECT count(*) FROM app.reservations WHERE org_id = $1")
        .bind(f.org)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(stays, 1);
    let addons: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.reservation_experiences WHERE org_id = $1")
            .bind(f.org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(addons, 2);
}

#[sqlx::test]
async fn a_quote_prices_one_item_and_moves_the_money_in_one_transaction(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.fixed), pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    let (status, updated) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["experiencesPending"], false);
    assert_eq!(
        updated["totalMinor"],
        STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE
    );
    let chef = addon(&updated, "Private chef");
    assert_eq!(chef["status"], "quoted");
    assert_eq!(chef["priceMinor"], QUOTED_PRICE);
    assert_eq!(chef["currency"], "GHS");
    assert_eq!(chef["quotedBy"], f.owner_id.to_string());
    assert!(chef["quotedAt"].is_string(), "{chef}");
    assert_eq!(addon(&updated, "Airport pickup")["status"], "fixed");

    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, FIXED_PRICE + QUOTED_PRICE);
    assert_eq!(total, Some(STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE));
    let quoted: (String, Option<i64>, Option<Uuid>, bool) = sqlx::query_as(
        "SELECT quote_status, unit_price_minor, quoted_by, quoted_at IS NOT NULL
           FROM app.reservation_experiences WHERE id = $1",
    )
    .bind(Uuid::parse_str(&addon_ref).unwrap())
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(
        quoted,
        (
            "quoted".to_owned(),
            Some(QUOTED_PRICE),
            Some(f.owner_id),
            true
        )
    );

    // One audit row names the change and both money columns.
    let audits = audits(&f, "reservation.experience_quote").await;
    assert_eq!(audits.len(), 1, "{audits:?}");
    assert_eq!(audits[0]["before"]["quoteStatus"], "pending");
    assert_eq!(audits[0]["after"]["quoteStatus"], "quoted");
    assert_eq!(audits[0]["after"]["unitPriceMinor"], QUOTED_PRICE);
    assert_eq!(
        audits[0]["after"]["experiencesMinor"],
        FIXED_PRICE + QUOTED_PRICE
    );
    assert_eq!(
        audits[0]["after"]["totalMinor"],
        STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE
    );

    // The staff read agrees.
    let view = staff_view(&f, id).await;
    assert_eq!(view["totalMinor"], STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE);
    assert_eq!(addon(&view, "Private chef")["status"], "quoted");

    // The guest's view shows the price and status but never who quoted it, and never the
    // restriction (`data-model.md` §11.1 rule 6).
    let (status, read) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["totalMinor"], STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE);
    assert_eq!(addon(&read, "Private chef")["priceMinor"], QUOTED_PRICE);
    assert!(addon(&read, "Private chef").get("quotedBy").is_none());
    assert!(addon(&read, "Private chef").get("quotedAt").is_none());
    assert!(read.get("guestRestriction").is_none());
}

#[sqlx::test]
async fn a_decline_changes_no_money(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.fixed), pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");

    let (status, updated) = quote(&f, &f.owner, id, &addon_ref, json!({ "decline": true })).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["experiencesPending"], false);
    assert_eq!(updated["totalMinor"], STAY_TOTAL + FIXED_PRICE);
    let chef = addon(&updated, "Private chef");
    assert_eq!(chef["status"], "declined");
    assert_eq!(chef["priceMinor"], Value::Null);
    assert!(chef["quotedAt"].is_string(), "{chef}");

    let (experiences_minor, total) = money(&f, id).await;
    assert_eq!(experiences_minor, FIXED_PRICE);
    assert_eq!(total, Some(STAY_TOTAL + FIXED_PRICE));

    let audits = audits(&f, "reservation.experience_quote").await;
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0]["after"]["quoteStatus"], "declined");
    assert_eq!(audits[0]["after"]["unitPriceMinor"], Value::Null);
    assert_eq!(audits[0]["after"]["experiencesMinor"], FIXED_PRICE);
    assert_eq!(audits[0]["after"]["totalMinor"], STAY_TOTAL + FIXED_PRICE);
}

// ---------------------------------------------------------------------------------------------
// Good twins: the payment gate.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn payment_waits_for_a_quote_then_starts_for_the_new_total(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.fixed), pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;

    let (status, json) = pay(&f, &reference).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "experiences_pending");
    assert_eq!(
        json["error"]["message"],
        "We are confirming the price of your experiences."
    );
    assert_eq!(attempt_count(&f).await, 0, "no attempt was written");
    assert!(
        f.stand_in.initialised.lock().unwrap().is_empty(),
        "the provider was never called"
    );

    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");
    let (status, json) = quote(
        &f,
        &f.owner,
        id,
        &addon_ref,
        json!({ "priceMinor": QUOTED_PRICE }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    let (status, started) = pay(&f, &reference).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert!(started["authorizationUrl"].is_string(), "{started}");
    let captured = f.stand_in.initialised.lock().unwrap().clone();
    assert_eq!(captured.len(), 1, "{captured:?}");
    assert_eq!(
        captured[0]["amount"],
        STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE
    );
    assert_eq!(captured[0]["currency"], "GHS");
    let paid_amount: i64 =
        sqlx::query_scalar("SELECT amount_minor FROM app.payment_attempts WHERE org_id = $1")
            .bind(f.org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(paid_amount, STAY_TOTAL + FIXED_PRICE + QUOTED_PRICE);

    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_declined_addon_never_blocks_payment(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.dynamic)]))).await;
    confirm(&f, &reference).await;
    let view = staff_view(&f, id).await;
    let addon_ref = addon_id(&view, "Private chef");
    let (status, json) = quote(&f, &f.owner, id, &addon_ref, json!({ "decline": true })).await;
    assert_eq!(status, StatusCode::OK, "{json}");

    let (status, started) = pay(&f, &reference).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let captured = f.stand_in.initialised.lock().unwrap().clone();
    assert_eq!(captured.len(), 1, "{captured:?}");
    assert_eq!(
        captured[0]["amount"], STAY_TOTAL,
        "the declined item is not charged"
    );

    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_fixed_only_booking_pays_exactly_as_before(pool: PgPool) {
    let f = fixture(pool).await;
    let (reference, id) = book(&f, Some(json!([pick(f.fixed)]))).await;
    assert_eq!(
        money(&f, id).await,
        (FIXED_PRICE, Some(STAY_TOTAL + FIXED_PRICE))
    );
    confirm(&f, &reference).await;

    let (status, started) = pay(&f, &reference).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let captured = f.stand_in.initialised.lock().unwrap().clone();
    assert_eq!(captured.len(), 1, "{captured:?}");
    assert_eq!(captured[0]["amount"], STAY_TOTAL + FIXED_PRICE);

    // A booking without the optional array carries an empty list and no pending flag.
    let (status, plain) = create_with(
        &f,
        &f.guest,
        soon() + Duration::days(10),
        Uuid::new_v4(),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{plain}");
    assert_eq!(plain["experiences"], json!([]));
    assert_eq!(plain["experiencesPending"], false);
    assert_eq!(plain["totalMinor"], STAY_TOTAL);

    f.stand_in.handle.abort();
}
