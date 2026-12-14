#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const SLUG: &str = "osu-garden-flat";

struct Fixture {
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    app: Router,
    pool: PgPool,
    owner_token: String,
    keys: TestKeys,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "b-owner", "owner@ebaar.example", "Owner").await;
    verify_email(&pool, owner).await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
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
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu Garden Flat', 95000, 'GHS', 'active', $3)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("a".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let owner_token = token_for(&keys, "b-owner", "owner@ebaar.example", "Owner");
    let app = app(state_with_db(pool.clone(), &keys));
    Fixture {
        org,
        property,
        listing,
        app,
        pool,
        owner_token,
        keys,
    }
}

fn token(f: &Fixture, sub: &str, email: &str) -> String {
    token_for(&f.keys, sub, email, "Guest")
}

fn body(check_in: Date, check_out: Date, key: Uuid) -> Value {
    json!({
        "propertySlug": SLUG,
        "checkIn": check_in.to_string(),
        "checkOut": check_out.to_string(),
        "guestCount": 2,
        "guestName": "Ama Mensah",
        "notes": "Arriving late.",
        "idempotencyKey": key,
    })
}

fn soon() -> Date {
    OffsetDateTime::now_utc().date() + Duration::days(10)
}

async fn create(
    f: &Fixture,
    token: &str,
    check_in: Date,
    check_out: Date,
    key: Uuid,
) -> (StatusCode, Value) {
    send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(token),
        None,
        Some(body(check_in, check_out, key)),
    )
    .await
}

#[sqlx::test]
async fn a_verified_guest_creates_a_hold_and_reads_it_back(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (status, created) =
        create(&f, &guest, start, start + Duration::days(3), Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert!(created["ref"].as_str().unwrap().starts_with("EB-"));
    assert_eq!(created["status"], "tentative");
    assert_eq!(created["totalMinor"], 285000);
    assert_eq!(created["currency"], "GHS");
    assert_eq!(created["property"]["slug"], SLUG);
    assert_eq!(created["property"]["address"], Value::Null);
    assert_eq!(created["canCancel"], true);
    assert!(created["holdExpiresAt"].is_string());

    let reference = created["ref"].as_str().unwrap();
    let (status, read) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["ref"], reference);

    // Another guest sees a 404, never the booking.
    let other = token(&f, "g-other", "other@example.com");
    let (status, _) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&other),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The audit row names the guest as the actor.
    let (action, actor): (String, Option<Uuid>) = sqlx::query_as(
        "SELECT action, actor_user_id FROM app.audit_log WHERE action = 'booking.request'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(action, "booking.request");
    assert!(actor.is_some());
}

#[sqlx::test]
async fn every_rule_has_its_code_and_unknown_homes_are_404(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let today = OffsetDateTime::now_utc().date();

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(&guest),
        None,
        Some(json!({
            "propertySlug": "missing-home", "checkIn": soon().to_string(),
            "checkOut": (soon() + Duration::days(2)).to_string(), "guestCount": 2,
            "guestName": "Ama", "idempotencyKey": Uuid::new_v4(),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    for (label, check_in, check_out, guests, rule) in [
        (
            "one night",
            soon(),
            soon() + Duration::days(1),
            2,
            "stay_length",
        ),
        (
            "too long",
            soon(),
            soon() + Duration::days(31),
            2,
            "stay_length",
        ),
        (
            "past",
            today - Duration::days(1),
            today + Duration::days(2),
            2,
            "date_out_of_range",
        ),
        (
            "too many guests",
            soon(),
            soon() + Duration::days(2),
            5,
            "too_many_guests",
        ),
    ] {
        let (status, body) = send(
            &f.app,
            Method::POST,
            "/guest/bookings",
            Some(&guest),
            None,
            Some(json!({
                "propertySlug": SLUG, "checkIn": check_in.to_string(),
                "checkOut": check_out.to_string(), "guestCount": guests,
                "guestName": "Ama", "idempotencyKey": Uuid::new_v4(),
            })),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{label}: {body}");
        assert_eq!(body["error"]["details"]["rule"], rule, "{label}: {body}");
    }

    // An unverified account cannot request at all (data-model.md §9.4 rule 4).
    let unverified = unverified_token_for(&f.keys, "g-unv", "unv@example.com", "Unverified");
    let (status, body) = create(
        &f,
        &unverified,
        soon(),
        soon() + Duration::days(2),
        Uuid::new_v4(),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "contact_unverified");
}

#[sqlx::test]
async fn overlap_is_409_with_no_ids_and_a_replay_returns_the_same_booking(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let key = Uuid::new_v4();
    let (status, created) = create(&f, &guest, start, start + Duration::days(2), key).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let reference = created["ref"].as_str().unwrap().to_owned();

    let (status, replayed) = create(&f, &guest, start, start + Duration::days(2), key).await;
    assert_eq!(status, StatusCode::OK, "{replayed}");
    assert_eq!(replayed["ref"], reference.as_str());

    // Same key with different dates is refused, not silently reused.
    let (status, reused) = create(
        &f,
        &guest,
        start + Duration::days(5),
        start + Duration::days(7),
        key,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reused}");
    assert_eq!(reused["error"]["details"]["rule"], "idempotency_key_reused");

    let other = token(&f, "g-other", "other@example.com");
    let (status, conflict) =
        create(&f, &other, start, start + Duration::days(2), Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{conflict}");
    assert_eq!(conflict["error"]["code"], "CALENDAR_CONFLICT");
    assert_eq!(conflict["error"]["details"]["conflicts"], json!([]));
}

#[sqlx::test]
async fn open_request_and_daily_limits_hold(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();

    for index in 0..3 {
        let day = start + Duration::days(index * 5);
        let (status, body) = create(&f, &guest, day, day + Duration::days(2), Uuid::new_v4()).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, body) = create(
        &f,
        &guest,
        start + Duration::days(20),
        start + Duration::days(22),
        Uuid::new_v4(),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "too_many_open_requests");
}

#[sqlx::test]
async fn ten_creates_in_a_day_is_429(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    for index in 0..10 {
        let day = start + Duration::days(index * 3);
        let (status, created) =
            create(&f, &guest, day, day + Duration::days(2), Uuid::new_v4()).await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        let reference = created["ref"].as_str().unwrap();
        let (status, _) = send(
            &f.app,
            Method::POST,
            &format!("/guest/bookings/{reference}/cancel"),
            Some(&guest),
            None,
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let day = start + Duration::days(60);
    let (status, body) = create(&f, &guest, day, day + Duration::days(2), Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
}

#[sqlx::test]
async fn expired_holds_read_as_expired_and_never_block_a_stay(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
        .bind(&reference)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE app.reservations SET hold_expires_at = now() - interval '1 second' WHERE id = $1",
    )
    .bind(id)
    .execute(&f.pool)
    .await
    .unwrap();

    let (status, view) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{reference}"),
        Some(&guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["status"], "expired");
    assert_eq!(view["canCancel"], false);

    // Availability treats the expired hold as free, and a manual reservation now fits.
    let (_, availability) = send(
        &f.app,
        Method::GET,
        &format!(
            "/availability?propertyId={}&from={start}&to={}",
            f.property,
            start + Duration::days(3)
        ),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert!(
        availability["days"]
            .as_array()
            .unwrap()
            .iter()
            .all(|day| day["state"] == "free"),
        "{availability}"
    );

    let (status, manual) = send(
        &f.app,
        Method::POST,
        "/reservations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({
            "listingId": f.listing, "guestName": "Manual", "guestCount": 2,
            "checkIn": start.to_string(), "checkOut": (start + Duration::days(2)).to_string(),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{manual}");

    // The write path swept the hold: system, hold_expired, audited with no actor.
    let (status, cancelled_by, reason): (String, Option<String>, String) = sqlx::query_as(
        "SELECT status::text, cancelled_by::text, cancel_reason FROM app.reservations WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(status, "cancelled");
    assert_eq!(cancelled_by.as_deref(), Some("system"));
    assert_eq!(reason, "hold_expired");
    let actor: Option<Uuid> = sqlx::query_scalar(
        "SELECT actor_user_id FROM app.audit_log WHERE action = 'reservation.expire'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(actor.is_none());
}

#[sqlx::test]
async fn staff_confirm_and_decline_are_conditional_and_guests_cannot_call_them(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
        .bind(&reference)
        .fetch_one(&f.pool)
        .await
        .unwrap();

    // A guest token is not staff, even with the storefront header.
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&guest),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, confirmed) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    assert_eq!(confirmed["status"], "confirmed");
    assert_eq!(confirmed["paymentStatus"], "awaiting_payment");
    assert!(confirmed["confirmedAt"].is_string());

    // Confirming again is an invalid transition.
    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");

    // A decline needs a reason and only applies to tentative rows.
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/decline"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "reason": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn a_passed_hold_loses_to_the_sweep_at_the_boundary(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
        .bind(&reference)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE app.reservations SET hold_expires_at = now() - interval '1 second' WHERE id = $1",
    )
    .bind(id)
    .execute(&f.pool)
    .await
    .unwrap();

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "hold_expired");

    // The staff list reports the hold as expired until a write sweeps it.
    let (status, list) = send(
        &f.app,
        Method::GET,
        "/reservations?requests=true",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["data"], json!([]), "expired holds are not requests");
}

#[sqlx::test]
async fn a_guest_cancels_a_tentative_booking_but_not_a_confirmed_one(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();

    let (status, cancelled) = send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{reference}/cancel"),
        Some(&guest),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["cancelledBy"], "guest");

    let (_, second) = create(
        &f,
        &guest,
        start + Duration::days(10),
        start + Duration::days(12),
        Uuid::new_v4(),
    )
    .await;
    let second_ref = second["ref"].as_str().unwrap().to_owned();
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
        .bind(&second_ref)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{id}/confirm"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{second_ref}/cancel"),
        Some(&guest),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "contact_us_to_cancel");
}

#[sqlx::test]
async fn the_guest_response_never_carries_secrets_or_the_street_address(pool: PgPool) {
    let f = fixture(pool).await;
    sqlx::query("UPDATE app.properties SET wifi_password = 'WIFI-SECRET', door_code = 'DOOR-1234', address_line2 = 'Flat 2' WHERE id = $1")
        .bind(f.property)
        .execute(&f.pool)
        .await
        .unwrap();
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let text = serde_json::to_string(&created).unwrap();
    for forbidden in [
        "WIFI-SECRET",
        "DOOR-1234",
        "wifiPassword",
        "doorCode",
        "parkingInfo",
        "icalImportUrl",
        "icalExportPath",
        "externalUrl",
        "listingId",
        "Flat 2",
    ] {
        assert!(!text.contains(forbidden), "{forbidden} leaked: {text}");
    }
    assert_eq!(created["property"]["address"], Value::Null);
}

#[sqlx::test]
async fn the_guest_profile_and_list_are_scoped(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, first) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let (_, second) = create(
        &f,
        &guest,
        start + Duration::days(10),
        start + Duration::days(12),
        Uuid::new_v4(),
    )
    .await;

    let (status, list) = send(
        &f.app,
        Method::GET,
        "/guest/bookings?scope=all",
        Some(&guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["data"].as_array().unwrap().len(), 2);
    let refs: Vec<&str> = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["ref"].as_str().unwrap())
        .collect();
    assert!(refs.contains(&first["ref"].as_str().unwrap()));
    assert!(refs.contains(&second["ref"].as_str().unwrap()));

    let (status, me) = send(
        &f.app,
        Method::PATCH,
        "/guest/me",
        Some(&guest),
        None,
        Some(json!({ "name": "Ama Updated" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["name"], "Ama Updated");
    assert_eq!(me["openRequests"], 2);

    // The name is audited against the storefront org.
    let actor: Option<Uuid> = sqlx::query_scalar(
        "SELECT actor_user_id FROM app.audit_log WHERE action = 'user.update_name'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(actor.is_some());
}

#[sqlx::test]
async fn booking_notifications_use_only_verified_contacts(pool: PgPool) {
    let f = fixture(pool).await;
    let mut claims = valid_claims("g-ama", "ama@example.com", "Ama");
    claims["phoneNumber"] = json!("+233241234567");
    claims["phoneNumberVerified"] = json!(true);
    let guest = sign_jwt(&f.keys.signing, &eddsa_header(), &claims);

    let start = soon();
    let mut request = body(start, start + Duration::days(2), Uuid::new_v4());
    // The contact phone is a different country and must never receive SMS.
    request["contactPhone"] = json!("+14155550123");
    let (status, created) = send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(&guest),
        None,
        Some(request),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let templates: Vec<String> =
        sqlx::query_scalar("SELECT template FROM app.notification_log ORDER BY template")
            .fetch_all(&f.pool)
            .await
            .unwrap();
    assert!(
        templates.contains(&"booking_requested_guest".to_owned()),
        "{templates:?}"
    );
    assert!(
        templates.contains(&"booking_requested_staff".to_owned()),
        "{templates:?}"
    );
    assert!(
        templates.contains(&"booking_requested_sms".to_owned()),
        "{templates:?}"
    );
    assert!(
        !templates.iter().any(|t| t.contains("booking_confirmed")),
        "{templates:?}"
    );

    // The SMS row names the verified +233 number, never the contact phone.
    let sms_recipient: String = sqlx::query_scalar(
        "SELECT recipient_masked FROM app.notification_log WHERE template = 'booking_requested_sms'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(
        sms_recipient,
        superhost::features::notifications::recipient::mask_phone("+233241234567")
    );

    // No code or body is stored: the error column is empty for every row.
    let with_errors: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.notification_log WHERE error IS NOT NULL")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(with_errors, 0);
}

#[sqlx::test]
async fn website_rows_are_date_locked_and_the_staff_filters_work(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
        .bind(&reference)
        .fetch_one(&f.pool)
        .await
        .unwrap();

    // A website request keeps the dates its guest sent; notes are editable.
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/reservations/{id}"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "checkIn": (start + Duration::days(1)).to_string() })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "website_managed");

    let (status, patched) = send(
        &f.app,
        Method::PATCH,
        &format!("/reservations/{id}"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "notes": "Call before arrival." })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["notes"], "Call before arrival.");
    assert_eq!(patched["source"], "website");
    assert_eq!(patched["bookingRef"], reference.as_str());
    assert!(patched["holdExpiresAt"].is_string());

    let (_, website) = send(
        &f.app,
        Method::GET,
        "/reservations?source=website",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(website["data"].as_array().unwrap().len(), 1);
    let (_, manual) = send(
        &f.app,
        Method::GET,
        "/reservations?source=manual",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(manual["data"].as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn the_dashboard_lists_pending_requests_for_staff_only(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();

    let (status, dashboard) = send(
        &f.app,
        Method::GET,
        "/dashboard",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert_eq!(dashboard["pendingRequests"]["count"], 1);
    assert_eq!(
        dashboard["pendingRequests"]["items"][0]["bookingRef"],
        reference.as_str()
    );
    assert!(dashboard["pendingRequests"]["items"][0]["holdExpiresAt"].is_string());

    let cleaner = insert_user(&f.pool, "b-cleaner", "cleaner@ebaar.example", "Cleaner").await;
    add_member(&f.pool, f.org, cleaner, "cleaner").await;
    let cleaner_token = token(&f, "b-cleaner", "cleaner@ebaar.example");
    let (status, dashboard) = send(
        &f.app,
        Method::GET,
        "/dashboard",
        Some(&cleaner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert_eq!(dashboard["pendingRequests"]["count"], 0);
    assert_eq!(dashboard["pendingRequests"]["items"], json!([]));
}

#[sqlx::test]
async fn a_live_hold_is_an_entry_on_the_staff_calendar(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();

    let (status, availability) = send(
        &f.app,
        Method::GET,
        &format!(
            "/availability?propertyId={}&from={start}&to={}",
            f.property,
            start + Duration::days(3)
        ),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{availability}");
    let entries = availability["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{availability}");
    assert_eq!(entries[0]["source"], "website");
    assert_eq!(entries[0]["bookingRef"], reference.as_str());
    assert!(entries[0]["holdExpiresAt"].is_string());
}

#[sqlx::test]
async fn an_expired_hold_is_past_not_upcoming(pool: PgPool) {
    let f = fixture(pool).await;
    let guest = token(&f, "g-ama", "ama@example.com");
    let start = soon();
    let (_, created) = create(&f, &guest, start, start + Duration::days(2), Uuid::new_v4()).await;
    let reference = created["ref"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE app.reservations SET hold_expires_at = now() - interval '1 second' WHERE booking_ref = $1")
        .bind(&reference)
        .execute(&f.pool)
        .await
        .unwrap();

    for (scope, expected) in [("upcoming", 0), ("past", 1), ("all", 1)] {
        let (status, body) = send(
            &f.app,
            Method::GET,
            &format!("/guest/bookings?scope={scope}"),
            Some(&guest),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"].as_array().unwrap().len(),
            expected,
            "{scope}: {body}"
        );
    }
}

#[sqlx::test]
async fn a_space_books_in_days_and_says_so(pool: PgPool) {
    let f = fixture(pool).await;
    sqlx::query("UPDATE app.properties SET kind = 'space' WHERE id = $1")
        .bind(f.property)
        .execute(&f.pool)
        .await
        .unwrap();
    let guest = token(&f, "g-space", "space@example.com");
    let start = soon();

    let (status, body) = create(&f, &guest, start, start + Duration::days(1), Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("2 to 30 days"),
        "{body}"
    );

    let (status, body) = create(&f, &guest, start, start + Duration::days(3), Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["property"]["kind"], "space");
}

#[sqlx::test]
async fn a_space_can_be_booked_for_one_day_with_start_and_end_times(pool: PgPool) {
    let f = fixture(pool).await;
    sqlx::query(
        "UPDATE app.properties
            SET kind = 'space', space_type = 'pool', min_nights = 1,
                check_in_time = '08:00', check_out_time = '20:00'
          WHERE id = $1",
    )
    .bind(f.property)
    .execute(&f.pool)
    .await
    .unwrap();
    let guest = token(&f, "g-space-day", "spaceday@example.com");
    let day = soon();
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(&guest),
        None,
        Some(json!({
            "propertySlug": SLUG,
            "checkIn": day.to_string(),
            "checkOut": day.to_string(),
            "startTime": "09:00",
            "endTime": "18:00",
            "guestCount": 2,
            "guestName": "Ama Mensah",
            "idempotencyKey": Uuid::new_v4(),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["nights"], 1);
    assert_eq!(body["sameDay"], true);
    assert_eq!(body["startTime"], "09:00");
    assert_eq!(body["endTime"], "18:00");
    assert_eq!(body["checkOut"], (day + Duration::days(1)).to_string());

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(&guest),
        None,
        Some(json!({
            "propertySlug": SLUG,
            "checkIn": day.to_string(),
            "checkOut": day.to_string(),
            "startTime": "07:00",
            "endTime": "18:00",
            "guestCount": 2,
            "guestName": "Ama Mensah",
            "idempotencyKey": Uuid::new_v4(),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "invalid_time");
}
