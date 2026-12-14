// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io;
use std::sync::{Arc, Mutex, OnceLock};

use axum::Router;
use axum::http::{Method, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::notifications::email::RecordingEmail;
use superhost::features::notifications::service::{
    self as notifications, Context, ReviewRequestMessage,
};
use superhost::features::notifications::sms::RecordingSms;
use superhost::features::reviews::service::new_token;
use superhost::state::AppState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tracing::Instrument;
use uuid::Uuid;

const WEB_URL: &str = "https://ebaarhomes.test";
fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

// ---------------------------------------------------------------------------------------------
// Tracing capture: one global subscriber per test binary, every line kept.
// ---------------------------------------------------------------------------------------------

struct Sink(Arc<Mutex<Vec<u8>>>);

impl io::Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn captured() -> Arc<Mutex<Vec<u8>>> {
    static BUFFER: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    BUFFER
        .get_or_init(|| {
            let buffer = Arc::new(Mutex::new(Vec::new()));
            let writer = Arc::clone(&buffer);
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::TRACE)
                .with_writer(move || Sink(Arc::clone(&writer)))
                .finish();
            // Another test in this binary may have installed it first; either way lines are kept.
            let _ = tracing::subscriber::set_global_default(subscriber);
            buffer
        })
        .clone()
}

fn logs() -> String {
    String::from_utf8_lossy(&captured().lock().unwrap()).into_owned()
}

// ---------------------------------------------------------------------------------------------
// A stand-in provider: records each request body and answers the shape the connector reads.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Seen {
    body: Value,
}

struct StandIn {
    base_url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: JoinHandle<()>,
}

impl StandIn {
    async fn serve() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let Some(body) = read_body(&mut stream).await else {
                    continue;
                };
                let answer = if body.get("text").is_some() {
                    // AppStract SMS accepts with 202 and an id.
                    (
                        "202 Accepted",
                        json!({ "id": "sms-stand-in", "status": "queued", "test": true }),
                    )
                } else {
                    // Plunk accepts with the `{ success, data }` envelope.
                    (
                        "200 OK",
                        json!({ "success": true, "data": { "contact": "contact-stand-in", "event": "event-stand-in" } }),
                    )
                };
                log.lock().unwrap().push(Seen { body });
                let payload = answer.1.to_string();
                let response = format!(
                    "HTTP/1.1 {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    answer.0,
                    payload.len(),
                    payload
                );
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            seen,
            task,
        }
    }

    fn endpoints(&self) -> ProviderEndpoints {
        ProviderEndpoints {
            plunk: self.base_url.clone(),
            appstract_sms: self.base_url.clone(),
            onesignal: self.base_url.clone(),
            paystack: self.base_url.clone(),
        }
    }

    fn bodies(&self) -> Vec<Value> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|seen| seen.body.clone())
            .collect()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn read_body(stream: &mut TcpStream) -> Option<Value> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let length = head
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    while buffer.len() < header_end + length {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let end = (header_end + length).min(buffer.len());
    serde_json::from_slice(&buffer[header_end..end]).ok()
}

fn unreachable_endpoints() -> ProviderEndpoints {
    ProviderEndpoints {
        plunk: "http://127.0.0.1:9".to_owned(),
        appstract_sms: "http://127.0.0.1:9".to_owned(),
        onesignal: "http://127.0.0.1:9".to_owned(),
        paystack: "http://127.0.0.1:9".to_owned(),
    }
}

// ---------------------------------------------------------------------------------------------
// World: a storefront org with every staff role, one home, stays in every review state, and a
// second org whose rows must stay invisible.
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner_id: Uuid,
    owner: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    property: Uuid,
    empty_property: Uuid,
    archived_property: Uuid,
    listing: Uuid,
    empty_listing: Uuid,
    checked_out: Uuid,
    checked_in: Uuid,
    confirmed: Uuid,
    cancelled: Uuid,
    no_contact: Uuid,
    website: Uuid,
    website_guest: Uuid,
    reviewed: Uuid,
    review_id: Uuid,
    other_org: Uuid,
    other_reservation: Uuid,
    other_review: Uuid,
    other_token: String,
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_stay(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    guest_name: &str,
    status: &str,
    source: &str,
    check_in: &str,
    check_out: &str,
    booking_ref: Option<&str>,
    guest_email: Option<&str>,
    guest_phone: Option<&str>,
    guest_user: Option<Uuid>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, guest_name, status, check_in, check_out, source,
            booking_ref, guest_email, guest_phone, guest_user_id, payment_status)
         VALUES ($1, $2, $3, $4, $5::app.reservation_status, $6::date, $7::date,
                 $8::app.calendar_source, $9, $10, $11, $12, 'not_required')
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(guest_name)
    .bind(status)
    .bind(check_in)
    .bind(check_out)
    .bind(source)
    .bind(booking_ref)
    .bind(guest_email)
    .bind(guest_phone)
    .bind(guest_user)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn env(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "r-owner", "owner@reviews.test", "Owen Owner").await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes").await;
    let manager = insert_user(&pool, "r-manager", "manager@reviews.test", "Mina Manager").await;
    add_member(&pool, org, manager, "manager").await;
    let support = insert_user(&pool, "r-support", "support@reviews.test", "Sara Support").await;
    add_member(&pool, org, support, "support").await;
    let cleaner = insert_user(&pool, "r-cleaner", "cleaner@reviews.test", "Kofi Cleaner").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let maintenance =
        insert_user(&pool, "r-maint", "maint@reviews.test", "Mensah Maintenance").await;
    add_member(&pool, org, maintenance, "maintenance").await;

    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties
           (org_id, name, public_title, slug, published_at, neighbourhood, city, max_guests)
         VALUES ($1, 'Osu Garden Flat', 'Osu Garden Flat', 'osu-garden-flat', now(), 'Osu', 'Accra', 4)
         RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let empty_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at)
         VALUES ($1, 'Labone Courtyard House', 'labone-courtyard', now()) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let archived_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, archived_at)
         VALUES ($1, 'Retired Annex', 'retired-annex', now()) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.uploads
           (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes,
            uploaded_by, is_public, position, caption)
         VALUES ($1, 'property', $2, 'image',
                 'https://store.public.blob.vercel-storage.com/org/osu/living.jpg',
                 $3, 'image/jpeg', 1024, $4, true, 0, 'The living room')",
    )
    .bind(org)
    .bind(property)
    .bind(format!("org/{org}/property/{property}/living.jpg"))
    .bind(owner_id)
    .execute(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, status, ical_export_token,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Osu on Ebaar', 'GHS', 'active', $3, 45000) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("a".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();

    let empty_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, status, ical_export_token,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Labone on Ebaar', 'GHS', 'active', $3, 50000) RETURNING id",
    )
    .bind(org)
    .bind(empty_property)
    .bind("c".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();

    let website_guest = insert_user(&pool, "r-guest", "guest@ebaar.example", "Ama Mensah").await;
    verify_email(&pool, website_guest).await;
    sqlx::query(
        "UPDATE app.users SET phone = '+233201234567', phone_verified = true WHERE id = $1",
    )
    .bind(website_guest)
    .execute(&pool)
    .await
    .unwrap();

    let checked_out = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Ama Mensah",
        "checked_out",
        "manual",
        "2026-11-12",
        "2026-11-15",
        None,
        Some("ama@example.com"),
        Some("0241234567"),
        None,
    )
    .await;
    let reviewed = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Efua Owusu",
        "checked_out",
        "manual",
        "2026-11-20",
        "2026-11-23",
        None,
        Some("efua@example.com"),
        None,
        None,
    )
    .await;
    let checked_in = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Jordan Lee",
        "checked_in",
        "manual",
        "2026-12-01",
        "2026-12-04",
        None,
        Some("jordan@example.com"),
        None,
        None,
    )
    .await;
    let confirmed = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Kofi Boateng",
        "confirmed",
        "manual",
        "2026-12-10",
        "2026-12-13",
        None,
        Some("kofi@example.com"),
        None,
        None,
    )
    .await;
    let cancelled = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Yaa Asantewaa",
        "cancelled",
        "manual",
        "2026-12-15",
        "2026-12-17",
        None,
        Some("yaa@example.com"),
        None,
        None,
    )
    .await;
    let no_contact = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Walk In",
        "checked_out",
        "manual",
        "2026-12-20",
        "2026-12-22",
        None,
        None,
        None,
        None,
    )
    .await;
    let website = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Ama Mensah",
        "checked_out",
        "website",
        "2027-01-05",
        "2027-01-08",
        Some("EB-TEST01"),
        Some("old@example.com"),
        Some("+233551112223"),
        Some(website_guest),
    )
    .await;

    // A published review on `reviewed`, written the way the API writes it.
    let (request, _) = insert_request(&pool, org, reviewed, "used").await;
    let review_id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status)
         VALUES ($1, $2, $3, $4, 'Efua', 5, 5, 4, 5, 4, 5, 'Lovely stay.', '2026-11-01', 'published')
         RETURNING id",
    )
    .bind(org)
    .bind(reviewed)
    .bind(property)
    .bind(request)
    .fetch_one(&pool)
    .await
    .unwrap();

    // Another org: its rows are `404` through the storefront header and its tokens are unknown.
    let outsider = insert_user(&pool, "r-outsider", "outsider@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let other_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Elsewhere Villa') RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Elsewhere on Ebaar', 'GHS', $3) RETURNING id",
    )
    .bind(other_org)
    .bind(other_property)
    .bind("b".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_reservation = insert_stay(
        &pool,
        other_org,
        other_property,
        other_listing,
        "Foreign Guest",
        "checked_out",
        "manual",
        "2026-11-01",
        "2026-11-03",
        None,
        Some("foreign@example.com"),
        None,
        None,
    )
    .await;
    let (other_request, other_token) =
        insert_request(&pool, other_org, other_reservation, "used").await;
    let other_review: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status)
         VALUES ($1, $2, $3, $4, 'Esi', 4, 4, 4, 4, 4, 4, 'Elsewhere.', '2026-11-01', 'published')
         RETURNING id",
    )
    .bind(other_org)
    .bind(other_reservation)
    .bind(other_property)
    .bind(other_request)
    .fetch_one(&pool)
    .await
    .unwrap();

    World {
        owner_id,
        owner: token_for(&keys, "r-owner", "owner@reviews.test", "Owen Owner"),
        manager: token_for(&keys, "r-manager", "manager@reviews.test", "Mina Manager"),
        support: token_for(&keys, "r-support", "support@reviews.test", "Sara Support"),
        cleaner: token_for(&keys, "r-cleaner", "cleaner@reviews.test", "Kofi Cleaner"),
        maintenance: token_for(&keys, "r-maint", "maint@reviews.test", "Mensah Maintenance"),
        keys,
        pool,
        org,
        property,
        empty_property,
        archived_property,
        listing,
        empty_listing,
        checked_out,
        checked_in,
        confirmed,
        cancelled,
        no_contact,
        website,
        website_guest,
        reviewed,
        review_id,
        other_org,
        other_reservation,
        other_review,
        other_token,
    }
}

impl World {
    fn state(&self, endpoints: ProviderEndpoints) -> AppState {
        let mut state = state_with_db(self.pool.clone(), &self.keys)
            .with_app_env("development")
            .with_admin_url(Some("https://app.ebaar.test"))
            .with_encryption_key(Some(master_key()))
            .with_provider_endpoints(endpoints);
        // `WEB_URL` is read only by the message senders; there is no builder for it.
        state.web_url = Some(WEB_URL.to_owned());
        state
    }

    fn router(&self, endpoints: ProviderEndpoints) -> Router {
        app(self.state(endpoints))
    }

    fn app(&self) -> Router {
        self.router(unreachable_endpoints())
    }

    async fn enable(&self, app: &Router, provider: &str, config: Value, api_key: &str) {
        let (status, body) = send(
            app,
            Method::PUT,
            &format!("/integrations/{provider}"),
            Some(&self.owner),
            Some(self.org),
            Some(json!({ "config": config, "secrets": { "apiKey": api_key }, "enabled": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}

async fn insert_request(
    pool: &PgPool,
    org: Uuid,
    reservation: Uuid,
    state: &str,
) -> (Uuid, String) {
    let token = new_token();
    let id = sqlx::query_scalar(
        "INSERT INTO app.review_requests
           (org_id, reservation_id, kind, token_hash, expires_at, created_at, used_at)
         VALUES ($1, $2, 'manual', encode(sha256(convert_to($3, 'UTF8')), 'hex'),
                 now() + CASE WHEN $4 = 'expired' THEN interval '-1 hour' ELSE interval '30 days' END,
                 now() + CASE WHEN $4 = 'expired' THEN interval '-31 days' ELSE interval '0' END,
                 CASE WHEN $4 = 'used' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(&token)
    .bind(state)
    .fetch_one(pool)
    .await
    .unwrap();
    (id, token)
}

async fn stored_hash(pool: &PgPool, token: &str) -> String {
    sqlx::query_scalar("SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(token)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn review_count(pool: &PgPool, org: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.reviews WHERE org_id = $1")
        .bind(org)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn reason(body: &Value) -> &str {
    body["error"]["details"]["rule"].as_str().unwrap_or("")
}

async fn post_with_headers(
    app: &Router,
    path: &str,
    body: Value,
) -> (StatusCode, axum::http::HeaderMap) {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    (response.status(), response.headers().clone())
}

fn token_from_url(text: &str) -> String {
    let index = text.find("/reviews/").expect("a review link");
    text[index + "/reviews/".len()..].chars().take(43).collect()
}

fn submit_body(token: &str, overall: i16) -> Value {
    json!({
        "token": token,
        "overall": overall,
        "ratings": {
            "cleanliness": overall,
            "accuracy": overall,
            "communication": overall,
            "location": overall,
            "value": overall
        },
        "comment": "A calm flat in Osu.",
        "displayName": "Ama"
    })
}

// =============================================================================================
// Negative first: the card's refusal table, in order.
// =============================================================================================

#[sqlx::test]
async fn cleaner_and_maintenance_are_forbidden_on_every_staff_review_route(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let cases: Vec<(&str, Method, String, Option<Value>)> = vec![
        ("list reviews", Method::GET, "/reviews".into(), None),
        (
            "read the summary",
            Method::GET,
            "/reviews/summary".into(),
            None,
        ),
        (
            "read a stay's review",
            Method::GET,
            format!("/reservations/{}/review", f.checked_out),
            None,
        ),
        (
            "request a review",
            Method::POST,
            format!("/reservations/{}/review-requests", f.checked_out),
            Some(json!({})),
        ),
        (
            "hide a review",
            Method::POST,
            format!("/reviews/{}/hide", f.review_id),
            Some(json!({ "reason": "Abusive wording" })),
        ),
        (
            "unhide a review",
            Method::POST,
            format!("/reviews/{}/unhide", f.review_id),
            Some(json!({})),
        ),
    ];

    for token in [&f.cleaner, &f.maintenance] {
        for (what, method, path, body) in &cases {
            let (status, body) = send(
                &app,
                method.clone(),
                path,
                Some(token),
                Some(f.org),
                body.clone(),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{what} ({method} {path}) must be 403, got {body}"
            );
            assert_eq!(body["error"]["code"], "FORBIDDEN", "{what}");
        }
    }

    // The refusals wrote nothing: the review is published and the stay has no request.
    let status: String = sqlx::query_scalar("SELECT status FROM app.reviews WHERE id = $1")
        .bind(f.review_id)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(status, "published");
    let requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.review_requests WHERE reservation_id = $1")
            .bind(f.checked_out)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(requests, 0);
}

#[sqlx::test]
async fn another_orgs_review_and_reservation_are_not_found(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let cases: Vec<(&str, Method, String, Option<Value>)> = vec![
        (
            "read a foreign stay's review",
            Method::GET,
            format!("/reservations/{}/review", f.other_reservation),
            None,
        ),
        (
            "request a review for a foreign stay",
            Method::POST,
            format!("/reservations/{}/review-requests", f.other_reservation),
            Some(json!({})),
        ),
        (
            "hide a foreign review",
            Method::POST,
            format!("/reviews/{}/hide", f.other_review),
            Some(json!({ "reason": "Abusive wording" })),
        ),
        (
            "unhide a foreign review",
            Method::POST,
            format!("/reviews/{}/unhide", f.other_review),
            Some(json!({})),
        ),
    ];
    for (what, method, path, body) in cases {
        let (status, body) = send(
            &app,
            method.clone(),
            &path,
            Some(&f.owner),
            Some(f.org),
            body,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "{what} ({method} {path}) must be 404, got {body}"
        );
        assert_eq!(body["error"]["code"], "NOT_FOUND", "{what}");
    }

    let (org, status): (Uuid, String) =
        sqlx::query_as("SELECT org_id, status FROM app.reviews WHERE id = $1")
            .bind(f.other_review)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(org, f.other_org);
    assert_eq!(status, "published", "the foreign review is untouched");

    // The other org's request token is not the storefront's, so the public lookup cannot see it.
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": f.other_token })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}

#[sqlx::test]
async fn a_request_needs_a_checked_in_or_checked_out_stay(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();

    for stay in [f.confirmed, f.cancelled] {
        let (status, body) = send(
            &app,
            Method::POST,
            &format!("/reservations/{stay}/review-requests"),
            Some(&f.owner),
            Some(f.org),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["error"]["code"], "BUSINESS_RULE");
        assert_eq!(reason(&body), "review_not_open", "{body}");
    }
    let requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.review_requests WHERE org_id = $1")
            .bind(f.org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(requests, 1, "only the fixture's request exists");
}

#[sqlx::test]
async fn a_stay_with_a_review_cannot_be_requested_again(pool: PgPool) {
    let f = env(pool).await;
    let (status, body) = send(
        &f.app(),
        Method::POST,
        &format!("/reservations/{}/review-requests", f.reviewed),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "already_reviewed", "{body}");
}

#[sqlx::test]
async fn a_request_without_a_usable_contact_is_refused(pool: PgPool) {
    let f = env(pool).await;
    let (status, body) = send(
        &f.app(),
        Method::POST,
        &format!("/reservations/{}/review-requests", f.no_contact),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "no_contact", "{body}");

    // Asking for SMS only, on a stay whose guest has an email but no phone, is the same refusal.
    let (status, body) = send(
        &f.app(),
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_in),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "channels": ["sms"] })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "no_contact", "{body}");
}

#[sqlx::test]
async fn a_fourth_manual_request_in_twenty_four_hours_is_rate_limited(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    for attempt in 1..=3 {
        let (status, body) = send(
            &app,
            Method::POST,
            &format!("/reservations/{}/review-requests", f.checked_out),
            Some(&f.owner),
            Some(f.org),
            Some(json!({})),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::CREATED,
            "request {attempt} must be created, got {body}"
        );
    }
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    assert!(
        body["error"]["details"]["retryAfterSeconds"]
            .as_i64()
            .unwrap_or(0)
            >= 1
    );
    let requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.review_requests WHERE reservation_id = $1")
            .bind(f.checked_out)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(requests, 3);
}

#[sqlx::test]
async fn an_unknown_token_is_not_found_and_a_malformed_one_is_a_validation_error(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let unknown = new_token();

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": unknown })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&unknown, 5)),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    let malformed_tokens = [
        "short".to_owned(),
        "a".repeat(42),
        format!("{}=", "a".repeat(42)),
        format!("{}!", "a".repeat(42)),
    ];
    for malformed in &malformed_tokens {
        let (status, body) = send(
            &app,
            Method::POST,
            "/public/reviews/lookup",
            None,
            None,
            Some(json!({ "token": malformed })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed}: {body}");
        assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
        assert_eq!(
            body["error"]["details"]["fields"]["token"], "must be 43 base64url characters",
            "the field is named, the token is not echoed"
        );
        assert!(!body.to_string().contains(malformed), "{body}");
    }

    // No route takes a token in the path, and the query is not read either.
    let token = new_token();
    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/public/reviews/{token}"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no token route exists");
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/public/reviews/lookup?token={token}"),
        None,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // Bodies are capped at 8 KiB before parsing (`api.md` §25.2). No valid body is that large, so
    // the cap is a guard; an oversized one is refused without being parsed or echoed.
    let oversized = json!({ "token": new_token(), "pad": "x".repeat(9 * 1024) });
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(oversized),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["body"], "must be at most 8 KiB",
        "the cap fires before parsing"
    );
}

#[sqlx::test]
async fn a_used_link_answers_used_and_an_expired_one_answers_expired(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (_, used) = insert_request(&f.pool, f.org, f.checked_in, "used").await;
    let (_, expired) = insert_request(&f.pool, f.org, f.no_contact, "expired").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": used })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "used");

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&used, 5)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "review_link_used", "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": expired })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "expired");

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&expired, 5)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "review_link_expired", "{body}");
    assert_eq!(
        review_count(&f.pool, f.org).await,
        1,
        "only the fixture's review exists"
    );
}

#[sqlx::test]
async fn another_request_of_the_same_stay_answers_already_reviewed(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (request, token) = insert_request(&f.pool, f.org, f.reviewed, "open").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "reviewed");

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&token, 4)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "already_reviewed", "{body}");

    let used_at: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT used_at FROM app.review_requests WHERE id = $1")
            .bind(request)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert!(used_at.is_none(), "the refused token is not consumed");
    assert_eq!(review_count(&f.pool, f.org).await, 1);
}

#[sqlx::test]
async fn submit_validation_follows_the_contract(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let token = insert_request(&f.pool, f.org, f.checked_out, "open")
        .await
        .1;

    let mut bad_overall = submit_body(&token, 0);
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(bad_overall.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["overall"],
        "must be 1 to 5"
    );

    bad_overall["overall"] = json!(6);
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(bad_overall),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let mut bad_category = submit_body(&token, 5);
    bad_category["ratings"]["cleanliness"] = json!(6);
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(bad_category),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["ratings.cleanliness"],
        "must be 1 to 5"
    );

    let bad_names = [
        "a@b.com".to_owned(),
        "https://x.test".to_owned(),
        "x".repeat(41),
    ];
    for name in &bad_names {
        let mut bad_name = submit_body(&token, 5);
        bad_name["displayName"] = json!(name);
        let (status, body) = send(
            &app,
            Method::POST,
            "/public/reviews/submit",
            None,
            None,
            Some(bad_name),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {body}");
        assert!(
            body["error"]["details"]["fields"]["displayName"]
                .as_str()
                .is_some(),
            "{body}"
        );
    }

    let mut long_comment = submit_body(&token, 5);
    long_comment["comment"] = json!("x".repeat(2001));
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(long_comment),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["comment"],
        "use at most 2000 characters"
    );

    assert_eq!(review_count(&f.pool, f.org).await, 1, "nothing was created");
}

#[sqlx::test]
async fn moderation_transitions_are_checked(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/hide", f.review_id),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "reason": "ab" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["reason"],
        "write 3 to 500 characters"
    );

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/unhide", f.review_id),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "invalid_transition", "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/hide", f.review_id),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "reason": "Abusive wording" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/hide", f.review_id),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "reason": "Abusive wording again" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "invalid_transition", "{body}");
}

// =============================================================================================
// Positive twins.
// =============================================================================================

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn add_review(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    guest_name: &str,
    check_in: &str,
    check_out: &str,
    overall: i16,
    status: &str,
) -> Uuid {
    let reservation = insert_stay(
        pool,
        org,
        property,
        listing,
        guest_name,
        "checked_out",
        "manual",
        check_in,
        check_out,
        None,
        None,
        None,
        None,
    )
    .await;
    let (request, _) = insert_request(pool, org, reservation, "used").await;
    sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status, hidden_reason,
            hidden_at)
         VALUES ($1, $2, $3, $4, 'Guest', $5, $5, $5, $5, $5, $5, '', $6::date, $7,
                 CASE WHEN $7 = 'hidden' THEN 'Abusive wording' END,
                 CASE WHEN $7 = 'hidden' THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(property)
    .bind(request)
    .bind(overall)
    .bind(check_in)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn a_manual_request_sends_the_email_and_the_sms_after_commit(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["request"]["kind"], "manual");
    assert_eq!(
        body["request"]["requestedBy"]["userId"],
        f.owner_id.to_string()
    );
    assert_eq!(body["request"]["requestedBy"]["name"], "Owen Owner");
    assert_eq!(body["request"]["emailStatus"], "logged");
    assert_eq!(body["request"]["smsStatus"], "logged");
    assert!(body["request"]["usedAt"].is_null());
    assert!(body["request"]["expiresAt"].is_string());
    assert!(
        !body.to_string().contains("/reviews/"),
        "the response never carries the review link"
    );

    let (hash, email_status, sms_status, requested_by, kind): (
        String,
        String,
        String,
        Uuid,
        String,
    ) = sqlx::query_as(
        "SELECT token_hash, email_status::text, sms_status::text, requested_by, kind
           FROM app.review_requests WHERE reservation_id = $1",
    )
    .bind(f.checked_out)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(hash.len(), 64, "only the sha256 hex is stored: {hash}");
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(email_status, "logged");
    assert_eq!(sms_status, "logged");
    assert_eq!(requested_by, f.owner_id);
    assert_eq!(kind, "manual");

    let expires: i64 = sqlx::query_scalar(
        "SELECT extract(day FROM expires_at - now())::bigint FROM app.review_requests
          WHERE reservation_id = $1",
    )
    .bind(f.checked_out)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(
        (29..=30).contains(&expires),
        "the link lives 30 days: {expires}"
    );

    let (action, actor, changes): (String, Option<Uuid>, Value) = sqlx::query_as(
        "SELECT action, actor_user_id, changes FROM app.audit_log
          WHERE org_id = $1 AND action = 'review.request'",
    )
    .bind(f.org)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(action, "review.request");
    assert_eq!(actor, Some(f.owner_id));
    assert_eq!(changes["after"]["channels"], json!(["email", "sms"]));
    assert_eq!(changes["after"]["emailStatus"], "logged");
    assert_eq!(changes["after"]["smsStatus"], "logged");
    assert!(
        !changes.to_string().contains(&hash),
        "the audit never stores the token hash"
    );

    let logged: Vec<(String, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT template, recipient_masked, reservation_id FROM app.notification_log
          WHERE org_id = $1 ORDER BY created_at, id",
    )
    .bind(f.org)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(logged.len(), 2, "{logged:?}");
    assert_eq!(logged[0].0, "review_request");
    assert_eq!(logged[0].1, "a***@example.com");
    assert_eq!(logged[0].2, Some(f.checked_out));
    assert_eq!(logged[1].0, "review_request_sms");
    assert_eq!(logged[1].1, "+23324*****67");
    assert_eq!(logged[1].2, Some(f.checked_out));
}

#[sqlx::test]
async fn support_may_request_and_moderate(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_out),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "channels": ["email"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["request"]["emailStatus"], "logged");
    assert!(
        body["request"]["smsStatus"].is_null(),
        "an unrequested channel is not attempted: {body}"
    );
    assert_eq!(
        body["request"]["requestedBy"]["name"], "Sara Support",
        "{body}"
    );

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn the_request_message_carries_the_web_url_and_no_other_personal_data(pool: PgPool) {
    let f = env(pool).await;
    let state = f.state(unreachable_endpoints());
    let ctx = Context::from_state(&state).unwrap();
    let token = new_token();
    let message = |sms: Option<&'static str>| ReviewRequestMessage {
        org_id: f.org,
        reservation_id: f.checked_out,
        request_id: Uuid::new_v4(),
        token: &token,
        email: Some("ama@example.com"),
        sms,
        guest_first_name: "Ama",
        property_name: "Osu Garden Flat",
        check_in: time::macros::date!(2026 - 11 - 12),
        check_out: time::macros::date!(2026 - 11 - 15),
        same_day: false,
        expires_on: time::macros::date!(2026 - 12 - 12),
    };

    let email = RecordingEmail::new();
    let sms = RecordingSms::new();
    let sent = notifications::send_review_request_with(
        &ctx,
        &message(Some("+233241234567")),
        &email,
        &sms,
    )
    .await;
    assert_eq!(sent.email, Some(superhost::enums::NotificationStatus::Sent));
    assert_eq!(sent.sms, Some(superhost::enums::NotificationStatus::Queued));

    let link = format!("{WEB_URL}/reviews/{token}");
    let kept = email.sent();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].to, "ama@example.com");
    assert!(
        kept[0].subject.contains("Osu Garden Flat"),
        "{}",
        kept[0].subject
    );
    assert!(kept[0].text.contains(&link), "{}", kept[0].text);
    assert!(kept[0].html.contains(&link));
    assert!(kept[0].text.contains("Hello Ama,"), "{}", kept[0].text);
    for pii in [
        "ama@example.com",
        "+233241234567",
        "0241234567",
        "Mensah",
        "EB-",
    ] {
        assert!(!kept[0].text.contains(pii), "the email carries {pii}");
        assert!(!kept[0].html.contains(pii), "the email carries {pii}");
    }

    let texts = sms.sent();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].to, "+233241234567");
    assert_eq!(
        texts[0].text,
        format!(
            "Ebaar Homes: thank you for staying at Osu Garden Flat. Tell us how it went: {link}"
        )
    );
    for pii in ["ama@example.com", "+233241234567", "0241234567", "Mensah"] {
        assert!(!texts[0].text.contains(pii), "the SMS carries {pii}");
    }

    // A number outside Ghana is never sent the review SMS (`providers.md` §8.2).
    let email = RecordingEmail::new();
    let sms = RecordingSms::new();
    let sent = notifications::send_review_request_with(
        &ctx,
        &message(Some("+2348012345678")),
        &email,
        &sms,
    )
    .await;
    assert_eq!(sent.sms, None);
    assert!(sms.sent().is_empty());
}

#[sqlx::test]
async fn the_api_issued_token_reaches_only_the_message_and_is_stored_as_its_hash(pool: PgPool) {
    let f = env(pool).await;
    let stand_in = StandIn::serve().await;
    let app = f.router(stand_in.endpoints());
    f.enable(
        &app,
        "plunk",
        json!({ "fromEmail": "bookings@ebaarhomes.test", "fromName": "Ebaar Homes" }),
        "plunk_key_example_only",
    )
    .await;
    f.enable(
        &app,
        "appstract_sms",
        json!({ "senderId": "EbaarHomes" }),
        "appstract_key_example_only",
    )
    .await;

    let span = tracing::info_span!(
        "request",
        method = "POST",
        path = "/v1/reservations/{id}/review-requests"
    );
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .instrument(span)
    .await;
    tracing::info!("the review request answered");
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["request"]["emailStatus"], "sent");
    assert_eq!(body["request"]["smsStatus"], "queued");

    let bodies = stand_in.bodies();
    assert_eq!(bodies.len(), 2, "{bodies:?}");
    let email = bodies
        .iter()
        .find(|body| body.get("subject").is_some())
        .expect("the email reached the provider");
    let sms = bodies
        .iter()
        .find(|body| body.get("text").is_some())
        .expect("the SMS reached the provider");
    let token = token_from_url(email["body"].as_str().unwrap());
    assert_eq!(token.chars().count(), 43);
    assert_eq!(email["to"], "ama@example.com");
    assert!(
        sms["text"]
            .as_str()
            .unwrap()
            .contains(&format!("{WEB_URL}/reviews/{token}"))
    );

    let (stored, row): (String, Value) = sqlx::query_as(
        "SELECT token_hash, to_jsonb(rr) FROM app.review_requests rr WHERE rr.reservation_id = $1",
    )
    .bind(f.checked_out)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(stored, stored_hash(&f.pool, &token).await);
    assert!(
        !row.to_string().contains(&token),
        "the raw token is stored somewhere in the row"
    );
    assert!(
        !body.to_string().contains(&token),
        "the token is in the response"
    );

    let audit: Vec<String> = sqlx::query_scalar(
        "SELECT changes::text FROM app.audit_log WHERE org_id = $1 AND action = 'review.request'",
    )
    .bind(f.org)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    for changes in &audit {
        assert!(!changes.contains(&token), "the token is in the audit");
        assert!(!changes.contains(&stored), "the hash is in the audit");
    }
    assert!(
        !logs().contains(&token),
        "the token reached the logs, request span included"
    );

    // The link the guest received works once, then says the stay is reviewed.
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "open");
    assert_eq!(body["guestFirstName"], "Ama");
    assert_eq!(body["property"]["title"], "Osu Garden Flat");
    assert_eq!(body["property"]["kind"], "apartment");
    assert_eq!(body["stay"]["checkIn"], "2026-11-12");
    assert_eq!(body["stay"]["sameDay"], false);

    let mut submitted = submit_body(&token, 5);
    submitted["displayName"] = json!("Ama");
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submitted),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["received"], true);

    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "reviewed");
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&token, 5)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(reason(&body), "review_link_used", "{body}");
    assert!(
        !logs().contains(&token),
        "the token reached the logs during submit"
    );
}

#[sqlx::test]
async fn a_submitted_review_is_published_immediately_and_audited(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (request, token) = insert_request(&f.pool, f.org, f.checked_out, "open").await;

    // No display name: the first word of the guest name is the default; the comment is trimmed.
    let input = json!({
        "token": token,
        "overall": 4,
        "ratings": { "cleanliness": 5, "accuracy": 4, "communication": 5, "location": 3, "value": 4 },
        "comment": "  A calm flat in Osu.  "
    });
    let (status, body) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(input),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["received"], true);

    let (display_name, status, comment, stay_month, guest_user_id, overall): (
        String,
        String,
        String,
        time::Date,
        Option<Uuid>,
        i16,
    ) = sqlx::query_as(
        "SELECT display_name, status, comment, stay_month, guest_user_id, overall
           FROM app.reviews WHERE reservation_id = $1",
    )
    .bind(f.checked_out)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(display_name, "Ama");
    assert_eq!(status, "published");
    assert_eq!(comment, "A calm flat in Osu.");
    assert_eq!(
        stay_month,
        time::macros::date!(2026 - 11 - 01),
        "the first day of the check-in month"
    );
    assert!(guest_user_id.is_none(), "a manual stay has no guest login");
    assert_eq!(overall, 4);

    let used_at: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT used_at FROM app.review_requests WHERE id = $1")
            .bind(request)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert!(used_at.is_some(), "the submit consumed the token");

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let row = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reservationId"] == f.checked_out.to_string())
        .expect("the new review is listed");
    assert_eq!(row["stayMonth"], "2026-11");
    assert_eq!(row["displayName"], "Ama");
    assert_eq!(row["guestName"], "Ama Mensah");
    assert_eq!(row["ratings"]["location"], 3);
    assert_eq!(row["property"]["kind"], "apartment");
    assert_eq!(row["status"], "published");
    assert!(row["hiddenReason"].is_null());
    assert!(row["hiddenBy"].is_null());
    assert!(row["hiddenAt"].is_null());
    assert!(row["bookingRef"].is_null());

    let (action, actor, changes): (String, Option<Uuid>, Value) = sqlx::query_as(
        "SELECT action, actor_user_id, changes FROM app.audit_log
          WHERE org_id = $1 AND action = 'review.submit'",
    )
    .bind(f.org)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(action, "review.submit");
    assert!(
        actor.is_none(),
        "a booking without a login has a null actor"
    );
    assert_eq!(changes["after"]["overall"], 4);
    assert_eq!(changes["after"]["status"], "published");
    assert!(!changes.to_string().contains(&token));
}

#[sqlx::test]
async fn moderation_hides_and_unhides_with_audit(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/hide", f.review_id),
        Some(&f.manager),
        Some(f.org),
        Some(json!({ "reason": "  Abusive wording  " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "hidden");
    assert_eq!(body["hiddenReason"], "Abusive wording");
    assert_eq!(body["hiddenBy"]["name"], "Mina Manager");
    assert!(body["hiddenAt"].is_string());

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews?status=hidden",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews?status=published",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["data"].as_array().unwrap().is_empty());

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reviews/{}/unhide", f.review_id),
        Some(&f.support),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "published");
    assert!(body["hiddenReason"].is_null());
    assert!(body["hiddenBy"].is_null());
    assert!(body["hiddenAt"].is_null());

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM app.audit_log WHERE org_id = $1 AND action LIKE 'review.%'
          ORDER BY id",
    )
    .bind(f.org)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(actions, vec!["review.hide", "review.unhide"]);
    let reasons: String = sqlx::query_scalar(
        "SELECT changes::text FROM app.audit_log
          WHERE org_id = $1 AND action = 'review.hide'",
    )
    .bind(f.org)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(reasons.contains("Abusive wording"), "{reasons}");
}

#[sqlx::test]
async fn the_summary_counts_published_reviews_and_leaves_the_badge_null(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    add_review(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        "Second Guest",
        "2027-02-01",
        "2027-02-04",
        4,
        "published",
    )
    .await;
    add_review(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        "Hidden Guest",
        "2027-03-01",
        "2027-03-04",
        1,
        "hidden",
    )
    .await;

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews/summary",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let data = body["data"].as_array().unwrap();
    assert_eq!(data.len(), 2, "the archived home is excluded: {body}");
    assert!(
        !data
            .iter()
            .any(|row| row["propertyId"] == f.archived_property.to_string()),
        "an archived home never appears: {body}"
    );

    let osu = data
        .iter()
        .find(|row| row["propertyId"] == f.property.to_string())
        .expect("Osu is listed");
    assert_eq!(osu["name"], "Osu Garden Flat");
    assert_eq!(osu["kind"], "apartment");
    assert_eq!(osu["published"], true);
    assert_eq!(osu["count"], 2, "the hidden review is excluded");
    assert_eq!(osu["average"], 4.5);
    assert_eq!(osu["categories"]["cleanliness"], 4.5);
    assert_eq!(osu["badge"], Value::Null);

    let labone = data
        .iter()
        .find(|row| row["propertyId"] == f.empty_property.to_string())
        .expect("Labone is listed");
    assert_eq!(labone["count"], 0);
    assert!(labone["average"].is_null());
    assert!(labone["categories"].is_null());
    assert!(labone["badge"].is_null());
}

#[sqlx::test]
async fn the_staff_list_filters_and_pages(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    add_review(
        &f.pool,
        f.org,
        f.empty_property,
        f.empty_listing,
        "Labone Guest",
        "2027-02-01",
        "2027-02-04",
        4,
        "published",
    )
    .await;
    add_review(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        "Third Guest",
        "2027-03-01",
        "2027-03-04",
        3,
        "published",
    )
    .await;

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 3);

    let (status, body) = send(
        &app,
        Method::GET,
        &format!("/reviews?propertyId={}", f.empty_property),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let data = body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0]["property"]["id"], f.empty_property.to_string());

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews?rating=5",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["overall"], 5);

    let (status, body) = send(
        &app,
        Method::GET,
        "/reviews?rating=6",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"]["details"]["fields"]["rating"],
        "must be 1 to 5"
    );

    let (status, first) = send(
        &app,
        Method::GET,
        "/reviews?limit=1",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["data"].as_array().unwrap().len(), 1);
    let cursor = first["nextCursor"]
        .as_str()
        .expect("a next page")
        .to_owned();
    let (status, second) = send(
        &app,
        Method::GET,
        &format!("/reviews?limit=1&cursor={cursor}"),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    let (status, third) = send(
        &app,
        Method::GET,
        &format!(
            "/reviews?limit=1&cursor={}",
            second["nextCursor"].as_str().unwrap()
        ),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{third}");
    let mut ids = vec![
        first["data"][0]["id"].as_str().unwrap().to_owned(),
        second["data"][0]["id"].as_str().unwrap().to_owned(),
    ];
    if let Some(row) = third["data"].as_array().unwrap().first() {
        ids.push(row["id"].as_str().unwrap().to_owned());
    }
    let unique: std::collections::BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "the pages do not repeat: {ids:?}");
    assert_eq!(ids.len(), 3);

    // The newest review comes first.
    let (_, newest) = send(
        &app,
        Method::GET,
        "/reviews?limit=1",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(newest["data"][0]["overall"], 3);
}

#[sqlx::test]
async fn the_reservation_review_view_reports_requests_eligibility_and_contacts(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (status, body) = send(
        &app,
        Method::GET,
        &format!("/reservations/{}/review", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["review"].is_null());
    assert!(body["requests"].as_array().unwrap().is_empty());
    assert_eq!(body["eligible"], true);
    assert_eq!(body["contacts"]["email"], true);
    assert_eq!(body["contacts"]["sms"], true);

    // After a request the panel lists it, still eligible until the review exists.
    send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    let (_, body) = send(
        &app,
        Method::GET,
        &format!("/reservations/{}/review", f.checked_out),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(body["requests"].as_array().unwrap().len(), 1);
    assert_eq!(body["requests"][0]["kind"], "manual");
    assert_eq!(body["requests"][0]["emailStatus"], "logged");
    assert!(body["requests"][0]["usedAt"].is_null());

    // A reviewed stay is not eligible and shows its review.
    let (status, body) = send(
        &app,
        Method::GET,
        &format!("/reservations/{}/review", f.reviewed),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["eligible"], false);
    assert_eq!(body["review"]["id"], f.review_id.to_string());

    // A confirmed stay is not eligible. A checked-out stay with no contact is eligible in
    // principle, and its contacts say why no link could be sent.
    for (stay, eligible, email, sms) in [
        (f.confirmed, false, true, false),
        (f.no_contact, true, false, false),
    ] {
        let (status, body) = send(
            &app,
            Method::GET,
            &format!("/reservations/{stay}/review"),
            Some(&f.owner),
            Some(f.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["eligible"], eligible, "{body}");
        assert_eq!(body["contacts"]["email"], email, "{body}");
        assert_eq!(body["contacts"]["sms"], sms, "{body}");
    }
}

#[sqlx::test]
async fn a_review_request_uses_the_linked_guests_verified_contacts(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let (status, body) = send(
        &app,
        Method::GET,
        &format!("/reservations/{}/review", f.website),
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["contacts"]["email"], true);
    assert_eq!(body["contacts"]["sms"], true);

    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/reservations/{}/review-requests", f.website),
        Some(&f.owner),
        Some(f.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");

    let guest: Option<Uuid> =
        sqlx::query_scalar("SELECT guest_user_id FROM app.reservations WHERE id = $1")
            .bind(f.website)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(guest, Some(f.website_guest));

    let logged: Vec<String> = sqlx::query_scalar(
        "SELECT recipient_masked FROM app.notification_log WHERE org_id = $1
          ORDER BY created_at, id",
    )
    .bind(f.org)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(logged, vec!["g***@ebaar.example", "+23320*****67"]);
    assert!(
        !logged
            .iter()
            .any(|recipient| recipient.contains("old@example.com")),
        "the booking's stale address is not used: {logged:?}"
    );
}

#[sqlx::test]
async fn public_review_link_responses_contain_none_of_the_never_keys(pool: PgPool) {
    let f = env(pool).await;
    let app = f.app();
    let token = insert_request(&f.pool, f.org, f.checked_out, "open")
        .await
        .1;

    let (status, lookup) = send(
        &app,
        Method::POST,
        "/public/reviews/lookup",
        None,
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{lookup}");

    let (status, submitted) = send(
        &app,
        Method::POST,
        "/public/reviews/submit",
        None,
        None,
        Some(submit_body(&token, 5)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{submitted}");

    const NEVER: [&str; 15] = [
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
    for body in [&lookup, &submitted] {
        let text = body.to_string();
        for key in NEVER {
            assert!(
                !text.contains(&format!("\"{key}\"")),
                "the public response carries {key}: {text}"
            );
        }
    }

    // Exactly the columns of §10.10, and the cover photo the contract promises.
    let keys = |value: &Value| -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .unwrap()
            .keys()
            .map(ToOwned::to_owned)
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(
        keys(&lookup),
        vec!["expiresAt", "guestFirstName", "property", "status", "stay"]
    );
    assert_eq!(
        keys(&lookup["property"]),
        vec!["coverPhoto", "kind", "title"]
    );
    assert_eq!(
        keys(&lookup["stay"]),
        vec!["checkIn", "checkOut", "sameDay"]
    );
    assert_eq!(
        lookup["property"]["coverPhoto"]["caption"],
        "The living room"
    );
    assert!(lookup["property"]["coverPhoto"]["url"].is_string());

    // Both answers are uncacheable (`api.md` §25.2).
    let uncached = insert_request(&f.pool, f.org, f.checked_in, "open").await.1;
    let (status, headers) =
        post_with_headers(&app, "/public/reviews/lookup", json!({ "token": uncached })).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
    let (status, headers) =
        post_with_headers(&app, "/public/reviews/submit", submit_body(&uncached, 5)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
}

#[test]
fn review_tokens_are_43_base64url_characters_and_differ() {
    let first = new_token();
    let second = new_token();
    assert_ne!(first, second);
    for token in [&first, &second] {
        assert_eq!(token.chars().count(), 43);
        assert!(!token.contains('='));
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "{token}"
        );
        let bytes = URL_SAFE_NO_PAD.decode(token).expect("base64url");
        assert_eq!(bytes.len(), 32);
        for half in bytes.chunks(16) {
            assert_eq!(half[6] >> 4, 4, "the uuid version bits");
            assert_eq!(half[8] >> 6, 0b10, "the uuid variant bits");
        }
    }
}
