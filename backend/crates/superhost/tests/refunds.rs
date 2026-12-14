// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::{Aad, EncryptionKey, SecretMap};
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::payments::jobs::{AbandonJob, RefundReconcileJob};
use superhost::jobs::{Job, JobContext};
use superhost::state::AppState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tower::ServiceExt;
use uuid::Uuid;

const PAYSTACK_KEY: &str = "sk_test_ge11refunds0001";
const BOOKING_REF: &str = "EB-QP4M2X";
const REFERENCE: &str = "PAY-GE11-0001";
const TRANSACTION_ID: i64 = 4_099_260_501;
const AMOUNT: i64 = 285_000;

// ---------------------------------------------------------------------------------------------
// A stand-in Paystack: scripted `GET /refund/{id}` answers and paged `GET /refund` lists.
// ---------------------------------------------------------------------------------------------

struct StandIn {
    base: String,
    state: Arc<Mutex<StandInState>>,
    handle: JoinHandle<()>,
}

#[derive(Default)]
struct StandInState {
    refunds: HashMap<i64, (u16, Value)>,
    pages: HashMap<u32, Vec<Value>>,
    requests: Vec<String>,
}

impl StandIn {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(StandInState::default()));
        let shared = Arc::clone(&state);
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let request = read_request(&mut stream).await;
                let line = request.lines().next().unwrap_or_default().to_owned();
                let method = line
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let path = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned();
                let (code, answer) = {
                    let mut state = shared.lock().unwrap();
                    state.requests.push(line);
                    if method != "GET" {
                        ("404 Not Found", not_found())
                    } else if let Some(rest) = path.strip_prefix("/refund/") {
                        let id = rest
                            .split('?')
                            .next()
                            .and_then(|raw| raw.parse::<i64>().ok())
                            .unwrap_or(0);
                        match state.refunds.get(&id) {
                            Some((status, data)) => (
                                status_line(*status),
                                json!({ "status": true, "message": "ok", "data": data }),
                            ),
                            None => ("404 Not Found", not_found()),
                        }
                    } else if path.starts_with("/refund?") {
                        let page = query_param(&path, "page")
                            .and_then(|raw| raw.parse::<u32>().ok())
                            .unwrap_or(1);
                        let records = state.pages.get(&page).cloned().unwrap_or_default();
                        (
                            "200 OK",
                            json!({ "status": true, "message": "ok", "data": records }),
                        )
                    } else {
                        ("404 Not Found", not_found())
                    }
                };
                let text = answer.to_string();
                let response = format!(
                    "HTTP/1.1 {code}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                    text.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        Self {
            base,
            state,
            handle,
        }
    }

    fn set_refund(&self, id: i64, record: Value) {
        self.state.lock().unwrap().refunds.insert(id, (200, record));
    }

    fn set_refund_status(&self, id: i64, http: u16) {
        self.state
            .lock()
            .unwrap()
            .refunds
            .insert(id, (http, not_found()));
    }

    fn set_page(&self, page: u32, records: Vec<Value>) {
        self.state.lock().unwrap().pages.insert(page, records);
    }

    fn requests(&self) -> Vec<String> {
        self.state.lock().unwrap().requests.clone()
    }
}

fn not_found() -> Value {
    json!({ "status": false, "message": "Refund not found" })
}

fn status_line(code: u16) -> &'static str {
    match code {
        200 => "200 OK",
        404 => "404 Not Found",
        _ => "500 Internal Server Error",
    }
}

fn query_param(path: &str, key: &str) -> Option<String> {
    let query = path.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| value.to_owned())
    })
}

async fn read_request(stream: &mut tokio::net::TcpStream) -> String {
    let mut received = Vec::new();
    let mut chunk = [0u8; 1024];
    while let Ok(read) = stream.read(&mut chunk).await {
        if read == 0 {
            break;
        }
        received.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&received).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let declared = text
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(str::to_owned)
                })
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if received.len() >= end + 4 + declared {
                break;
            }
        }
    }
    String::from_utf8_lossy(&received).into_owned()
}

// ---------------------------------------------------------------------------------------------
// Fixture: a storefront with a paid website stay, an attempt and an active Paystack setting.
// ---------------------------------------------------------------------------------------------

struct Fixture {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner: String,
    support: String,
    cleaner: String,
    maintenance: String,
    reservation_id: Uuid,
    attempt_id: Uuid,
    stand_in: StandIn,
}

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

async fn seed_provider(pool: &PgPool, org: Uuid) {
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

async fn seed_paid_stay(
    pool: &PgPool,
    org: Uuid,
    guest_id: Uuid,
    owner_id: Uuid,
    booking_ref: &str,
) -> Uuid {
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Osu Garden Flat', $2, now(), 'Accra', 'Greater Accra', 'Osu',
             '12 Oxford Street', 'GA-123', 4, 2, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(org)
    .bind(format!("osu-{}", booking_ref.to_lowercase()))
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
    sqlx::query_scalar(
        "INSERT INTO app.reservations
             (org_id, property_id, listing_id, source, status, guest_name, guest_email,
              guest_user_id, guest_count, check_in, check_out, total_minor, currency,
              payment_status, payment_amount_minor, payment_currency, payment_reference, paid_at,
              booking_ref, created_by)
         VALUES ($1, $2, $3, 'website', 'confirmed', 'Ama Guest', 'guest@ge11.example',
                 $4, 2, current_date + 10, current_date + 13, $5, 'GHS',
                 'paid', $5, 'GHS', $6, now(), $6, $7)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(guest_id)
    .bind(AMOUNT)
    .bind(booking_ref)
    .bind(owner_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn seed_attempt(
    pool: &PgPool,
    org: Uuid,
    reservation_id: Uuid,
    reference: &str,
    status: &str,
    transaction_id: Option<i64>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_attempts
             (org_id, reservation_id, reference, mode, amount_minor, currency, status,
              provider_transaction_id, paid_at)
         VALUES ($1, $2, $3, 'test', $4, 'GHS', $5, $6,
                 CASE WHEN $5 = 'paid' THEN now() ELSE NULL END)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation_id)
    .bind(reference)
    .bind(AMOUNT)
    .bind(status)
    .bind(transaction_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn seed_refund(
    pool: &PgPool,
    org: Uuid,
    reservation_id: Uuid,
    attempt_id: Uuid,
    provider_refund_id: i64,
    amount_minor: i64,
    status: &str,
    minutes_old: i32,
    checked_minutes_ago: Option<i32>,
) {
    sqlx::query(
        "INSERT INTO app.payment_refunds
             (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
              status, created_at, processed_at, last_checked_at)
         VALUES ($1, $2, $3, $4, $5, 'GHS', $6,
                 now() - make_interval(mins => $7), NULL,
                 CASE WHEN $8::int IS NULL THEN NULL ELSE now() - make_interval(mins => $8) END)",
    )
    .bind(org)
    .bind(reservation_id)
    .bind(attempt_id)
    .bind(provider_refund_id)
    .bind(amount_minor)
    .bind(status)
    .bind(minutes_old)
    .bind(checked_minutes_ago)
    .execute(pool)
    .await
    .unwrap();
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "p-owner", "owner@ge11.example", "Owen").await;
    let support = insert_user(&pool, "p-support", "support@ge11.example", "Sara").await;
    let cleaner = insert_user(&pool, "p-cleaner", "cleaner@ge11.example", "Cleo").await;
    let maintenance = insert_user(&pool, "p-maint", "maint@ge11.example", "Mo").await;
    let guest = insert_user(&pool, "p-guest", "guest@ge11.example", "Ama").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    add_member(&pool, org, support, "support").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    add_member(&pool, org, maintenance, "maintenance").await;
    let reservation_id = seed_paid_stay(&pool, org, guest, owner, BOOKING_REF).await;
    let attempt_id = seed_attempt(
        &pool,
        org,
        reservation_id,
        REFERENCE,
        "paid",
        Some(TRANSACTION_ID),
    )
    .await;
    seed_provider(&pool, org).await;

    let stand_in = StandIn::start().await;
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
        owner: token_for(&keys, "p-owner", "owner@ge11.example", "Owen"),
        support: token_for(&keys, "p-support", "support@ge11.example", "Sara"),
        cleaner: token_for(&keys, "p-cleaner", "cleaner@ge11.example", "Cleo"),
        maintenance: token_for(&keys, "p-maint", "maint@ge11.example", "Mo"),
        reservation_id,
        attempt_id,
        stand_in,
    }
}

async fn post_webhook(f: &Fixture, payload: &Value) -> (StatusCode, Value) {
    let raw = serde_json::to_vec(payload).unwrap();
    let signature =
        superhost_connectors::paystack::webhook_signature(PAYSTACK_KEY.as_bytes(), &raw);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", &signature)
        .body(Body::from(raw))
        .unwrap();
    let response = f.app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    (status, json_body(response).await)
}

async fn event_status(pool: &PgPool, event_id: &str) -> String {
    sqlx::query_scalar(
        "SELECT status FROM app.provider_events
          WHERE provider = 'paystack' AND provider_event_id = $1",
    )
    .bind(event_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn refund_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.payment_refunds")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn refund_record(id: i64, transaction: Value, amount: impl Into<Value>, status: &str) -> Value {
    json!({
        "id": id,
        "transaction": transaction,
        "amount": amount.into(),
        "currency": "GHS",
        "status": status
    })
}

// ---------------------------------------------------------------------------------------------
// The read-only route: roles, org scope, shape, and no refund-creation route (`api.md` §29).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn reading_payments_is_role_gated_org_scoped_and_read_only(pool: PgPool) {
    let f = fixture(pool).await;

    // Cleaner and maintenance are not payment readers.
    for token in [&f.cleaner, &f.maintenance] {
        let (status, body) = send(
            &f.app,
            Method::GET,
            &format!("/reservations/{}/payments", f.reservation_id),
            Some(token),
            Some(f.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    }

    // Support may read it, as may owner/admin/manager.
    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}/payments", f.reservation_id),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["paidMinor"], AMOUNT);
    assert_eq!(body["refundedMinor"], 0);
    assert_eq!(body["currency"], "GHS");
    assert_eq!(body["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(body["attempts"][0]["reference"], REFERENCE);
    assert_eq!(body["attempts"][0]["status"], "paid");
    assert_eq!(body["attempts"][0]["mode"], "test");
    assert!(body["refunds"].as_array().unwrap().is_empty());
    let rendered = body.to_string().to_ascii_lowercase();
    for forbidden in ["card", "customer", "note", "email"] {
        assert!(
            !rendered.contains(forbidden),
            "the payments view exposes {forbidden}: {body}"
        );
    }

    // Another org's reservation through the storefront header is not found.
    let other_owner = insert_user(&f.pool, "p-other-owner", "other@ge11.example", "Otto").await;
    let other_org = insert_other_org(&f.pool, other_owner, "Other Org").await;
    let other_guest = insert_user(&f.pool, "p-other-guest", "og@ge11.example", "Ola").await;
    let other_stay =
        seed_paid_stay(&f.pool, other_org, other_guest, other_owner, "EB-7Z3N4W").await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{other_stay}/payments"),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    // There is no route that creates a refund, and the payments route only reads.
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/refunds", f.reservation_id),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "amountMinor": 1000 })),
    )
    .await;
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
        "{status}"
    );
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/payments", f.reservation_id),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    f.stand_in.handle.abort();
}

// ---------------------------------------------------------------------------------------------
// The refund webhook (`providers.md` §10): signature, event claim and the match rule.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_refund_webhook_with_a_bad_signature_is_401_and_stores_nothing(pool: PgPool) {
    let f = fixture(pool).await;
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9001, "transaction_reference": REFERENCE, "amount": "5000", "currency": "GHS" }
    });
    let raw = serde_json::to_vec(&payload).unwrap();
    let request = Request::builder()
        .method(Method::POST)
        .uri("/public/webhooks/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", "bad")
        .body(Body::from(raw))
        .unwrap();
    let response = f.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refund_count(&f.pool).await, 0);
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM app.provider_events")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(events, 0);
    assert!(
        f.stand_in.requests().is_empty(),
        "nothing is asked of Paystack"
    );
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_refund_webhook_without_a_transaction_reference_is_ignored(pool: PgPool) {
    let f = fixture(pool).await;
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9002, "amount": "5000", "currency": "GHS", "status": "processed" }
    });

    let (status, body) = post_webhook(&f, &payload).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(refund_count(&f.pool).await, 0);
    assert_eq!(
        event_status(&f.pool, "refund:refund.processed:9002").await,
        "ignored"
    );
    assert!(
        f.stand_in.requests().is_empty(),
        "no lookup without a reference"
    );
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_refund_webhook_for_no_paid_attempt_is_ignored(pool: PgPool) {
    let f = fixture(pool).await;
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9003, "transaction_reference": "PAY-NOT-MINE", "amount": 5000, "currency": "GHS" }
    });

    let (status, body) = post_webhook(&f, &payload).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(refund_count(&f.pool).await, 0);
    assert_eq!(
        event_status(&f.pool, "refund:refund.processed:9003").await,
        "ignored"
    );
    assert!(f.stand_in.requests().is_empty());
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_refund_webhook_for_another_paystack_mode_is_ignored(pool: PgPool) {
    let f = fixture(pool).await;
    let live_reference = "PAY-GE11-LIVE";
    seed_attempt(
        &f.pool,
        f.org,
        f.reservation_id,
        live_reference,
        "paid",
        Some(7_000_000_001),
    )
    .await;
    sqlx::query("UPDATE app.payment_attempts SET mode = 'live' WHERE reference = $1")
        .bind(live_reference)
        .execute(&f.pool)
        .await
        .unwrap();
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9004, "transaction_reference": live_reference, "amount": 5000, "currency": "GHS" }
    });

    let (status, body) = post_webhook(&f, &payload).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(refund_count(&f.pool).await, 0);
    assert_eq!(
        event_status(&f.pool, "refund:refund.processed:9004").await,
        "ignored"
    );
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_fetched_refund_for_another_transaction_is_not_stored(pool: PgPool) {
    let f = fixture(pool).await;
    f.stand_in.set_refund(
        9101,
        refund_record(
            9101,
            json!({ "id": 1, "reference": "PAY-OTHER-TRANSACTION" }),
            50_000,
            "processed",
        ),
    );
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9101, "transaction_reference": REFERENCE, "amount": 50000, "currency": "GHS" }
    });

    let (status, body) = post_webhook(&f, &payload).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        refund_count(&f.pool).await,
        0,
        "a foreign refund is never stored"
    );
    assert_eq!(
        event_status(&f.pool, "refund:refund.processed:9101").await,
        "ignored"
    );
    let payment: String =
        sqlx::query_scalar("SELECT payment_status::text FROM app.reservations WHERE id = $1")
            .bind(f.reservation_id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(payment, "paid");
    f.stand_in.handle.abort();
}

// ---------------------------------------------------------------------------------------------
// The paged fallback and the upsert (`data-model.md` §10.6 rules 2–3).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_paged_list_stores_only_the_matching_refunds(pool: PgPool) {
    let f = fixture(pool).await;
    // A numeric-string amount in the payload is used only for the fallback event key.
    let payload = json!({
        "event": "refund.pending",
        "data": {
            "transaction_reference": REFERENCE,
            "amount": "120000",
            "currency": "GHS",
            "status": "pending"
        }
    });
    f.stand_in.set_page(
        1,
        vec![
            refund_record(
                9201,
                json!({ "id": 1, "reference": "PAY-OTHER-TRANSACTION" }),
                30_000,
                "processed",
            ),
            refund_record(9202, json!({ "reference": REFERENCE }), "120000", "pending"),
            refund_record(9203, json!(TRANSACTION_ID), 45_000, "processed"),
        ],
    );
    f.stand_in.set_page(2, vec![]);

    let (status, body) = post_webhook(&f, &payload).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        event_status(&f.pool, "refund:refund.pending:PAY-GE11-0001:120000").await,
        "processed"
    );
    assert_eq!(
        refund_count(&f.pool).await,
        2,
        "only the two matching refunds"
    );

    let rows: Vec<(i64, i64, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT provider_refund_id, amount_minor, status, attempt_id
           FROM app.payment_refunds ORDER BY provider_refund_id",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, 9202);
    assert_eq!(rows[0].1, 120_000);
    assert_eq!(rows[0].2, "pending");
    assert_eq!(rows[0].3, Some(f.attempt_id));
    assert_eq!(rows[1].0, 9203);
    assert_eq!(rows[1].1, 45_000);

    // The match is tied to the reservation and the attempt, never to the payload alone.
    let reservation: Uuid = sqlx::query_scalar(
        "SELECT reservation_id FROM app.payment_refunds WHERE provider_refund_id = 9202",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(reservation, f.reservation_id);

    // Pages were followed from the attempt's creation instant until an empty page.
    let requests = f.stand_in.requests();
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert!(requests[0].contains("page=1"), "{requests:?}");
    assert!(requests[0].contains("from="), "{requests:?}");
    assert!(requests[0].contains("perPage=100"), "{requests:?}");
    assert!(requests[1].contains("page=2"), "{requests:?}");

    // Two `refund.record` rows, actor null (system).
    let recorded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log
          WHERE action = 'refund.record' AND actor_user_id IS NULL",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(recorded, 2);

    // Partial refunds keep the booking paid.
    let payment: String =
        sqlx::query_scalar("SELECT payment_status::text FROM app.reservations WHERE id = $1")
            .bind(f.reservation_id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(payment, "paid");
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn a_duplicate_delivery_of_the_same_event_and_refund_changes_nothing(pool: PgPool) {
    let f = fixture(pool).await;
    f.stand_in.set_refund(
        9301,
        refund_record(
            9301,
            json!({ "reference": REFERENCE }),
            100_000,
            "processed",
        ),
    );
    let payload = json!({
        "event": "refund.processed",
        "data": { "id": 9301, "transaction_reference": REFERENCE, "amount": 100000, "currency": "GHS" }
    });

    let (first, body) = post_webhook(&f, &payload).await;
    assert_eq!(first, StatusCode::OK, "{body}");
    assert_eq!(refund_count(&f.pool).await, 1);
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM app.provider_events")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(events, 1);

    let (second, body) = post_webhook(&f, &payload).await;
    assert_eq!(second, StatusCode::OK, "{body}");
    assert_eq!(refund_count(&f.pool).await, 1);
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM app.provider_events")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(events, 1, "the same event is claimed once");
    assert_eq!(audit_count(&f.pool, "refund.record").await, 1);
    assert_eq!(audit_count(&f.pool, "refund.update").await, 0);
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn refund_processed_after_pending_moves_the_row_to_processed_and_refunds_a_full_payment(
    pool: PgPool,
) {
    let f = fixture(pool).await;
    f.stand_in.set_refund(
        9401,
        refund_record(9401, json!({ "reference": REFERENCE }), AMOUNT, "pending"),
    );
    let pending = json!({
        "event": "refund.pending",
        "data": { "id": 9401, "transaction_reference": REFERENCE, "amount": AMOUNT, "currency": "GHS" }
    });
    let (status, body) = post_webhook(&f, &pending).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (state, processed_at): (String, Option<time::OffsetDateTime>) = sqlx::query_as(
        "SELECT status, processed_at FROM app.payment_refunds WHERE provider_refund_id = 9401",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(state, "pending");
    assert_eq!(processed_at, None);

    // A later state of the same refund is a different event key and is processed.
    f.stand_in.set_refund(
        9401,
        refund_record(9401, json!({ "reference": REFERENCE }), AMOUNT, "processed"),
    );
    let processed = json!({
        "event": "refund.processed",
        "data": { "id": 9401, "transaction_reference": REFERENCE, "amount": AMOUNT, "currency": "GHS" }
    });
    let (status, body) = post_webhook(&f, &processed).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (state, processed_at): (String, Option<time::OffsetDateTime>) = sqlx::query_as(
        "SELECT status, processed_at FROM app.payment_refunds WHERE provider_refund_id = 9401",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(state, "processed");
    assert!(
        processed_at.is_some(),
        "the first processed instant is kept"
    );

    // Processed refunds equal the paid amount, so the booking is refunded.
    let (payment, amount): (String, Option<i64>) = sqlx::query_as(
        "SELECT payment_status::text, payment_amount_minor FROM app.reservations WHERE id = $1",
    )
    .bind(f.reservation_id)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(payment, "refunded");
    assert_eq!(amount, Some(AMOUNT));

    // The staff reservation view reports the processed sum.
    let (status, view) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}", f.reservation_id),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["refundedMinor"], AMOUNT);

    // One record, one refund-status update and the reservation transition, all system writes.
    let updates: Vec<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT entity_type, actor_user_id FROM app.audit_log WHERE action = 'refund.update'",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(updates.len(), 2, "{updates:?}");
    assert!(updates.iter().all(|(_, actor)| actor.is_none()));
    assert!(updates.iter().any(|(entity, _)| entity == "refund"));
    assert!(updates.iter().any(|(entity, _)| entity == "reservation"));

    let (status, payments) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}/payments", f.reservation_id),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{payments}");
    assert_eq!(payments["refundedMinor"], AMOUNT);
    assert_eq!(payments["refunds"][0]["status"], "processed");
    assert!(payments["refunds"][0]["processedAt"].is_string());
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn partial_refunds_keep_paid_until_the_processed_sum_reaches_the_paid_amount(pool: PgPool) {
    let f = fixture(pool).await;
    f.stand_in.set_refund(
        9501,
        refund_record(9501, json!({ "reference": REFERENCE }), 90_000, "processed"),
    );
    let first = json!({
        "event": "refund.processed",
        "data": { "id": 9501, "transaction_reference": REFERENCE, "amount": 90000, "currency": "GHS" }
    });
    let (status, body) = post_webhook(&f, &first).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // One partial refund keeps the booking paid and still reports its processed sum.
    let (status, view) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}", f.reservation_id),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["refundedMinor"], 90_000);
    assert_eq!(view["paymentStatus"], "paid");

    f.stand_in.set_refund(
        9502,
        refund_record(
            9502,
            json!({ "reference": REFERENCE }),
            195_000,
            "processed",
        ),
    );
    let second = json!({
        "event": "refund.processed",
        "data": { "id": 9502, "transaction_reference": REFERENCE, "amount": 195000, "currency": "GHS" }
    });
    let (status, body) = post_webhook(&f, &second).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, view) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}", f.reservation_id),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["refundedMinor"], AMOUNT);
    assert_eq!(view["paymentStatus"], "refunded");
    f.stand_in.handle.abort();
}

// ---------------------------------------------------------------------------------------------
// `payments.abandon` (`data-model.md` §10.6 rule 1).
// ---------------------------------------------------------------------------------------------

async fn run_job<J: Job>(job: &J, state: &AppState, pool: &PgPool) -> u32 {
    let context = JobContext {
        state,
        pool,
        started_at: time::OffsetDateTime::now_utc(),
    };
    job.run(context, Instant::now() + Duration::from_secs(10))
        .await
        .expect("the job succeeds")
}

#[sqlx::test]
async fn payments_abandon_marks_only_stale_open_checkouts_and_audits_the_count(pool: PgPool) {
    let f = fixture(pool).await;
    let stale = seed_attempt(
        &f.pool,
        f.org,
        f.reservation_id,
        "PAY-GE11-STALE",
        "initialized",
        None,
    )
    .await;
    sqlx::query(
        "UPDATE app.payment_attempts SET created_at = now() - interval '90 minutes' WHERE id = $1",
    )
    .bind(stale)
    .execute(&f.pool)
    .await
    .unwrap();
    let fresh = seed_attempt(
        &f.pool,
        f.org,
        f.reservation_id,
        "PAY-GE11-FRESH",
        "initialized",
        None,
    )
    .await;
    let old_paid = seed_attempt(
        &f.pool,
        f.org,
        f.reservation_id,
        "PAY-GE11-OLDPAID",
        "paid",
        Some(5),
    )
    .await;
    sqlx::query(
        "UPDATE app.payment_attempts SET created_at = now() - interval '3 hours' WHERE id = $1",
    )
    .bind(old_paid)
    .execute(&f.pool)
    .await
    .unwrap();

    let state = app_state(&f.pool, &f.stand_in.base);
    let processed = run_job(&AbandonJob, &state, &f.pool).await;

    assert_eq!(processed, 1);
    let stale_status: String =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts WHERE id = $1")
            .bind(stale)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(stale_status, "abandoned");
    let fresh_status: String =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts WHERE id = $1")
            .bind(fresh)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(
        fresh_status, "initialized",
        "only an hour-old checkout is abandoned"
    );
    let paid_status: String =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts WHERE id = $1")
            .bind(old_paid)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(paid_status, "paid", "a paid attempt is never touched");

    let audits: Vec<(Option<Uuid>, Value)> = sqlx::query_as(
        "SELECT actor_user_id, changes FROM app.audit_log
          WHERE action = 'payment_attempt.abandon' ORDER BY id",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 1);
    assert!(audits[0].0.is_none(), "a system write");
    assert_eq!(audits[0].1["after"]["count"], 1);

    // The sweep is idempotent and still writes one row per run with the count.
    let processed = run_job(&AbandonJob, &state, &f.pool).await;
    assert_eq!(processed, 0);
    assert_eq!(audit_count(&f.pool, "payment_attempt.abandon").await, 2);
    f.stand_in.handle.abort();
}

// ---------------------------------------------------------------------------------------------
// `payments.refund_reconcile` (`data-model.md` §10.6 rule 6).
// ---------------------------------------------------------------------------------------------

fn app_state(pool: &PgPool, base: &str) -> AppState {
    let keys = TestKeys::new();
    let endpoints = ProviderEndpoints {
        plunk: base.to_owned(),
        appstract_sms: base.to_owned(),
        onesignal: base.to_owned(),
        paystack: base.to_owned(),
    };
    state_with_db(pool.clone(), &keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(endpoints)
        .with_app_env("test")
}

#[sqlx::test]
async fn refund_reconcile_checks_at_most_ten_due_rows_and_respects_the_gates(pool: PgPool) {
    let f = fixture(pool).await;
    for id in 9601_i64..=9612 {
        seed_refund(
            &f.pool,
            f.org,
            f.reservation_id,
            f.attempt_id,
            id,
            100,
            "pending",
            20,
            None,
        )
        .await;
        f.stand_in.set_refund(
            id,
            refund_record(id, json!({ "reference": REFERENCE }), 100, "pending"),
        );
    }
    // Not due: younger than 10 minutes, or checked inside the last 30 minutes.
    seed_refund(
        &f.pool,
        f.org,
        f.reservation_id,
        f.attempt_id,
        9701,
        100,
        "pending",
        5,
        None,
    )
    .await;
    seed_refund(
        &f.pool,
        f.org,
        f.reservation_id,
        f.attempt_id,
        9702,
        100,
        "pending",
        20,
        Some(10),
    )
    .await;

    let state = app_state(&f.pool, &f.stand_in.base);
    let processed = run_job(&RefundReconcileJob, &state, &f.pool).await;

    assert_eq!(processed, 10, "the batch is capped at ten");
    let checked: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.payment_refunds
          WHERE status = 'pending' AND provider_refund_id BETWEEN 9601 AND 9612
            AND last_checked_at IS NOT NULL",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(checked, 10);
    let untouched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.payment_refunds
          WHERE provider_refund_id BETWEEN 9601 AND 9612 AND last_checked_at IS NULL",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(untouched, 2);
    let young_untouched: bool = sqlx::query_scalar(
        "SELECT last_checked_at IS NULL FROM app.payment_refunds WHERE provider_refund_id = 9701",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(
        young_untouched,
        "a pending refund younger than ten minutes waits"
    );
    let recent_kept: bool = sqlx::query_scalar(
        "SELECT status = 'pending' AND last_checked_at < now() - interval '5 minutes'
           FROM app.payment_refunds WHERE provider_refund_id = 9702",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(recent_kept, "a row checked inside thirty minutes waits");
    f.stand_in.handle.abort();
}

#[sqlx::test]
async fn refund_reconcile_is_ok_with_zero_changes_when_paystack_is_not_configured(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "p-owner", "owner@ge11.example", "Owen").await;
    let guest = insert_user(&pool, "p-guest", "guest@ge11.example", "Ama").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let reservation_id = seed_paid_stay(&pool, org, guest, owner, BOOKING_REF).await;
    let attempt_id = seed_attempt(
        &pool,
        org,
        reservation_id,
        REFERENCE,
        "paid",
        Some(TRANSACTION_ID),
    )
    .await;
    seed_refund(
        &pool,
        org,
        reservation_id,
        attempt_id,
        9801,
        100,
        "pending",
        20,
        None,
    )
    .await;
    let stand_in = StandIn::start().await;
    let state = state_with_db(pool.clone(), &keys)
        .with_provider_endpoints(ProviderEndpoints {
            plunk: stand_in.base.clone(),
            appstract_sms: stand_in.base.clone(),
            onesignal: stand_in.base.clone(),
            paystack: stand_in.base.clone(),
        })
        .with_app_env("test");

    let processed = run_job(&RefundReconcileJob, &state, &pool).await;

    assert_eq!(processed, 0);
    let (status, checked): (String, Option<time::OffsetDateTime>) = sqlx::query_as(
        "SELECT status, last_checked_at FROM app.payment_refunds WHERE provider_refund_id = 9801",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status, "pending");
    assert_eq!(checked, None);
    assert!(stand_in.requests().is_empty());
    stand_in.handle.abort();
}

#[sqlx::test]
async fn refund_reconcile_survives_a_404_and_a_mismatch_and_checks_the_rest(pool: PgPool) {
    let f = fixture(pool).await;
    for id in [9901_i64, 9902, 9903] {
        seed_refund(
            &f.pool,
            f.org,
            f.reservation_id,
            f.attempt_id,
            id,
            100,
            "pending",
            20,
            None,
        )
        .await;
    }
    f.stand_in.set_refund_status(9901, 404);
    f.stand_in.set_refund(
        9902,
        refund_record(
            9902,
            json!({ "reference": "PAY-OTHER-TRANSACTION" }),
            100,
            "processed",
        ),
    );
    f.stand_in.set_refund(
        9903,
        refund_record(9903, json!({ "reference": REFERENCE }), 100, "processed"),
    );

    let state = app_state(&f.pool, &f.stand_in.base);
    let processed = run_job(&RefundReconcileJob, &state, &f.pool).await;

    assert_eq!(processed, 3, "one failing row never stops the batch");
    let rows: Vec<(i64, String, bool)> = sqlx::query_as(
        "SELECT provider_refund_id, status, last_checked_at IS NOT NULL
           FROM app.payment_refunds ORDER BY provider_refund_id",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 3);
    // A 404 and a mismatching answer change only `last_checked_at`; no row is deleted.
    assert_eq!(rows[0], (9901, "pending".to_owned(), true));
    assert_eq!(rows[1], (9902, "pending".to_owned(), true));
    assert_eq!(rows[2], (9903, "processed".to_owned(), true));
    assert_eq!(f.stand_in.requests().len(), 3);
    f.stand_in.handle.abort();
}
