// Integration tests: an unwrap or expect failure is the test failure.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode};
use common::{
    TestKeys, add_member, app, insert_org, insert_user, send, state_with_db, token_for,
    verify_email,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::notifications::events::{Event, Vars, render};
use superhost::features::notifications::fanout::{self, Emit, Recipients};
use superhost::features::notifications::service::{
    BookingEvent, BookingEventKind, Context, send_booking,
};
use superhost::state::AppState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

const WEB_URL: &str = "https://www.ebaarhomes.test";
const ADMIN_URL: &str = "https://admin.ebaarhomes.test";
const APP_ID: &str = "7f1d2c3a-4b5e-4f60-8a71-92b3c4d5e6f7";
const ADMIN_APP_ID: &str = "1a2b3c4d-5e6f-4071-8293-a4b5c6d7e8f9";
const ONESIGNAL_KEY: &str = "os_v2_app_example_KEYVALUE_123456789";
const ADMIN_KEY: &str = "os_v2_app_admin_KEYVALUE_987654321";
const CLOSED: &str = "http://127.0.0.1:9";

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

#[derive(Default)]
struct Policy {
    fail_for: Vec<String>,
    silent_for: Vec<String>,
}

type Seen = Vec<(String, Value)>;

struct StandIn {
    base: String,
    seen: Arc<Mutex<Seen>>,
    policy: Arc<Mutex<Policy>>,
}

async fn stand_in() -> StandIn {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let policy = Arc::new(Mutex::new(Policy::default()));
    let (seen_loop, policy_loop) = (Arc::clone(&seen), Arc::clone(&policy));
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = vec![0_u8; 65_536];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let body: Value = request
                .split("\r\n\r\n")
                .nth(1)
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or(Value::Null);
            let subs: Vec<String> = body["include_subscription_ids"]
                .as_array()
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| id.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let (status, answer) = {
                let policy = policy_loop.lock().unwrap();
                if subs.iter().any(|id| policy.fail_for.contains(id)) {
                    ("500 Internal Server Error", json!({ "errors": ["boom"] }))
                } else if subs.iter().any(|id| policy.silent_for.contains(id)) {
                    ("200 OK", json!({ "id": "" }))
                } else {
                    ("200 OK", json!({ "id": Uuid::new_v4().to_string() }))
                }
            };
            seen_loop.lock().unwrap().push((request, body));
            let text = answer.to_string();
            let response = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                text.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
        }
    });
    StandIn { base, seen, policy }
}

struct World {
    keys: TestKeys,
    pool: PgPool,
    state: AppState,
    org: Uuid,
    owner: Uuid,
    admin: Uuid,
    manager: Uuid,
    support: Uuid,
    cleaner: Uuid,
    guest_a: Uuid,
    guest_b: Uuid,
}

async fn world(pool: PgPool, onesignal: &str) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "ev-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes Limited").await;
    let admin = insert_user(&pool, "ev-admin", "admin@ebaarhomes.test", "Ama").await;
    add_member(&pool, org, admin, "admin").await;
    let manager = insert_user(&pool, "ev-manager", "manager@ebaarhomes.test", "Mensah").await;
    add_member(&pool, org, manager, "manager").await;
    let support = insert_user(&pool, "ev-support", "support@ebaarhomes.test", "Sena").await;
    add_member(&pool, org, support, "support").await;
    let cleaner = insert_user(&pool, "ev-cleaner", "cleaner@ebaarhomes.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let guest_a = insert_user(&pool, "ev-guest-a", "guest-a@guest.test", "Ama Mensah").await;
    let guest_b = insert_user(&pool, "ev-guest-b", "guest-b@guest.test", "Kojo Boateng").await;
    verify_email(&pool, guest_a).await;
    verify_email(&pool, guest_b).await;
    let endpoints = ProviderEndpoints {
        plunk: CLOSED.to_owned(),
        appstract_sms: CLOSED.to_owned(),
        onesignal: onesignal.to_owned(),
        paystack: CLOSED.to_owned(),
    };
    let state = state_with_db(pool.clone(), &keys)
        .with_encryption_key(Some(master_key()))
        .with_provider_endpoints(endpoints);
    World {
        keys,
        pool,
        state,
        org,
        owner,
        admin,
        manager,
        support,
        cleaner,
        guest_a,
        guest_b,
    }
}

impl World {
    fn ctx(&self) -> Context<'_> {
        Context {
            db: &self.pool,
            registry: &self.state.providers,
            endpoints: &self.state.provider_endpoints,
            app_env: "test",
            admin_url: Some(ADMIN_URL),
            web_url: Some(WEB_URL),
            pepper: "test-pepper",
        }
    }

    fn owner_token(&self) -> String {
        token_for(&self.keys, "ev-owner", "owner@ebaarhomes.test", "Owen")
    }

    async fn configure_push(&self, admin: bool, push_on: bool) {
        let router = app(self.state.clone());
        let config = json!({
            "appId": APP_ID,
            "adminAppId": if admin { json!(ADMIN_APP_ID) } else { Value::Null },
            "emailFromAddress": "bookings@ebaarhomes.com",
            "emailFromName": "Ebaar Homes",
            "emailReplyTo": null,
            "smsFrom": null,
            "smsFromOtp": null
        });
        let secrets = if admin {
            json!({ "apiKey": ONESIGNAL_KEY, "adminApiKey": ADMIN_KEY })
        } else {
            json!({ "apiKey": ONESIGNAL_KEY })
        };
        let (status, body) = send(
            &router,
            Method::PUT,
            "/integrations/onesignal",
            Some(&self.owner_token()),
            Some(self.org),
            Some(json!({ "config": config, "secrets": secrets, "enabled": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "OneSignal saved: {body}");
        self.set_push(&router, push_on).await;
    }

    async fn set_push(&self, router: &axum::Router, push_on: bool) {
        let (status, body) = send(
            router,
            Method::PUT,
            "/notifications/settings",
            Some(&self.owner_token()),
            Some(self.org),
            Some(json!({
                "emailProvider": "plunk",
                "ghanaSmsProvider": "appstract_sms",
                "fallbackEnabled": true,
                "internationalSms": { "enabled": false, "dailyCap": 100, "countryPrefixes": ["+44", "+1"] },
                "otp": { "viaOnesignal": false, "internationalEnabled": false },
                "pushEnabled": push_on
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "settings saved: {body}");
    }

    async fn subscribe(&self, user: Uuid, surface: &str, subscription: &str) {
        sqlx::query(
            "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id, last_seen_at)
             VALUES ($1, $2, $3, $4, now())",
        )
        .bind(self.org)
        .bind(user)
        .bind(surface)
        .bind(subscription)
        .execute(&self.pool)
        .await
        .expect("subscribe");
    }

    async fn prefer(&self, user: Uuid, audience: &str, topic: &str, channel: &str, enabled: bool) {
        sqlx::query(
            "INSERT INTO app.notification_preferences (user_id, org_id, audience, topic, channel, enabled)
             VALUES ($1, $2, $3, $4, $5::app.notification_channel, $6)
             ON CONFLICT (user_id, org_id, audience, topic, channel)
             DO UPDATE SET enabled = EXCLUDED.enabled",
        )
        .bind(user)
        .bind(self.org)
        .bind(audience)
        .bind(topic)
        .bind(channel)
        .bind(enabled)
        .execute(&self.pool)
        .await
        .expect("preference");
    }

    async fn feed_rows(&self, user: Uuid, audience: &str, event: Option<&str>) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.notifications
              WHERE org_id = $1 AND user_id = $2 AND audience = $3
                AND ($4::text IS NULL OR event = $4)",
        )
        .bind(self.org)
        .bind(user)
        .bind(audience)
        .bind(event)
        .fetch_one(&self.pool)
        .await
        .expect("feed rows")
    }

    async fn push_log_rows(&self, status: Option<&str>) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.notification_log
              WHERE org_id = $1 AND channel = 'push' AND ($2::text IS NULL OR status::text = $2)",
        )
        .bind(self.org)
        .bind(status)
        .fetch_one(&self.pool)
        .await
        .expect("push log rows")
    }

    async fn is_revoked(&self, subscription: &str) -> bool {
        sqlx::query_scalar(
            "SELECT revoked_at IS NOT NULL FROM app.push_subscriptions WHERE subscription_id = $1",
        )
        .bind(subscription)
        .fetch_one(&self.pool)
        .await
        .expect("revoked")
    }
}

async fn seed_reservation(w: &World, booking_ref: &str) -> Uuid {
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Labadi Garden Flat', 'labadi-garden-flat', now(), 'Accra', 'Greater Accra', 'Labadi',
             '4 Beach Road', 'GA-456', 4, 2, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Labadi Garden Flat', 95000, 'GHS', 'active', $3)
         RETURNING id",
    )
    .bind(w.org)
    .bind(property)
    .bind(token)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO app.reservations
             (org_id, property_id, listing_id, source, status, guest_name, guest_email,
              guest_user_id, guest_count, check_in, check_out, total_minor, currency, booking_ref, created_by)
         VALUES ($1, $2, $3, 'website', 'confirmed', 'Ama Mensah', 'guest-a@guest.test',
                 $4, 2, current_date + 12, current_date + 15, 285000, 'GHS', $5, $6)
         RETURNING id",
    )
    .bind(w.org)
    .bind(property)
    .bind(listing)
    .bind(w.guest_a)
    .bind(booking_ref)
    .bind(w.owner)
    .fetch_one(&w.pool)
    .await
    .unwrap()
}

fn vars() -> Vars {
    Vars {
        reference: "EB-7K2P9Q".to_owned(),
        property_name: "Labadi Garden Flat".to_owned(),
        stay_dates: "12–15 Dec 2026".to_owned(),
        reservation_id: Uuid::nil().to_string(),
        hold_hours: "24".to_owned(),
        guest_count: "2".to_owned(),
        ..Vars::default()
    }
}

fn emit_of(org: Uuid, event: Event, entity: Uuid, vars: Vars) -> Emit {
    Emit {
        org_id: org,
        event,
        entity,
        reservation_id: None,
        vars,
    }
}

fn named_subscriptions(seen: &Seen) -> Vec<String> {
    seen.iter()
        .flat_map(|(_, body)| {
            body["include_subscription_ids"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn one_recipients_event_reaches_only_their_feed_and_subscriptions(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;
    let guest_b_sub = Uuid::new_v4().to_string();
    w.subscribe(w.guest_b, "web", &guest_b_sub).await;

    let ctx = w.ctx();
    let emit = emit_of(
        w.org,
        Event::BookingRequested,
        Uuid::new_v4(),
        Vars {
            reference: "EB-7K2P9Q".to_owned(),
            ..vars()
        },
    );
    fanout::emit(&ctx, Recipients::Guest(w.guest_a), &emit).await;

    assert_eq!(w.feed_rows(w.guest_a, "guest", None).await, 1);
    assert_eq!(w.feed_rows(w.guest_b, "guest", None).await, 0);
    let seen = stand.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "one request for one recipient");
    assert!(
        !named_subscriptions(&seen).contains(&guest_b_sub),
        "another guest's subscription is never named"
    );
}

#[sqlx::test]
async fn a_push_opt_out_sends_nothing_and_writes_no_push_row(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;
    w.prefer(w.guest_a, "guest", "bookings", "push", false)
        .await;

    let ctx = w.ctx();
    let emit = emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars());
    fanout::emit(&ctx, Recipients::Guest(w.guest_a), &emit).await;

    assert!(
        stand.seen.lock().unwrap().is_empty(),
        "an opted-out push is never sent"
    );
    assert_eq!(w.push_log_rows(None).await, 0, "and writes no push row");
    // `providers.md` §14.2 and §16.3: the in-app feed is always written for a user recipient; only push is
    // controlled by the preference. The card's wording ("no in-app row") is not followed here; see requests-L13.md.
    assert_eq!(w.feed_rows(w.guest_a, "guest", None).await, 1);
}

#[sqlx::test]
async fn a_disabled_preference_never_blocks_the_locked_guest_booking_email(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    // The row is written directly: the API refuses to change this pair (`api.md` §32.7).
    w.prefer(w.guest_a, "guest", "bookings", "email", false)
        .await;
    // The org's notification settings exist, as they do for the storefront; push stays off.
    let router = app(w.state.clone());
    w.set_push(&router, false).await;

    let reservation_id = seed_reservation(&w, "EB-7K2P9Q").await;
    let ctx = w.ctx();
    let event = BookingEvent {
        kind: BookingEventKind::Requested,
        org_id: w.org,
        reservation_id,
        reference: "EB-7K2P9Q",
        property_name: "Labadi Garden Flat",
        check_in: time::macros::date!(2026 - 12 - 12),
        check_out: time::macros::date!(2026 - 12 - 15),
        nights: 3,
        guest_count: 2,
        guest_name: "Ama Mensah",
        guest_user_id: w.guest_a,
        total_minor: 285_000,
        currency: "GHS",
        reason: "",
        cancelled_by: "",
        address_line1: "",
        city: "",
        check_in_time: "15:00",
        check_out_time: "11:00",
    };
    send_booking(&ctx, &event).await;
    let sent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_log
          WHERE org_id = $1 AND template = 'booking_requested_guest'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(sent, 1, "the locked booking email is still attempted");
    assert_eq!(
        w.feed_rows(w.guest_a, "guest", Some("booking.requested"))
            .await,
        1
    );
}

#[test]
fn a_push_text_carries_no_contact_detail_code_or_amount() {
    for event in Event::ALL {
        let rendered = render(event, &vars()).expect("the clean variables render");
        let push = rendered.push_body.clone().unwrap_or_default();
        for text in [
            rendered.title.as_str(),
            rendered.body.as_str(),
            push.as_str(),
        ] {
            assert!(!text.contains('@'), "{event:?}: an address in {text:?}");
            assert!(!text.contains('+'), "{event:?}: a plus sign in {text:?}");
            assert!(
                !text.to_lowercase().contains("code"),
                "{event:?}: a code in {text:?}"
            );
            assert!(
                !text.to_lowercase().contains("wi-fi"),
                "{event:?}: a Wi-Fi word in {text:?}"
            );
            assert!(
                !text.to_lowercase().contains("token"),
                "{event:?}: a token in {text:?}"
            );
            let chars: Vec<char> = text.chars().collect();
            assert!(
                chars
                    .windows(9)
                    .all(|run| !run.iter().all(char::is_ascii_digit)),
                "{event:?}: a nine-digit run in {text:?}"
            );
        }
        assert!(
            push.chars().count() <= 140,
            "{event:?}: the push body is cut to 140 characters"
        );
    }
    // Amounts never reach a push text (AGENTS.md section 7), though the in-app body may carry one.
    for event in [Event::StaffPaymentReceived, Event::StaffSmsBalanceLow] {
        let mut hostile = vars();
        hostile.amount = "GHS 2,850.00".to_owned();
        hostile.balance = "3.50".to_owned();
        hostile.currency = "GHS".to_owned();
        let rendered = render(event, &hostile).expect("renders");
        let push = rendered.push_body.expect("this event is pushed");
        assert!(
            !push.contains("2,850"),
            "{event:?}: an amount in the push text"
        );
        assert!(
            !push.contains("3.50"),
            "{event:?}: a balance in the push text"
        );
        assert!(
            !push.contains("GHS"),
            "{event:?}: a currency amount in the push text"
        );
    }
}

#[test]
fn a_variable_that_carries_a_contact_detail_is_refused_not_sent() {
    for hostile in ["kwame@example.com", "+233241234567", "0241234567890"] {
        let mut bad = vars();
        bad.property_name = hostile.to_owned();
        assert!(
            render(Event::BookingRequested, &bad).is_err(),
            "a text carrying {hostile:?} is refused"
        );
    }
}

#[test]
fn the_fanout_makes_no_provider_call_of_its_own() {
    let source = include_str!("../src/features/notifications/fanout.rs");
    assert!(
        !source.contains("OneSignalClient"),
        "fanout names no provider client"
    );
    assert!(!source.contains("reqwest"), "fanout names no HTTP client");
    assert!(
        !source.contains("send_push("),
        "fanout calls no sender directly"
    );
    assert!(
        source.contains("deliver_push"),
        "fanout sends a push through dispatch"
    );
}

#[sqlx::test]
async fn a_failed_push_for_one_recipient_does_not_block_the_others(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(true, true).await;
    let failing = Uuid::new_v4().to_string();
    let healthy = Uuid::new_v4().to_string();
    stand.policy.lock().unwrap().fail_for.push(failing.clone());
    w.subscribe(w.admin, "admin", &failing).await;
    w.subscribe(w.manager, "admin", &healthy).await;

    let ctx = w.ctx();
    let emit = emit_of(w.org, Event::StaffBookingRequested, Uuid::new_v4(), vars());
    fanout::emit(&ctx, Recipients::Staff, &emit).await;

    assert_eq!(
        w.feed_rows(w.admin, "staff", None).await,
        1,
        "the failing one keeps its row"
    );
    assert_eq!(
        w.feed_rows(w.manager, "staff", None).await,
        1,
        "the healthy one keeps its row"
    );
    assert!(named_subscriptions(&stand.seen.lock().unwrap()).contains(&healthy));
    assert_eq!(w.push_log_rows(Some("sent")).await, 1);
    assert_eq!(w.push_log_rows(Some("failed")).await, 1);
}

#[sqlx::test]
async fn a_guest_never_gets_a_staff_event_and_staff_never_get_a_guest_event(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    let ctx = w.ctx();
    fanout::emit(
        &ctx,
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::StaffBookingRequested, Uuid::new_v4(), vars()),
    )
    .await;
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(w.org, Event::BookingRequested, Uuid::new_v4(), vars()),
    )
    .await;

    assert_eq!(
        w.feed_rows(w.guest_a, "guest", None).await,
        0,
        "no staff event reaches a guest"
    );
    assert_eq!(
        w.feed_rows(w.owner, "staff", None).await,
        0,
        "no guest event reaches staff"
    );
    assert!(stand.seen.lock().unwrap().is_empty());
}

#[sqlx::test]
async fn support_never_gets_payment_or_account_events(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    let ctx = w.ctx();
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(w.org, Event::StaffPaymentReceived, Uuid::new_v4(), vars()),
    )
    .await;
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(w.org, Event::StaffSmsBalanceLow, Uuid::new_v4(), vars()),
    )
    .await;

    assert_eq!(
        w.feed_rows(w.support, "staff", None).await,
        0,
        "support gets no payment or account event"
    );
    assert_eq!(
        w.feed_rows(w.cleaner, "staff", None).await,
        0,
        "cleaners get no staff event"
    );
    assert_eq!(
        w.feed_rows(w.admin, "staff", Some("staff.payment_received"))
            .await,
        1,
        "admins do"
    );
    assert_eq!(
        w.feed_rows(w.owner, "staff", Some("staff.sms_balance_low"))
            .await,
        1,
        "owners do"
    );
    assert_eq!(
        w.feed_rows(w.admin, "staff", Some("staff.sms_balance_low"))
            .await,
        0,
        "admins do not get account events"
    );
}

#[sqlx::test]
async fn a_retried_emit_adds_no_second_in_app_row_or_push(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;

    let ctx = w.ctx();
    let entity = Uuid::new_v4();
    let emit = emit_of(w.org, Event::BookingDeclined, entity, vars());
    fanout::emit(&ctx, Recipients::Guest(w.guest_a), &emit).await;
    fanout::emit(&ctx, Recipients::Guest(w.guest_a), &emit).await;

    assert_eq!(
        w.feed_rows(w.guest_a, "guest", Some("booking.declined"))
            .await,
        1
    );
    assert_eq!(
        stand.seen.lock().unwrap().len(),
        1,
        "a retry sends no second push"
    );
}

#[sqlx::test]
async fn push_is_skipped_with_no_log_row_when_push_is_off(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, false).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars()),
    )
    .await;

    assert!(stand.seen.lock().unwrap().is_empty());
    assert_eq!(w.push_log_rows(None).await, 0);
    assert_eq!(w.feed_rows(w.guest_a, "guest", None).await, 1);
}

#[sqlx::test]
async fn push_is_skipped_with_no_log_row_when_onesignal_is_not_live(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    // Push is switched on, but OneSignal has no saved configuration, so it is not live.
    let router = app(w.state.clone());
    w.set_push(&router, true).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars()),
    )
    .await;

    assert!(stand.seen.lock().unwrap().is_empty());
    assert_eq!(w.push_log_rows(None).await, 0);
    assert_eq!(w.feed_rows(w.guest_a, "guest", None).await, 1);
}

#[sqlx::test]
async fn push_is_skipped_with_no_log_row_without_an_active_subscription(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars()),
    )
    .await;

    assert!(stand.seen.lock().unwrap().is_empty());
    assert_eq!(w.push_log_rows(None).await, 0);
}

#[sqlx::test]
async fn a_failing_push_never_fails_the_business_action(pool: PgPool) {
    // The OneSignal host is closed: the push fails as a network error, and the emit still returns.
    let w = world(pool, CLOSED).await;
    w.configure_push(false, true).await;
    w.subscribe(w.guest_a, "web", &Uuid::new_v4().to_string())
        .await;

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars()),
    )
    .await;

    assert_eq!(
        w.feed_rows(w.guest_a, "guest", None).await,
        1,
        "the in-app row is still written"
    );
    assert_eq!(
        w.push_log_rows(Some("failed")).await,
        1,
        "and the push is recorded as failed"
    );
}

#[sqlx::test]
async fn a_not_subscribed_answer_fails_the_push_and_revokes_the_listed_subscriptions(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;
    let gone = Uuid::new_v4().to_string();
    stand.policy.lock().unwrap().silent_for.push(gone.clone());
    w.subscribe(w.guest_a, "web", &gone).await;

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(w.org, Event::BookingConfirmed, Uuid::new_v4(), vars()),
    )
    .await;

    assert_eq!(w.push_log_rows(Some("failed")).await, 1);
    let error: String = sqlx::query_scalar(
        "SELECT a.error_code FROM app.notification_attempts a
           JOIN app.notification_log l ON l.id = a.log_id
          WHERE l.org_id = $1 AND l.channel = 'push'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(error, "onesignal.not_subscribed");
    assert!(
        w.is_revoked(&gone).await,
        "the listed subscription is revoked"
    );
}

#[sqlx::test]
async fn a_staff_push_uses_the_admin_app_and_its_own_key(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(true, true).await;
    w.subscribe(w.admin, "admin", &Uuid::new_v4().to_string())
        .await;

    fanout::emit(
        &w.ctx(),
        Recipients::Staff,
        &emit_of(w.org, Event::StaffBookingRequested, Uuid::new_v4(), vars()),
    )
    .await;

    let seen = stand.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    let (head, body) = &seen[0];
    assert_eq!(body["app_id"], json!(ADMIN_APP_ID), "the admin app id");
    assert!(
        head.contains(&format!("Key {ADMIN_KEY}")),
        "the admin key, not the website key"
    );
    assert!(!head.contains(ONESIGNAL_KEY));
}

#[sqlx::test]
async fn a_push_links_under_the_web_url_and_names_at_most_ten_subscriptions(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(false, true).await;
    let mut ids = Vec::new();
    for minutes in 0..11 {
        let id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id, last_seen_at)
             VALUES ($1, $2, 'web', $3, now() - make_interval(mins => $4))",
        )
        .bind(w.org)
        .bind(w.guest_a)
        .bind(&id)
        .bind(minutes)
        .execute(&w.pool)
        .await
        .unwrap();
        ids.push(id);
    }

    fanout::emit(
        &w.ctx(),
        Recipients::Guest(w.guest_a),
        &emit_of(
            w.org,
            Event::BookingRequested,
            Uuid::new_v4(),
            Vars {
                reference: "EB-7K2P9Q".to_owned(),
                ..vars()
            },
        ),
    )
    .await;

    let seen = stand.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    let body = &seen[0].1;
    let named = body["include_subscription_ids"].as_array().unwrap();
    assert_eq!(named.len(), 10, "at most ten subscriptions");
    assert!(!named.contains(&json!(ids[10])), "the oldest is left out");
    assert_eq!(body["url"], json!(format!("{WEB_URL}/bookings/EB-7K2P9Q")));
    assert!(body["headings"]["en"].as_str().unwrap().chars().count() <= 60);
    assert!(body["contents"]["en"].as_str().unwrap().chars().count() <= 140);
}

#[sqlx::test]
async fn the_payment_push_to_staff_carries_no_amount(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    w.configure_push(true, true).await;
    w.subscribe(w.admin, "admin", &Uuid::new_v4().to_string())
        .await;
    let mut amounts = vars();
    amounts.amount = "GHS 2,850.00".to_owned();

    fanout::emit(
        &w.ctx(),
        Recipients::Staff,
        &emit_of(w.org, Event::StaffPaymentReceived, Uuid::new_v4(), amounts),
    )
    .await;

    let seen = stand.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    let text = seen[0].1.to_string();
    assert!(
        !text.contains("2,850"),
        "the amount is kept out of the push"
    );
    assert!(!text.contains("GHS"), "and so is the currency amount");
    assert_eq!(
        w.feed_rows(w.admin, "staff", Some("staff.payment_received"))
            .await,
        1
    );
}

#[sqlx::test]
async fn balance_low_is_raised_at_most_once_in_six_hours(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    let ctx = w.ctx();
    // An older warning, seven hours ago, does not close the window.
    sqlx::query(
        "INSERT INTO app.notifications
             (org_id, user_id, audience, event, title, body, created_at)
         VALUES ($1, $2, 'staff', 'staff.sms_balance_low', 'SMS balance is low', '', now() - interval '7 hours')",
    )
    .bind(w.org)
    .bind(w.owner)
    .execute(&w.pool)
    .await
    .unwrap();
    let balance = Vars {
        balance: "3.50".to_owned(),
        currency: "GHS".to_owned(),
        ..vars()
    };
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(
            w.org,
            Event::StaffSmsBalanceLow,
            Uuid::new_v4(),
            balance.clone(),
        ),
    )
    .await;
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(w.org, Event::StaffSmsBalanceLow, Uuid::new_v4(), balance),
    )
    .await;

    assert_eq!(
        w.feed_rows(w.owner, "staff", Some("staff.sms_balance_low"))
            .await,
        2,
        "the old warning and one new one; the second new one is held back"
    );
}

#[sqlx::test]
async fn sender_id_updates_go_to_owners_only(pool: PgPool) {
    let stand = stand_in().await;
    let w = world(pool, &stand.base).await;
    let ctx = w.ctx();
    let sender = Vars {
        sender_name: "EbaarHomes".to_owned(),
        sender_status: "rejected".to_owned(),
        rejection_reason: "The name is reserved.".to_owned(),
        ..vars()
    };
    fanout::emit(
        &ctx,
        Recipients::Staff,
        &emit_of(w.org, Event::StaffSenderIdUpdated, Uuid::new_v4(), sender),
    )
    .await;

    assert_eq!(
        w.feed_rows(w.owner, "staff", Some("staff.sender_id_updated"))
            .await,
        1
    );
    assert_eq!(w.feed_rows(w.admin, "staff", None).await, 0);
    assert_eq!(w.feed_rows(w.manager, "staff", None).await, 0);
}
