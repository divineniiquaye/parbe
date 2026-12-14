#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::{Aad, EncryptionKey, SecretMap};
use superhost::features::integrations::ProviderEndpoints;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tower::ServiceExt;
use uuid::Uuid;

const BOOKING_REF: &str = "EB-TEST01";
const BOOKING_REF_2: &str = "EB-TEST02";
const AMOUNT: i64 = 285_000;
const PAYSTACK_KEY: &str = "sk_test_1234567890abcdef";

struct Fixture {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner: String,
    owner_id: Uuid,
    guest: String,
    guest_id: Uuid,
    key: String,
    stand_in: JoinHandle<()>,
}

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x3c; 32])
}

async fn seed_setting(pool: &PgPool, org: Uuid) {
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

async fn seed_booking(pool: &PgPool, org: Uuid, guest_id: Uuid, owner_id: Uuid, reference: &str) {
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Osu Garden Flat', $2, now(), 'Accra', 'Greater Accra', 'Osu',
             '12 Oxford Street', 'GA-123', 4, 2, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(org)
    .bind(format!("osu-{}", reference.to_lowercase()))
    .fetch_one(pool)
    .await
    .unwrap();
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu Garden Flat', 95000, 'GHS', 'active', $3)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(token)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.reservations
             (org_id, property_id, listing_id, source, status, guest_name, guest_email,
              guest_user_id, guest_count, check_in, check_out, total_minor, currency,
              payment_status, booking_ref, created_by)
         VALUES ($1, $2, $3, 'website', 'confirmed', 'Ama Guest', 'guest@ebaar.example',
                 $4, 2, current_date + 10, current_date + 13, $5, 'GHS',
                 'awaiting_payment', $6, $7)",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(guest_id)
    .bind(AMOUNT)
    .bind(reference)
    .bind(owner_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "p-owner", "owner@pay.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let guest = insert_user(&pool, "p-guest", "guest@ebaar.example", "Ama").await;
    seed_setting(&pool, org).await;
    seed_booking(&pool, org, guest, owner, BOOKING_REF).await;
    seed_booking(&pool, org, guest, owner, BOOKING_REF_2).await;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let stand_in = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = vec![0_u8; 16_384];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let line = request.lines().next().unwrap_or_default();
            let body = request.split("\r\n\r\n").nth(1).unwrap_or("{}");
            let payload: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let answer = if line.starts_with("POST /transaction/initialize") {
                let reference = payload["reference"].as_str().unwrap_or("");
                json!({ "status": true, "message": "ok", "data": {
                    "authorization_url": "https://checkout.paystack.com/test",
                    "access_code": "test-access",
                    "reference": reference,
                }})
            } else if line.starts_with("GET /transaction/verify/") {
                let reference = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|path| path.rsplit('/').next())
                    .unwrap_or("");
                // A reference containing `ABAND` stands in for a payer who left the checkout.
                let status = if reference.contains("ABAND") {
                    "abandoned"
                } else {
                    "success"
                };
                json!({ "status": true, "message": "ok", "data": {
                    "id": 42,
                    "reference": reference,
                    "status": status,
                    "amount": AMOUNT,
                    "currency": "GHS",
                    "fees": 390,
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

    let endpoints = ProviderEndpoints {
        plunk: base.clone(),
        appstract_sms: base.clone(),
        onesignal: base.clone(),
        paystack: base,
    };
    let app = app(state_with_db(pool.clone(), &keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(endpoints)
        .with_app_env("test"));
    Fixture {
        app,
        pool,
        org,
        owner: token_for(&keys, "p-owner", "owner@pay.test", "Owen"),
        owner_id: owner,
        guest: token_for(&keys, "p-guest", "guest@ebaar.example", "Ama"),
        guest_id: guest,
        key: PAYSTACK_KEY.to_owned(),
        stand_in,
    }
}

#[sqlx::test]
async fn a_confirmed_booking_waits_for_payment_then_pays_and_checks_in(pool: PgPool) {
    let f = fixture(pool).await;

    let (status, read) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{BOOKING_REF}"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["payment"]["status"], "awaiting_payment");
    assert_eq!(read["payment"]["required"], true);
    assert_eq!(read["payment"]["provider"], "paystack");

    // Unpaid check-in is refused.
    let reservation_id: Uuid =
        sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = $1")
            .bind(BOOKING_REF)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{reservation_id}/check-in"),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "payment_required");

    // Start and verify the Paystack checkout.
    let (status, start) = send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{BOOKING_REF}/pay"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{start}");
    assert_eq!(
        start["authorizationUrl"],
        "https://checkout.paystack.com/test"
    );
    let reference = start["reference"].as_str().unwrap().to_owned();
    assert!(reference.starts_with("PAY-EB-TEST01-"));
    let mode: String =
        sqlx::query_scalar("SELECT mode FROM app.payment_attempts WHERE reference = $1")
            .bind(&reference)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(
        mode, "test",
        "the attempt belongs to the mode that created it"
    );

    let (status, paid) = send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{BOOKING_REF}/pay/verify"),
        Some(&f.guest),
        None,
        Some(json!({ "reference": reference })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{paid}");
    assert_eq!(paid["paid"], true);

    let (status, after) = send(
        &f.app,
        Method::GET,
        &format!("/guest/bookings/{BOOKING_REF}"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after["payment"]["status"], "paid");
    assert_eq!(after["payment"]["required"], false);

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{reservation_id}/check-in"),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "checked_in");
    f.stand_in.abort();
}

#[sqlx::test]
async fn the_webhook_is_signed_and_idempotent(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, start) = send(
        &f.app,
        Method::POST,
        &format!("/guest/bookings/{BOOKING_REF_2}/pay"),
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{start}");
    let reference = start["reference"].as_str().unwrap().to_owned();

    let payload = json!({
        "event": "charge.success",
        "data": {
            "id": 99,
            "reference": reference,
            "amount": AMOUNT,
            "currency": "GHS",
            "status": "success"
        }
    });
    let raw = serde_json::to_vec(&payload).unwrap();
    let signature = superhost_connectors::paystack::webhook_signature(f.key.as_bytes(), &raw);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", &signature)
        .body(Body::from(raw.clone()))
        .unwrap();
    let response = f.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let paid: String = sqlx::query_scalar(
        "SELECT payment_status::text FROM app.reservations WHERE booking_ref = $1",
    )
    .bind(BOOKING_REF_2)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(paid, "paid");

    // A second delivery is acknowledged and changes nothing.
    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", &signature)
        .body(Body::from(raw.clone()))
        .unwrap();
    let response = f.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", "bad")
        .body(Body::from(raw))
        .unwrap();
    let response = f.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    f.stand_in.abort();
}

#[sqlx::test]
async fn a_payment_needs_a_live_paystack_setting(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "p-owner-2", "owner2@pay.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let guest = insert_user(&pool, "p-guest-2", "guest2@ebaar.example", "Ama").await;
    seed_booking(&pool, org, guest, owner, BOOKING_REF).await;
    let app = app(state_with_db(pool, &keys).with_app_env("test"));
    let guest_token = token_for(&keys, "p-guest-2", "guest2@ebaar.example", "Ama");
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/guest/bookings/{BOOKING_REF}/pay"),
        Some(&guest_token),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

async fn post_webhook(app: &Router, key: &str, payload: &Value) -> (StatusCode, Value) {
    let raw = serde_json::to_vec(payload).unwrap();
    let signature = superhost_connectors::paystack::webhook_signature(key.as_bytes(), &raw);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", &signature)
        .body(Body::from(raw))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    (status, json_body(response).await)
}

#[sqlx::test]
async fn a_verify_that_reports_abandoned_marks_the_attempt_abandoned(pool: PgPool) {
    let f = fixture(pool).await;
    seed_booking(&f.pool, f.org, f.guest_id, f.owner_id, "EB-ABAND1").await;

    let (status, start) = send(
        &f.app,
        Method::POST,
        "/guest/bookings/EB-ABAND1/pay",
        Some(&f.guest),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{start}");
    let reference = start["reference"].as_str().unwrap().to_owned();
    assert!(reference.contains("ABAND"), "{reference}");

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings/EB-ABAND1/pay/verify",
        Some(&f.guest),
        None,
        Some(json!({ "reference": reference })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "payment_failed");

    let attempt: String =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts WHERE reference = $1")
            .bind(&reference)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(
        attempt, "abandoned",
        "Paystack's 'abandoned' is not a failure"
    );
    let payment: String = sqlx::query_scalar(
        "SELECT payment_status::text FROM app.reservations WHERE booking_ref = $1",
    )
    .bind("EB-ABAND1")
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(payment, "awaiting_payment");
    f.stand_in.abort();
}

#[sqlx::test]
async fn a_late_success_settles_an_abandoned_attempt(pool: PgPool) {
    let f = fixture(pool).await;
    seed_booking(&f.pool, f.org, f.guest_id, f.owner_id, "EB-7XK2P1").await;
    let reservation_id: Uuid =
        sqlx::query_scalar("SELECT id FROM app.reservations WHERE booking_ref = 'EB-7XK2P1'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    let reference = "PAY-EB-7XK2P1-LATE00000001";
    sqlx::query(
        "INSERT INTO app.payment_attempts
             (org_id, reservation_id, reference, mode, amount_minor, currency, status, paid_at)
         VALUES ($1, $2, $3, 'test', $4, 'GHS', 'abandoned', NULL)",
    )
    .bind(f.org)
    .bind(reservation_id)
    .bind(reference)
    .bind(AMOUNT)
    .execute(&f.pool)
    .await
    .unwrap();

    let payload = json!({
        "event": "charge.success",
        "data": {
            "id": 108,
            "reference": reference,
            "amount": AMOUNT,
            "currency": "GHS",
            "status": "success"
        }
    });
    let (status, body) = post_webhook(&f.app, &f.key, &payload).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let paid: String =
        sqlx::query_scalar("SELECT payment_status::text FROM app.reservations WHERE id = $1")
            .bind(reservation_id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(paid, "paid");
    let attempt: String =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts WHERE reference = $1")
            .bind(reference)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(attempt, "paid");
    f.stand_in.abort();
}
