// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::jobs::{Cadence, Job, JobContext};
use superhost::state::AppState;
use time::{Date, OffsetDateTime};
use tokio::time::Instant;
use tower::ServiceExt;
use uuid::Uuid;

const WEB: &str = "web-service-token-for-tests-0123456789";
const WEB_URL: &str = "https://ebaarhomes.com";
const FROM: &str = "2026-12-01";
const TO: &str = "2026-12-04";

const DESKTOP_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const MOBILE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
const TABLET_UA: &str = "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";

// ---------------------------------------------------------------------------------------------
// Tracing capture (`tests/notifications.rs` pattern): one global subscriber, every line kept.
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
            let _ = tracing::subscriber::set_global_default(subscriber);
            buffer
        })
        .clone()
}

fn logs() -> String {
    String::from_utf8_lossy(&captured().lock().unwrap()).into_owned()
}

// ---------------------------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------------------------

fn analytics_state(pool: PgPool, keys: &TestKeys) -> AppState {
    let mut state = state_with_db(pool, keys).with_web_service_token(Some(WEB));
    state.web_url = Some(WEB_URL.to_owned());
    state
}

#[derive(Debug, Clone)]
struct View {
    path: String,
    referrer: String,
    ip: String,
    user_agent: String,
    country: String,
    gpc: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            path: "/".to_owned(),
            referrer: String::new(),
            ip: "203.0.113.7".to_owned(),
            user_agent: DESKTOP_UA.to_owned(),
            country: String::new(),
            gpc: false,
        }
    }
}

impl View {
    fn at(self, path: &str) -> Self {
        Self {
            path: path.to_owned(),
            ..self
        }
    }

    fn from(self, referrer: &str) -> Self {
        Self {
            referrer: referrer.to_owned(),
            ..self
        }
    }

    fn ip(self, ip: &str) -> Self {
        Self {
            ip: ip.to_owned(),
            ..self
        }
    }

    fn ua(self, user_agent: &str) -> Self {
        Self {
            user_agent: user_agent.to_owned(),
            ..self
        }
    }

    fn country(self, country: &str) -> Self {
        Self {
            country: country.to_owned(),
            ..self
        }
    }

    fn gpc(self) -> Self {
        Self { gpc: true, ..self }
    }

    fn json(&self) -> Value {
        json!({
            "path": self.path,
            "referrer": self.referrer,
            "ip": self.ip,
            "userAgent": self.user_agent,
            "country": self.country,
            "gpc": self.gpc,
        })
    }
}

async fn post_beacon(
    app: &Router,
    token: Option<&str>,
    authorization: Option<&str>,
    body: Vec<u8>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/web/analytics/page-views")
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("x-web-service-token", token);
    }
    if let Some(value) = authorization {
        builder = builder.header("authorization", value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}

async fn beacon(app: &Router, view: &View) -> (StatusCode, Value) {
    post_beacon(
        app,
        Some(WEB),
        None,
        serde_json::to_vec(&view.json()).unwrap(),
    )
    .await
}

async fn storefront(pool: &PgPool, sub: &str) -> Uuid {
    let owner = insert_user(
        pool,
        &format!("{sub}-owner"),
        &format!("{sub}-owner@analytics.test"),
        "Owner",
    )
    .await;
    insert_org(pool, owner, "Ebaar Homes").await
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct StoredEvent {
    path: String,
    property_id: Option<Uuid>,
    referrer_host: Option<String>,
    country_code: Option<String>,
    device: String,
    visitor_hash: String,
    day: Date,
}

async fn events(pool: &PgPool) -> Vec<StoredEvent> {
    sqlx::query_as(
        "SELECT path, property_id, referrer_host, country_code, device, visitor_hash, day::date AS day
           FROM app.analytics_events
          ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn event_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.analytics_events")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn insert_property(
    pool: &PgPool,
    org: Uuid,
    name: &str,
    slug: Option<&str>,
    published: bool,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at)
         VALUES ($1, $2, $3, CASE WHEN $4 THEN now() END)
         RETURNING id",
    )
    .bind(org)
    .bind(name)
    .bind(slug)
    .bind(published)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_listing(pool: &PgPool, org: Uuid, property: Uuid) -> Uuid {
    let token = Uuid::new_v4().simple().to_string();
    sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, status, ical_export_token,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Direct', 'GHS', 'active', $3, 50000)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(format!("{token}{token}"))
    .fetch_one(pool)
    .await
    .unwrap()
}

// ---------------------------------------------------------------------------------------------
// 1. Ingest authentication and the body limit
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ingest_refuses_without_or_with_a_wrong_web_token(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "auth").await;
    let app = app(analytics_state(pool.clone(), &keys));
    let body = serde_json::to_vec(&View::default().json()).unwrap();

    // No token at all.
    let (status, _) = post_beacon(&app, None, None, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A wrong token, including one that only differs in its last character.
    let wrong = format!("{}x", &WEB[..WEB.len() - 1]);
    let (status, _) = post_beacon(&app, Some("nope"), None, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = post_beacon(&app, Some(&wrong), None, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(event_count(&pool).await, 0);

    // The good twin: the configured token stores one row and answers `204`.
    let (status, body) = post_beacon(&app, Some(WEB), None, body).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);
    assert_eq!(event_count(&pool).await, 1);
}

#[sqlx::test]
async fn ingest_refuses_a_present_but_invalid_guest_jwt(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "jwt").await;
    let app = app(analytics_state(pool.clone(), &keys));
    let body = serde_json::to_vec(&View::default().json()).unwrap();

    // The web service token is right, but the optional guest JWT is expired/garbage.
    let (status, _) = post_beacon(&app, Some(WEB), Some("Bearer not-a-jwt"), body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(event_count(&pool).await, 0);

    // A valid JWT is accepted and does not change the stored row.
    let token = token_for(&keys, "visitor", "visitor@example.com", "Visitor");
    let (status, _) = post_beacon(&app, Some(WEB), Some(&format!("Bearer {token}")), body).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(event_count(&pool).await, 1);
}

#[sqlx::test]
async fn ingest_refuses_a_malformed_body(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "body").await;
    let app = app(analytics_state(pool.clone(), &keys));

    // Unknown field.
    let mut unknown = View::default().json();
    unknown["extra"] = json!(true);
    let (status, _) =
        post_beacon(&app, Some(WEB), None, serde_json::to_vec(&unknown).unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Missing field.
    let (status, _) = post_beacon(
        &app,
        Some(WEB),
        None,
        serde_json::to_vec(&json!({ "path": "/" })).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Malformed JSON.
    let (status, _) = post_beacon(&app, Some(WEB), None, b"{".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Field limits of api.md §27: empty path, short IP, over-long user agent and country.
    for bad in [
        View::default().at(""),
        View::default().ip("1"),
        View::default().ua(&"u".repeat(401)),
        View::default().country("GHA"),
    ] {
        let (status, _) = beacon(&app, &bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "view {bad:?}");
    }

    // 2 KiB is the hard limit; one byte over is a 400 before parsing.
    let mut oversized = br#"{"path":"/"}"#.to_vec();
    oversized.resize(2_049, b' ');
    let (status, _) = post_beacon(&app, Some(WEB), None, oversized).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(event_count(&pool).await, 0);

    // Exactly at the limit is accepted: trailing JSON whitespace is legal.
    let mut at_limit = serde_json::to_vec(&View::default().json()).unwrap();
    assert!(at_limit.len() < 2_048);
    at_limit.resize(2_048, b' ');
    let (status, _) = post_beacon(&app, Some(WEB), None, at_limit).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(event_count(&pool).await, 1);
}

// ---------------------------------------------------------------------------------------------
// 2. Drops: GPC, empty user agent, every bot pattern, both caps
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ingest_drops_gpc_empty_user_agent_and_every_bot(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "drops").await;
    let app = app(analytics_state(pool.clone(), &keys));

    let (status, _) = beacon(&app, &View::default().gpc()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = beacon(&app, &View::default().ua("")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = beacon(&app, &View::default().ua("   ")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    for pattern in superhost::features::analytics::ingest::BOT_PATTERNS {
        let ua = format!(
            "Mozilla/5.0 (compatible; {}Test/1.0)",
            pattern.to_uppercase()
        );
        let (status, _) = beacon(&app, &View::default().ua(&ua)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "pattern {pattern}");
    }
    assert_eq!(event_count(&pool).await, 0, "no dropped event stores a row");

    // The good twin: an ordinary browser stores exactly one.
    let (status, _) = beacon(&app, &View::default().ua(DESKTOP_UA)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(event_count(&pool).await, 1);
}

#[sqlx::test]
async fn ingest_drops_the_121st_event_per_visitor_hour(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "cap").await;
    let app = app(analytics_state(pool.clone(), &keys));
    let view = View::default().ua(MOBILE_UA).ip("198.51.100.9");

    for _ in 0..120 {
        let (status, _) = beacon(&app, &view).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(event_count(&pool).await, 120);

    // The 121st event for the same visitor hash in the same hour is dropped with a 204.
    let (status, body) = beacon(&app, &view).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);
    assert_eq!(event_count(&pool).await, 120);

    // Another visitor (a different IP) still stores.
    let (status, _) = beacon(&app, &view.ip("198.51.100.10")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(event_count(&pool).await, 121);
}

#[sqlx::test]
async fn ingest_drops_the_1001st_other_event_per_day(pool: PgPool) {
    let keys = TestKeys::new();
    let org = storefront(&pool, "other").await;
    let app = app(analytics_state(pool.clone(), &keys));

    // Seed 1 000 `/other` events for today directly (a beacon loop would be slow and noisy).
    for index in 0..1_000 {
        let hash = format!("{index:032x}");
        sqlx::query(
            "INSERT INTO app.analytics_events
               (org_id, day, path, device, visitor_hash)
             VALUES ($1, (now() AT TIME ZONE 'Africa/Accra')::date, '/other', 'desktop', $2)",
        )
        .bind(org)
        .bind(hash)
        .execute(&pool)
        .await
        .unwrap();
    }

    let (status, _) = beacon(&app, &View::default().at("/unknown")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        event_count(&pool).await,
        1_000,
        "the 1001st /other is dropped"
    );

    // A non-`/other` path is still stored on the same day.
    let (status, _) = beacon(&app, &View::default().at("/")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(event_count(&pool).await, 1_001);
}

// ---------------------------------------------------------------------------------------------
// 3. Path normalisation through the ingest route
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ingest_stores_only_normalised_paths(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "paths").await;
    let app = app(analytics_state(pool.clone(), &keys));
    let review_token = format!("tok{}", Uuid::new_v4().simple());

    for (input, expected) in [
        ("/bookings/EB-7K3Q9P", "/bookings"),
        (&format!("/reviews/{review_token}"), "/reviews"),
        ("/reviews", "/reviews"),
        ("/reviews?from=1", "/reviews"),
        ("/homes/x?utm=y", "/homes/x"),
        ("/HOMES/", "/homes"),
        (
            "/Homes/Osu-Garden-Flat/Book?dates=1#top",
            "/homes/osu-garden-flat/book",
        ),
        ("/bookings?ref=EB-7K3Q9P", "/bookings"),
        ("/spaces/rooftop", "/other"),
    ] {
        let (status, _) = beacon(&app, &View::default().at(input)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "input {input}");
        let stored = events(&pool).await.pop().unwrap();
        assert_eq!(stored.path, expected, "input {input}");
        assert!(
            !stored.path.contains("EB-7K3Q9P"),
            "a booking ref never survives"
        );
        assert!(
            !stored.path.contains(&review_token),
            "a review token never survives"
        );
        assert!(!stored.path.contains('?'), "a query string never survives");
    }
}

// ---------------------------------------------------------------------------------------------
// 4. Privacy: no IP or user agent in a column, a log or an audit row
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ingest_keeps_no_ip_or_user_agent(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "privacy").await;
    let app = app(analytics_state(pool.clone(), &keys));

    // Capture the subscribers before the request, so a refusal line would be kept too.
    let _ = logs();
    let ip = format!("10.{}.{}.{}", Uuid::new_v4().as_bytes()[0], 7, 3);
    let user_agent = format!(
        "Mozilla/5.0 (X11; Linux x86_64) Ebaar-Private-{}",
        Uuid::new_v4().simple()
    );
    let view = View::default()
        .at("/homes/osu-garden-flat")
        .from("https://google.com/search?q=private")
        .ip(&ip)
        .ua(&user_agent)
        .country("GH");
    let (status, _) = beacon(&app, &view).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The request is stored, and its IP/UA appear nowhere in the logs.
    assert_eq!(event_count(&pool).await, 1);
    let logs = logs();
    assert!(!logs.contains(&ip), "the IP address reached a log line");
    assert!(
        !logs.contains(&user_agent),
        "the user agent reached a log line"
    );

    // No analytics column can hold either value.
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name FROM information_schema.columns
          WHERE table_schema = 'app'
            AND table_name IN ('analytics_events', 'analytics_salts')",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for column in &columns {
        let name = column.to_lowercase();
        assert_ne!(name, "ip");
        assert!(!name.contains("user_agent"));
        assert!(!name.contains("useragent"));
        assert!(!name.contains("remote_addr"));
    }

    // The ingest writes no audit row, and no stored row carries the values.
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM app.audit_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 0);
    let stored = events(&pool).await.pop().unwrap();
    assert_eq!(stored.referrer_host.as_deref(), Some("google.com"));
    assert!(!stored.visitor_hash.contains(&ip));
    assert!(!stored.visitor_hash.contains(&user_agent));
}

// ---------------------------------------------------------------------------------------------
// 5. The visitor hash is the salted SQL expression and cannot outlive its salt
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn visitor_hash_is_the_salted_sql_expression(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool, "hash").await;
    let app = app(analytics_state(pool.clone(), &keys));
    let ip = "203.0.113.55";
    let ua = MOBILE_UA;

    let (status, _) = beacon(&app, &View::default().at("/").ip(ip).ua(ua)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = beacon(&app, &View::default().at("/homes").ip(ip).ua(ua)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let stored = events(&pool).await;
    assert_eq!(stored.len(), 2);
    assert_eq!(
        stored[0].visitor_hash, stored[1].visitor_hash,
        "same visitor, same day"
    );
    assert_eq!(stored[0].visitor_hash.len(), 32);
    assert!(
        stored[0]
            .visitor_hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    );

    // Exactly the contract expression, against the day's salt.
    let expected: String = sqlx::query_scalar(
        "SELECT left(encode(sha256(s.salt || convert_to($1 || '|' || $2, 'UTF8')), 'hex'), 32)
           FROM app.analytics_salts s
          WHERE s.day = (now() AT TIME ZONE 'Africa/Accra')::date",
    )
    .bind(ip)
    .bind(ua)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored[0].visitor_hash, expected);

    // A salt from another day (simulated by inserting yesterday's) gives a different hash for the
    // same visitor: salts are deleted after two days, so a hash cannot be linked across days.
    let yesterday: Date =
        sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Africa/Accra')::date - 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("INSERT INTO app.analytics_salts (day, salt) VALUES ($1, $2)")
        .bind(yesterday)
        .bind(vec![0x5a_u8; 32])
        .execute(&pool)
        .await
        .unwrap();
    let other: String = sqlx::query_scalar(
        "SELECT left(encode(sha256(s.salt || convert_to($1 || '|' || $2, 'UTF8')), 'hex'), 32)
           FROM app.analytics_salts s
          WHERE s.day = $3",
    )
    .bind(ip)
    .bind(ua)
    .bind(yesterday)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_ne!(stored[0].visitor_hash, other);
    assert_eq!(
        stored[0].day,
        sqlx::query_scalar::<_, Date>("SELECT (now() AT TIME ZONE 'Africa/Accra')::date")
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    let salt_len: i32 = sqlx::query_scalar(
        "SELECT length(salt) FROM app.analytics_salts
          WHERE day = (now() AT TIME ZONE 'Africa/Accra')::date",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(salt_len, 32);
}

// ---------------------------------------------------------------------------------------------
// 6. Referrer, country, device and property resolution
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn ingest_derives_referrer_country_device_and_property(pool: PgPool) {
    let keys = TestKeys::new();
    let org = storefront(&pool, "derive").await;
    let osu = insert_property(&pool, org, "Osu Garden Flat", Some("osu-garden-flat"), true).await;
    let _draft = insert_property(
        &pool,
        org,
        "Cantonments Penthouse",
        Some("draft-home"),
        false,
    )
    .await;

    let outsider = insert_user(&pool, "derive-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let _foreign =
        insert_property(&pool, other_org, "Foreign Villa", Some("shared-slug"), true).await;

    let app = app(analytics_state(pool.clone(), &keys));

    let views = [
        View::default()
            .at("/homes/osu-garden-flat")
            .from("https://Google.com/search?q=osu")
            .ip("203.0.113.1")
            .ua(MOBILE_UA)
            .country("GH"),
        View::default()
            .at("/Homes/OSU-GARDEN-FLAT/book")
            .from("https://ebaarhomes.com/homes/osu-garden-flat")
            .ip("203.0.113.2")
            .ua(MOBILE_UA)
            .country("gh"),
        View::default()
            .at("/homes/draft-home")
            .from("https://www.ebaarhomes.com/homes/x")
            .ip("203.0.113.3")
            .ua(DESKTOP_UA)
            .country("G1"),
        View::default()
            .at("/homes/shared-slug")
            .from("not a url")
            .ip("203.0.113.4")
            .ua(TABLET_UA)
            .country("1H"),
        View::default()
            .at("/")
            .from("")
            .ip("203.0.113.5")
            .ua(DESKTOP_UA)
            .country(""),
    ];
    for view in &views {
        let (status, _) = beacon(&app, view).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    let stored = events(&pool).await;
    assert_eq!(stored.len(), 5);
    assert_eq!(stored[0].path, "/homes/osu-garden-flat");
    assert_eq!(stored[0].referrer_host.as_deref(), Some("google.com"));
    assert_eq!(stored[0].country_code.as_deref(), Some("GH"));
    assert_eq!(stored[0].device, "mobile");
    assert_eq!(stored[0].property_id, Some(osu));

    assert_eq!(stored[1].path, "/homes/osu-garden-flat/book");
    assert_eq!(
        stored[1].referrer_host, None,
        "an own host is direct traffic"
    );
    assert_eq!(
        stored[1].country_code.as_deref(),
        Some("GH"),
        "two lowercase letters"
    );
    assert_eq!(stored[1].device, "mobile");
    assert_eq!(stored[1].property_id, Some(osu));

    assert_eq!(stored[2].path, "/homes/draft-home");
    assert_eq!(
        stored[2].referrer_host, None,
        "the www. own host is direct traffic"
    );
    assert_eq!(stored[2].country_code, None, "not two letters");
    assert_eq!(stored[2].device, "desktop");
    assert_eq!(
        stored[2].property_id, None,
        "an unpublished home is not resolved"
    );

    assert_eq!(stored[3].path, "/homes/shared-slug");
    assert_eq!(
        stored[3].referrer_host, None,
        "an unparseable referrer is unknown"
    );
    assert_eq!(stored[3].country_code, None);
    assert_eq!(stored[3].device, "tablet", "iPad wins over Mobile");
    assert_eq!(
        stored[3].property_id, None,
        "another org's property is never resolved for the storefront"
    );

    assert_eq!(stored[4].path, "/");
    assert_eq!(stored[4].referrer_host, None);
    assert_eq!(stored[4].country_code, None);
    assert_eq!(stored[4].device, "desktop");
}

// ---------------------------------------------------------------------------------------------
// 7. Report roles and the range parser (negative first, then the good twins)
// ---------------------------------------------------------------------------------------------

const REPORT_PATHS: [&str; 4] = [
    "/analytics/traffic",
    "/analytics/properties",
    "/analytics/payments",
    "/analytics/operations",
];

async fn member(pool: &PgPool, keys: &TestKeys, org: Uuid, sub: &str, role: &str) -> String {
    let email = format!("{sub}@analytics.test");
    let user = insert_user(pool, sub, &email, sub).await;
    add_member(pool, org, user, role).await;
    token_for(keys, sub, &email, sub)
}

#[sqlx::test]
async fn reports_refuse_support_cleaner_and_maintenance(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "roles-owner", "owner@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let owner_token = token_for(&keys, "roles-owner", "owner@analytics.test", "Owner");
    let admin = member(&pool, &keys, org, "roles-admin", "admin").await;
    let manager = member(&pool, &keys, org, "roles-manager", "manager").await;
    let support = member(&pool, &keys, org, "roles-support", "support").await;
    let cleaner = member(&pool, &keys, org, "roles-cleaner", "cleaner").await;
    let maintenance = member(&pool, &keys, org, "roles-fixit", "maintenance").await;
    let app = app(analytics_state(pool.clone(), &keys));

    for path in REPORT_PATHS {
        for token in [&support, &cleaner, &maintenance] {
            let (status, body) = send(&app, Method::GET, path, Some(token), Some(org), None).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "path {path}");
            assert_eq!(body["error"]["code"], "FORBIDDEN");
        }
        for token in [&owner_token, &admin, &manager] {
            let (status, _) = send(&app, Method::GET, path, Some(token), Some(org), None).await;
            assert_eq!(status, StatusCode::OK, "path {path}");
        }
    }
}

#[sqlx::test]
async fn reports_refuse_a_bad_range(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "range-owner", "range@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let token = token_for(&keys, "range-owner", "range@analytics.test", "Owner");
    let app = app(analytics_state(pool.clone(), &keys));

    let bad = [
        // A range of 0 days.
        "from=2026-12-01&to=2026-12-01",
        // Reversed.
        "from=2026-12-04&to=2026-12-01",
        // 401 days (2026 is not a leap year).
        "from=2026-01-01&to=2027-02-06",
        // Malformed dates.
        "from=2026-13-01&to=2026-12-04",
        "from=yesterday&to=2026-12-04",
        // One end only.
        "from=2026-12-01",
        "to=2026-12-04",
    ];
    for query in bad {
        for path in REPORT_PATHS {
            let uri = format!("{path}?{query}");
            let (status, body) = send(&app, Method::GET, &uri, Some(&token), Some(org), None).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "uri {uri}");
            assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
        }
    }

    // The good twins: exactly 400 days is the maximum, and no range defaults to the last 30 days
    // ending after today.
    let (status, body) = send(
        &app,
        Method::GET,
        "/analytics/traffic?from=2026-01-01&to=2027-02-05",
        Some(&token),
        Some(org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], "2026-01-01");
    assert_eq!(body["to"], "2027-02-05");
    assert_eq!(body["daily"].as_array().unwrap().len(), 400);

    let (status, body) = send(
        &app,
        Method::GET,
        "/analytics/traffic",
        Some(&token),
        Some(org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["timezone"], "Africa/Accra");
    assert_eq!(body["daily"].as_array().unwrap().len(), 30);
    let today: Date = sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Africa/Accra')::date")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(body["from"], date_string(today - time::Duration::days(29)));
    assert_eq!(body["to"], date_string(today + time::Duration::days(1)));
}

fn date_string(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

// ---------------------------------------------------------------------------------------------
// Report fixtures
// ---------------------------------------------------------------------------------------------

fn hash(ch: char) -> String {
    ch.to_string().repeat(32)
}

fn booking_ref() -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let uuid = Uuid::new_v4();
    let chars: String = uuid
        .as_bytes()
        .iter()
        .take(6)
        .map(|b| ALPHABET[usize::from(*b) % 32] as char)
        .collect();
    format!("EB-{chars}")
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn seed_event(
    pool: &PgPool,
    org: Uuid,
    day: &str,
    path: &str,
    property: Option<Uuid>,
    referrer: Option<&str>,
    country: Option<&str>,
    device: &str,
    visitor: String,
) {
    sqlx::query(
        "INSERT INTO app.analytics_events
           (org_id, day, path, property_id, referrer_host, country_code, device, visitor_hash)
         VALUES ($1, $2::date, $3, $4, $5, $6::char(2), $7, $8)",
    )
    .bind(org)
    .bind(day)
    .bind(path)
    .bind(property)
    .bind(referrer)
    .bind(country)
    .bind(device)
    .bind(visitor)
    .execute(pool)
    .await
    .unwrap();
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_stay(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    source: &str,
    status: &str,
    check_in: &str,
    check_out: &str,
    created_at: &str,
    confirmed_at: Option<&str>,
    paid_at: Option<&str>,
) -> Uuid {
    let external_uid = (source == "ical").then(|| Uuid::new_v4().to_string());
    let booking = (source == "website").then(booking_ref);
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, external_uid, guest_name, status,
            check_in, check_out, booking_ref, confirmed_at, paid_at, created_at,
            total_minor, currency)
         VALUES ($1, $2, $3, $4::app.calendar_source, $5, 'Guest', $6::app.reservation_status,
                 $7::date, $8::date, $9, $10::timestamptz, $11::timestamptz, $12::timestamptz,
                 100000, 'GHS')
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(source)
    .bind(external_uid)
    .bind(status)
    .bind(check_in)
    .bind(check_out)
    .bind(booking)
    .bind(confirmed_at)
    .bind(paid_at)
    .bind(created_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

// A fixture row: one argument per column keeps the call sites readable.
#[allow(clippy::too_many_arguments)]
async fn insert_attempt(
    pool: &PgPool,
    org: Uuid,
    reservation: Uuid,
    reference: &str,
    amount_minor: i64,
    currency: &str,
    status: &str,
    created_at: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_attempts
           (org_id, reservation_id, reference, amount_minor, currency, status, paid_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6,
                 CASE WHEN $6 = 'paid' THEN $7::timestamptz END, $7::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(reference)
    .bind(amount_minor)
    .bind(currency)
    .bind(status)
    .bind(created_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_refund(
    pool: &PgPool,
    org: Uuid,
    reservation: Uuid,
    attempt: Uuid,
    provider_refund_id: i64,
    amount_minor: i64,
    currency: &str,
    status: &str,
    processed_at: Option<&str>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_refunds
           (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
            status, processed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(attempt)
    .bind(provider_refund_id)
    .bind(amount_minor)
    .bind(currency)
    .bind(status)
    .bind(processed_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_review_request(
    pool: &PgPool,
    org: Uuid,
    reservation: Uuid,
    kind: &str,
    created_at: &str,
) -> Uuid {
    let token_hash = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    sqlx::query_scalar(
        "INSERT INTO app.review_requests
           (org_id, reservation_id, kind, token_hash, expires_at, created_at)
         VALUES ($1, $2, $3, $4, $5::timestamptz + interval '30 days', $5::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(kind)
    .bind(token_hash)
    .bind(created_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_review(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    reservation: Uuid,
    request: Uuid,
    overall: i16,
    status: &str,
    submitted_at: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name, overall, cleanliness,
            accuracy, communication, location, value, comment, stay_month, status, hidden_reason,
            hidden_at, submitted_at)
         VALUES ($1, $2, $3, $4, 'Guest', $5, 5, 5, 5, 5, 5, '', '2026-12-01', $6,
                 CASE WHEN $6 = 'hidden' THEN 'Not appropriate' END,
                 CASE WHEN $6 = 'hidden' THEN $7::timestamptz END,
                 $7::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(property)
    .bind(request)
    .bind(overall)
    .bind(status)
    .bind(submitted_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_visitor(pool: &PgPool, org: Uuid) -> Uuid {
    let token_hash = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash) VALUES ($1, $2) RETURNING id",
    )
    .bind(org)
    .bind(token_hash)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_conversation(
    pool: &PgPool,
    org: Uuid,
    visitor: Uuid,
    created_at: &str,
    first_reply_at: Option<&str>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.chat_conversations
           (org_id, visitor_id, created_at, first_staff_reply_at, last_message_at)
         VALUES ($1, $2, $3::timestamptz, $4::timestamptz, $3::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(created_at)
    .bind(first_reply_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_message(
    pool: &PgPool,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    author_kind: &str,
    created_at: &str,
) {
    sqlx::query(
        "INSERT INTO app.chat_messages
           (org_id, conversation_id, seq, author_kind, body, created_at)
         VALUES ($1, $2, $3, $4, 'A message', $5::timestamptz)",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(author_kind)
    .bind(created_at)
    .execute(pool)
    .await
    .unwrap();
}

async fn insert_escalation(pool: &PgPool, org: Uuid, created_at: &str) {
    sqlx::query(
        "INSERT INTO app.chat_escalations (org_id, conversation_count, created_at)
         VALUES ($1, 1, $2::timestamptz)",
    )
    .bind(org)
    .bind(created_at)
    .execute(pool)
    .await
    .unwrap();
}

// ---------------------------------------------------------------------------------------------
// 8. Traffic report
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn traffic_report_matches_the_fixture(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "traffic-owner", "traffic@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let token = token_for(&keys, "traffic-owner", "traffic@analytics.test", "Owner");
    let app = app(analytics_state(pool.clone(), &keys));
    let osu = insert_property(&pool, org, "Osu Garden Flat", Some("osu-garden-flat"), true).await;

    for (day, path, property, referrer, country, device, visitor) in [
        (
            FROM,
            "/homes/osu-garden-flat",
            Some(osu),
            Some("google.com"),
            Some("GH"),
            "mobile",
            hash('a'),
        ),
        (
            FROM,
            "/homes/osu-garden-flat",
            Some(osu),
            Some("google.com"),
            Some("GH"),
            "mobile",
            hash('a'),
        ),
        (FROM, "/", None, None, None, "desktop", hash('b')),
        (
            FROM,
            "/homes/osu-garden-flat/book",
            Some(osu),
            Some("instagram.com"),
            Some("US"),
            "tablet",
            hash('c'),
        ),
        (
            "2026-12-02",
            "/homes/osu-garden-flat",
            Some(osu),
            Some("google.com"),
            Some("GH"),
            "mobile",
            hash('d'),
        ),
    ] {
        seed_event(
            &pool, org, day, path, property, referrer, country, device, visitor,
        )
        .await;
    }

    // Another org's events never leak into the storefront report.
    let outsider = insert_user(&pool, "traffic-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let foreign = insert_property(&pool, other_org, "Foreign", Some("foreign"), true).await;
    seed_event(
        &pool,
        other_org,
        FROM,
        "/homes/foreign",
        Some(foreign),
        Some("google.com"),
        Some("GH"),
        "mobile",
        hash('a'),
    )
    .await;

    let uri = format!("/analytics/traffic?from={FROM}&to={TO}");
    let (status, body) = send(&app, Method::GET, &uri, Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], FROM);
    assert_eq!(body["to"], TO);
    assert_eq!(body["timezone"], "Africa/Accra");
    assert_eq!(body["totals"]["visitors"], 4);
    assert_eq!(body["totals"]["pageViews"], 5);

    assert_eq!(
        body["daily"],
        json!([
            { "date": "2026-12-01", "visitors": 3, "pageViews": 4 },
            { "date": "2026-12-02", "visitors": 1, "pageViews": 1 },
            { "date": "2026-12-03", "visitors": 0, "pageViews": 0 },
        ])
    );
    assert_eq!(
        body["topPages"],
        json!([
            { "path": "/homes/osu-garden-flat", "pageViews": 3, "visitors": 2 },
            { "path": "/", "pageViews": 1, "visitors": 1 },
            { "path": "/homes/osu-garden-flat/book", "pageViews": 1, "visitors": 1 },
        ])
    );
    assert_eq!(
        body["referrers"],
        json!([
            { "host": "google.com", "visitors": 2 },
            { "host": "instagram.com", "visitors": 1 },
            { "host": null, "visitors": 1 },
        ])
    );
    assert_eq!(
        body["countries"],
        json!([
            { "countryCode": "GH", "visitors": 2 },
            { "countryCode": "US", "visitors": 1 },
            { "countryCode": null, "visitors": 1 },
        ])
    );
    assert_eq!(
        body["devices"],
        json!([
            { "device": "mobile", "visitors": 2 },
            { "device": "tablet", "visitors": 1 },
            { "device": "desktop", "visitors": 1 },
        ])
    );
}

// ---------------------------------------------------------------------------------------------
// 9. Properties report
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn properties_report_matches_the_fixture(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "prop-owner", "prop@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let token = token_for(&keys, "prop-owner", "prop@analytics.test", "Owner");
    let app = app(analytics_state(pool.clone(), &keys));

    let osu = insert_property(&pool, org, "Osu Garden Flat", Some("osu-garden-flat"), true).await;
    let labone = insert_property(
        &pool,
        org,
        "Labone Courtyard House",
        Some("labone-courtyard"),
        true,
    )
    .await;
    let draft = insert_property(&pool, org, "Cantonments Penthouse", None, false).await;
    let archived: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, archived_at)
         VALUES ($1, 'Old Cabin', 'old-cabin', now(), now()) RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let osu_listing = insert_listing(&pool, org, osu).await;
    let labone_listing = insert_listing(&pool, org, labone).await;
    let _draft_listing = insert_listing(&pool, org, draft).await;
    let _archived_listing = insert_listing(&pool, org, archived).await;

    for (day, path, property, visitor) in [
        (FROM, "/homes/osu-garden-flat", osu, hash('a')),
        ("2026-12-02", "/homes/osu-garden-flat", osu, hash('b')),
        ("2026-12-03", "/homes/osu-garden-flat", osu, hash('c')),
        (FROM, "/homes/osu-garden-flat/book", osu, hash('a')),
        (FROM, "/homes/labone-courtyard", labone, hash('d')),
        (
            "2026-12-02",
            "/homes/labone-courtyard/book",
            labone,
            hash('d'),
        ),
        (
            "2026-12-02",
            "/homes/labone-courtyard/book",
            labone,
            hash('e'),
        ),
        (FROM, "/homes/old-cabin", archived, hash('f')),
    ] {
        seed_event(
            &pool,
            org,
            day,
            path,
            Some(property),
            None,
            None,
            "desktop",
            visitor,
        )
        .await;
    }

    // Website requests created in range, plus one outside it and one manual stay.
    let _r1 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-12-10",
        "2026-12-12",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;
    let _r2 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "tentative",
        "2026-12-15",
        "2026-12-17",
        "2026-12-01T12:00:00Z",
        None,
        None,
    )
    .await;
    let _r3 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-11-01",
        "2026-11-03",
        "2026-11-01T09:00:00Z",
        Some("2026-11-01T10:00:00Z"),
        Some("2026-11-01T11:00:00Z"),
    )
    .await;
    let _r4 = insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "website",
        "confirmed",
        "2026-12-20",
        "2026-12-22",
        "2026-12-02T09:00:00Z",
        Some("2026-12-02T10:00:00Z"),
        None,
    )
    .await;
    let _m1 = insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "manual",
        "confirmed",
        "2026-12-23",
        "2026-12-25",
        "2026-12-01T09:00:00Z",
        None,
        None,
    )
    .await;

    let outsider = insert_user(&pool, "prop-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let foreign = insert_property(&pool, other_org, "Foreign", Some("foreign"), true).await;
    let foreign_listing = insert_listing(&pool, other_org, foreign).await;
    seed_event(
        &pool,
        other_org,
        FROM,
        "/homes/foreign",
        Some(foreign),
        None,
        None,
        "desktop",
        hash('a'),
    )
    .await;
    let _foreign_stay = insert_stay(
        &pool,
        other_org,
        foreign,
        foreign_listing,
        "website",
        "confirmed",
        "2026-12-10",
        "2026-12-12",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;

    let uri = format!("/analytics/properties?from={FROM}&to={TO}");
    let (status, body) = send(&app, Method::GET, &uri, Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], FROM);
    assert_eq!(body["to"], TO);
    assert_eq!(body["timezone"], "Africa/Accra");
    assert_eq!(
        body["data"],
        json!([
            {
                "propertyId": osu,
                "name": "Osu Garden Flat",
                "kind": "apartment",
                "published": true,
                "views": 3,
                "visitors": 3,
                "bookingStarts": 1,
                "requests": 2,
                "confirmed": 1,
                "paid": 1,
                "conversionPercent": 66.7,
            },
            {
                "propertyId": labone,
                "name": "Labone Courtyard House",
                "kind": "apartment",
                "published": true,
                "views": 1,
                "visitors": 1,
                "bookingStarts": 2,
                "requests": 1,
                "confirmed": 1,
                "paid": 0,
                "conversionPercent": 100.0,
            },
            {
                "propertyId": draft,
                "name": "Cantonments Penthouse",
                "kind": "apartment",
                "published": false,
                "views": 0,
                "visitors": 0,
                "bookingStarts": 0,
                "requests": 0,
                "confirmed": 0,
                "paid": 0,
                "conversionPercent": 0.0,
            },
        ])
    );
}

// ---------------------------------------------------------------------------------------------
// 10. Payments report
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn payments_report_matches_the_fixture(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "pay-owner", "pay@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let token = token_for(&keys, "pay-owner", "pay@analytics.test", "Owner");
    let app = app(analytics_state(pool.clone(), &keys));

    let osu = insert_property(&pool, org, "Osu", Some("osu-garden-flat"), true).await;
    let labone = insert_property(&pool, org, "Labone", Some("labone-courtyard"), true).await;
    let osu_listing = insert_listing(&pool, org, osu).await;
    let labone_listing = insert_listing(&pool, org, labone).await;
    let ghs = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-12-10",
        "2026-12-12",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;
    let ghs2 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-12-12",
        "2026-12-14",
        "2026-12-02T09:00:00Z",
        Some("2026-12-02T10:00:00Z"),
        Some("2026-12-02T11:00:00Z"),
    )
    .await;
    let usd = insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "website",
        "confirmed",
        "2026-12-20",
        "2026-12-22",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;

    let ghs_paid = insert_attempt(
        &pool,
        org,
        ghs,
        "PAY-GHS-1",
        50_000,
        "GHS",
        "paid",
        "2026-12-01T10:00:00Z",
    )
    .await;
    insert_attempt(
        &pool,
        org,
        ghs2,
        "PAY-GHS-2",
        25_000,
        "GHS",
        "paid",
        "2026-12-02T10:00:00Z",
    )
    .await;
    insert_attempt(
        &pool,
        org,
        ghs,
        "PAY-GHS-3",
        40_000,
        "GHS",
        "failed",
        "2026-12-01T12:00:00Z",
    )
    .await;
    insert_attempt(
        &pool,
        org,
        ghs2,
        "PAY-GHS-4",
        40_000,
        "GHS",
        "abandoned",
        "2026-12-02T12:00:00Z",
    )
    .await;
    insert_attempt(
        &pool,
        org,
        ghs,
        "PAY-GHS-5",
        40_000,
        "GHS",
        "initialized",
        "2026-12-03T12:00:00Z",
    )
    .await;
    let usd_paid = insert_attempt(
        &pool,
        org,
        usd,
        "PAY-USD-1",
        10_000,
        "USD",
        "paid",
        "2026-12-01T13:00:00Z",
    )
    .await;
    insert_attempt(
        &pool,
        org,
        usd,
        "PAY-USD-2",
        10_000,
        "USD",
        "failed",
        "2026-12-01T14:00:00Z",
    )
    .await;
    // Outside the range: never counted.
    insert_attempt(
        &pool,
        org,
        ghs2,
        "PAY-GBP-1",
        7_000,
        "GBP",
        "paid",
        "2026-11-30T10:00:00Z",
    )
    .await;

    insert_refund(
        &pool,
        org,
        ghs,
        ghs_paid,
        900_000_001,
        10_000,
        "GHS",
        "processed",
        Some("2026-12-02T09:00:00Z"),
    )
    .await;
    // A pending refund is not processed yet: it is not reported.
    insert_refund(
        &pool,
        org,
        ghs,
        ghs_paid,
        900_000_002,
        5_000,
        "GHS",
        "pending",
        None,
    )
    .await;
    insert_refund(
        &pool,
        org,
        usd,
        usd_paid,
        900_000_003,
        2_000,
        "USD",
        "processed",
        Some("2026-12-03T09:00:00Z"),
    )
    .await;

    // Another org's money never appears.
    let outsider = insert_user(&pool, "pay-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let foreign = insert_property(&pool, other_org, "Foreign", Some("foreign"), true).await;
    let foreign_listing = insert_listing(&pool, other_org, foreign).await;
    let foreign_stay = insert_stay(
        &pool,
        other_org,
        foreign,
        foreign_listing,
        "website",
        "confirmed",
        "2026-12-10",
        "2026-12-12",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;
    let foreign_attempt = insert_attempt(
        &pool,
        other_org,
        foreign_stay,
        "PAY-FOREIGN",
        99_999,
        "GHS",
        "paid",
        "2026-12-01T10:00:00Z",
    )
    .await;
    insert_refund(
        &pool,
        other_org,
        foreign_stay,
        foreign_attempt,
        900_000_004,
        9_999,
        "GHS",
        "processed",
        Some("2026-12-02T09:00:00Z"),
    )
    .await;

    let uri = format!("/analytics/payments?from={FROM}&to={TO}");
    let (status, body) = send(&app, Method::GET, &uri, Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], FROM);
    assert_eq!(body["to"], TO);
    assert_eq!(body["timezone"], "Africa/Accra");
    assert_eq!(
        body["byCurrency"],
        json!([
            {
                "currency": "GHS",
                "successful": { "count": 2, "amountMinor": 75_000 },
                "failed": { "count": 1 },
                "abandoned": { "count": 1 },
                "pending": { "count": 1 },
                "refunded": { "count": 1, "amountMinor": 10_000 },
                "netMinor": 65_000,
            },
            {
                "currency": "USD",
                "successful": { "count": 1, "amountMinor": 10_000 },
                "failed": { "count": 1 },
                "abandoned": { "count": 0 },
                "pending": { "count": 0 },
                "refunded": { "count": 1, "amountMinor": 2_000 },
                "netMinor": 8_000,
            },
        ])
    );
    assert_eq!(
        body["daily"],
        json!([
            { "date": "2026-12-01", "currency": "GHS", "paidMinor": 50_000, "refundedMinor": 0 },
            { "date": "2026-12-01", "currency": "USD", "paidMinor": 10_000, "refundedMinor": 0 },
            { "date": "2026-12-02", "currency": "GHS", "paidMinor": 25_000, "refundedMinor": 10_000 },
            { "date": "2026-12-03", "currency": "USD", "paidMinor": 0, "refundedMinor": 2_000 },
        ])
    );
}

// ---------------------------------------------------------------------------------------------
// 11. Operations report
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn operations_report_matches_the_fixture(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "ops-owner", "ops@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let token = token_for(&keys, "ops-owner", "ops@analytics.test", "Owner");
    let app = app(analytics_state(pool.clone(), &keys));

    let osu = insert_property(&pool, org, "Osu", Some("osu-garden-flat"), true).await;
    let labone = insert_property(&pool, org, "Labone", Some("labone-courtyard"), true).await;
    let osu_listing = insert_listing(&pool, org, osu).await;
    let labone_listing = insert_listing(&pool, org, labone).await;

    // Funnel traffic: three property views by three visitors and two book-start visitors.
    for (day, path, property, visitor) in [
        (FROM, "/homes/osu-garden-flat", osu, hash('a')),
        (FROM, "/homes/labone-courtyard", labone, hash('b')),
        ("2026-12-02", "/homes/osu-garden-flat", osu, hash('c')),
        (FROM, "/homes/osu-garden-flat/book", osu, hash('a')),
        (
            "2026-12-02",
            "/homes/labone-courtyard/book",
            labone,
            hash('c'),
        ),
    ] {
        seed_event(
            &pool,
            org,
            day,
            path,
            Some(property),
            None,
            None,
            "desktop",
            visitor,
        )
        .await;
    }

    let r1 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-12-01",
        "2026-12-03",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;
    let r2 = insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "website",
        "confirmed",
        "2026-12-06",
        "2026-12-07",
        "2026-12-02T09:00:00Z",
        Some("2026-12-02T10:00:00Z"),
        None,
    )
    .await;
    let r3 = insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "website",
        "tentative",
        "2026-12-01",
        "2026-12-02",
        "2026-12-01T12:00:00Z",
        None,
        None,
    )
    .await;
    let r4 = insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "website",
        "checked_out",
        "2026-12-02",
        "2026-12-03",
        "2026-12-03T09:00:00Z",
        Some("2026-12-02T10:00:00Z"),
        None,
    )
    .await;
    // Manual and iCal rows created in range (they add to requestsBySource, not to website requests).
    insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "manual",
        "confirmed",
        "2026-12-10",
        "2026-12-11",
        "2026-12-01T09:00:00Z",
        None,
        None,
    )
    .await;
    insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "manual",
        "confirmed",
        "2026-12-12",
        "2026-12-14",
        "2026-12-02T09:00:00Z",
        None,
        None,
    )
    .await;
    insert_stay(
        &pool,
        org,
        labone,
        labone_listing,
        "ical",
        "confirmed",
        "2026-12-20",
        "2026-12-22",
        "2026-12-01T09:00:00Z",
        None,
        None,
    )
    .await;
    // A cancelled stay and a block: the stay is never booked, the block removes one available night.
    insert_stay(
        &pool,
        org,
        osu,
        osu_listing,
        "manual",
        "cancelled",
        "2026-12-01",
        "2026-12-02",
        "2026-12-01T09:00:00Z",
        None,
        None,
    )
    .await;
    sqlx::query(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, '2026-12-01', '2026-12-02', 'Owner stay')",
    )
    .bind(org)
    .bind(osu)
    .bind(osu_listing)
    .execute(&pool)
    .await
    .unwrap();

    // Revenue in range.
    let ghs = insert_attempt(
        &pool,
        org,
        r1,
        "PAY-OPS-GHS",
        30_000,
        "GHS",
        "paid",
        "2026-12-01T10:00:00Z",
    )
    .await;
    let usd = insert_attempt(
        &pool,
        org,
        r4,
        "PAY-OPS-USD",
        5_000,
        "USD",
        "paid",
        "2026-12-02T10:00:00Z",
    )
    .await;
    insert_refund(
        &pool,
        org,
        r1,
        ghs,
        900_000_101,
        5_000,
        "GHS",
        "processed",
        Some("2026-12-03T09:00:00Z"),
    )
    .await;
    let _ = usd;

    // Reviews: two published (average 4.5) and one hidden in range; one outside.
    let req1 = insert_review_request(&pool, org, r1, "manual", "2026-12-01T12:00:00Z").await;
    let req2 = insert_review_request(&pool, org, r2, "manual", "2026-12-02T12:00:00Z").await;
    let _req3 = insert_review_request(&pool, org, r3, "manual", "2026-11-01T12:00:00Z").await;
    insert_review(
        &pool,
        org,
        osu,
        r1,
        req1,
        5,
        "published",
        "2026-12-01T13:00:00Z",
    )
    .await;
    insert_review(
        &pool,
        org,
        osu,
        r2,
        req2,
        4,
        "published",
        "2026-12-02T13:00:00Z",
    )
    .await;
    let req4 = insert_review_request(&pool, org, r4, "manual", "2026-12-03T12:00:00Z").await;
    insert_review(
        &pool,
        org,
        labone,
        r4,
        req4,
        3,
        "hidden",
        "2026-12-03T13:00:00Z",
    )
    .await;
    let outside_request =
        insert_review_request(&pool, org, r3, "manual", "2026-11-02T12:00:00Z").await;
    let _ = outside_request;

    // Chat: two conversations created in range (first replies at +10 and +20 minutes → median 15),
    // two visitor messages and one staff message; one escalation. One row of each outside range.
    let v1 = insert_visitor(&pool, org).await;
    let v2 = insert_visitor(&pool, org).await;
    let v3 = insert_visitor(&pool, org).await;
    let c1 = insert_conversation(
        &pool,
        org,
        v1,
        "2026-12-01T10:00:00Z",
        Some("2026-12-01T10:10:00Z"),
    )
    .await;
    let c2 = insert_conversation(
        &pool,
        org,
        v2,
        "2026-12-02T10:00:00Z",
        Some("2026-12-02T10:20:00Z"),
    )
    .await;
    let c3 = insert_conversation(
        &pool,
        org,
        v3,
        "2026-11-01T10:00:00Z",
        Some("2026-11-01T10:30:00Z"),
    )
    .await;
    insert_message(&pool, org, c1, 1, "visitor", "2026-12-01T10:00:00Z").await;
    insert_message(&pool, org, c2, 1, "visitor", "2026-12-02T10:00:00Z").await;
    insert_message(&pool, org, c1, 2, "staff", "2026-12-01T10:10:00Z").await;
    insert_message(&pool, org, c3, 1, "visitor", "2026-11-01T10:00:00Z").await;
    insert_escalation(&pool, org, "2026-12-02T11:00:00Z").await;
    insert_escalation(&pool, org, "2026-11-01T11:00:00Z").await;

    // Another org's rows never appear.
    let outsider = insert_user(&pool, "ops-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let foreign = insert_property(&pool, other_org, "Foreign", Some("foreign"), true).await;
    let foreign_listing = insert_listing(&pool, other_org, foreign).await;
    let foreign_stay = insert_stay(
        &pool,
        other_org,
        foreign,
        foreign_listing,
        "website",
        "confirmed",
        "2026-12-01",
        "2026-12-03",
        "2026-12-01T09:00:00Z",
        Some("2026-12-01T10:00:00Z"),
        Some("2026-12-01T11:00:00Z"),
    )
    .await;
    let foreign_attempt = insert_attempt(
        &pool,
        other_org,
        foreign_stay,
        "PAY-FOREIGN-OPS",
        99_999,
        "GHS",
        "paid",
        "2026-12-01T10:00:00Z",
    )
    .await;
    insert_refund(
        &pool,
        other_org,
        foreign_stay,
        foreign_attempt,
        900_000_102,
        9_999,
        "GHS",
        "processed",
        Some("2026-12-02T09:00:00Z"),
    )
    .await;
    let foreign_req = insert_review_request(
        &pool,
        other_org,
        foreign_stay,
        "manual",
        "2026-12-01T12:00:00Z",
    )
    .await;
    insert_review(
        &pool,
        other_org,
        foreign,
        foreign_stay,
        foreign_req,
        1,
        "published",
        "2026-12-01T13:00:00Z",
    )
    .await;
    let fv = insert_visitor(&pool, other_org).await;
    let fc = insert_conversation(
        &pool,
        other_org,
        fv,
        "2026-12-01T10:00:00Z",
        Some("2026-12-01T10:40:00Z"),
    )
    .await;
    insert_message(&pool, other_org, fc, 1, "visitor", "2026-12-01T10:00:00Z").await;
    insert_escalation(&pool, other_org, "2026-12-01T11:00:00Z").await;
    seed_event(
        &pool,
        other_org,
        FROM,
        "/homes/foreign",
        Some(foreign),
        None,
        None,
        "desktop",
        hash('a'),
    )
    .await;

    let uri = format!("/analytics/operations?from={FROM}&to={TO}");
    let (status, body) = send(&app, Method::GET, &uri, Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], FROM);
    assert_eq!(body["to"], TO);
    assert_eq!(body["timezone"], "Africa/Accra");
    assert_eq!(
        body["funnel"],
        json!({
            "propertyViews": 3,
            "bookingStarts": 2,
            "requests": 4,
            "confirmed": 3,
            "paid": 1,
            "completed": 1,
        })
    );
    assert_eq!(
        body["requestsBySource"],
        json!([
            { "source": "website", "count": 4 },
            { "source": "manual", "count": 3 },
            { "source": "ical", "count": 1 },
        ])
    );
    // Two non-archived properties × 3 days = 6 capacity; four booked nights and one blocked night.
    assert_eq!(
        body["occupancy"],
        json!({ "bookedNights": 4, "availableNights": 5, "percent": 66.7 })
    );
    assert_eq!(
        body["revenue"],
        json!([
            { "currency": "GHS", "paidMinor": 30_000, "refundedMinor": 5_000, "netMinor": 25_000 },
            { "currency": "USD", "paidMinor": 5_000, "refundedMinor": 0, "netMinor": 5_000 },
        ])
    );
    assert_eq!(
        body["reviews"],
        json!({
            "submitted": 3,
            "published": 2,
            "hidden": 1,
            "average": 4.5,
            "requestsSent": 3,
        })
    );
    assert_eq!(
        body["chat"],
        json!({
            "conversations": 2,
            "visitorMessages": 2,
            "staffMessages": 1,
            "medianFirstReplyMinutes": 15,
            "escalations": 1,
        })
    );
}

// ---------------------------------------------------------------------------------------------
// 12. Retention job
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn purge_job_deletes_old_events_and_salts_and_writes_one_audit_row(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "purge-owner", "purge@analytics.test", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let state = analytics_state(pool.clone(), &keys);

    let today: Date = sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Africa/Accra')::date")
        .fetch_one(&pool)
        .await
        .unwrap();
    for (day, value) in [
        (today, 'a'),
        (today - time::Duration::days(395), 'b'),
        (today - time::Duration::days(396), 'c'),
    ] {
        seed_event(
            &pool,
            org,
            &date_string(day),
            "/",
            None,
            None,
            None,
            "desktop",
            hash(value),
        )
        .await;
    }
    let other_org = insert_other_org(
        &pool,
        insert_user(&pool, "purge-other", "other@elsewhere.test", "Esi").await,
        "Elsewhere",
    )
    .await;
    seed_event(
        &pool,
        other_org,
        &date_string(today - time::Duration::days(396)),
        "/",
        None,
        None,
        None,
        "desktop",
        hash('d'),
    )
    .await;

    // Salts: today's, the two-day-old one (kept) and the three-day-old one (deleted).
    for (day, byte) in [
        (today, 0x11_u8),
        (today - time::Duration::days(2), 0x22),
        (today - time::Duration::days(3), 0x33),
    ] {
        sqlx::query("INSERT INTO app.analytics_salts (day, salt) VALUES ($1, $2)")
            .bind(day)
            .bind(vec![byte; 32])
            .execute(&pool)
            .await
            .unwrap();
    }

    let job = superhost::features::analytics::jobs::PurgeJob;
    let context = JobContext {
        state: &state,
        pool: &pool,
        started_at: OffsetDateTime::now_utc(),
    };
    let processed = job
        .run(context, Instant::now() + Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(processed, 2, "one old event and one old salt");

    // The 395-day-old event, the two-day-old salt and another org's event are kept.
    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.analytics_events WHERE org_id = $1")
            .bind(org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, 2);
    let foreign: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.analytics_events WHERE org_id = $1")
            .bind(other_org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(foreign, 1);
    let salts: Vec<Date> = sqlx::query_scalar("SELECT day FROM app.analytics_salts ORDER BY day")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        salts,
        vec![today - time::Duration::days(2), today],
        "the two-day-old salt is kept, the three-day-old one is deleted"
    );

    // Exactly one summary audit row, actor null, with the counts.
    let audits: Vec<(Option<Uuid>, String, String, Value)> = sqlx::query_as(
        "SELECT actor_user_id, action, entity_type, changes
           FROM app.audit_log WHERE org_id = $1 ORDER BY id",
    )
    .bind(org)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].0, None);
    assert_eq!(audits[0].1, "retention.purge");
    assert_eq!(audits[0].2, "analytics");
    assert_eq!(audits[0].3["after"]["events"], 1);
    assert_eq!(audits[0].3["after"]["salts"], 1);

    // A second run deletes nothing and still writes its one row ("per job run per org").
    let context = JobContext {
        state: &state,
        pool: &pool,
        started_at: OffsetDateTime::now_utc(),
    };
    assert_eq!(
        job.run(context, Instant::now() + Duration::from_secs(10))
            .await
            .unwrap(),
        0
    );
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE org_id = $1")
        .bind(org)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 2);
}

#[sqlx::test]
async fn the_registry_carries_the_analytics_purge_job(pool: PgPool) {
    let _ = pool;
    let jobs = superhost::jobs::registry::jobs();
    let job = jobs
        .iter()
        .find(|job| job.name() == "analytics.purge")
        .expect("analytics.purge is registered");
    assert_eq!(job.cadence(), Cadence::Daily);
}

#[sqlx::test]
async fn ingest_without_a_storefront_stores_nothing_and_still_answers_204(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(analytics_state(pool.clone(), &keys));

    let (status, body) = beacon(&app, &View::default()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);
    assert_eq!(event_count(&pool).await, 0);
    // No salt is created either: nothing can be attributed to an org.
    let salts: i64 = sqlx::query_scalar("SELECT count(*) FROM app.analytics_salts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(salts, 0);
}
