// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use time::{Duration as TimeDuration, OffsetDateTime};
use uuid::Uuid;

const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    other_org: Uuid,
    other_log: Uuid,
}

async fn staff(
    pool: &PgPool,
    keys: &TestKeys,
    org: Uuid,
    sub: &str,
    name: &str,
    role: &str,
) -> String {
    let email = format!("{sub}@ebaarhomes.test");
    let user = insert_user(pool, sub, &email, name).await;
    add_member(pool, org, user, role).await;
    token_for(keys, sub, &email, name)
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let admin = staff(&pool, &keys, org, "sub-admin", "Ama", "admin").await;
    let manager = staff(&pool, &keys, org, "sub-manager", "Mina", "manager").await;
    let support = staff(&pool, &keys, org, "sub-support", "Sena", "support").await;
    let cleaner = staff(&pool, &keys, org, "sub-cleaner", "Kofi", "cleaner").await;
    let maintenance = staff(&pool, &keys, org, "sub-maint", "Yaw", "maintenance").await;
    let other_owner = insert_user(&pool, "sub-other", "other@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, other_owner, "Elsewhere").await;
    let other_log: Uuid = sqlx::query_scalar(
        "INSERT INTO app.notification_log (org_id, channel, provider, template, recipient_masked, recipient_hash, status)
         VALUES ($1, 'email', 'log', 'otp_email', 'z***@elsewhere.test', 'zz', 'logged') RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&pool)
    .await
    .unwrap();
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        keys,
        pool,
        org,
        admin,
        manager,
        support,
        cleaner,
        maintenance,
        other_org,
        other_log,
    }
}

fn app_for(world: &World) -> Router {
    let state = state_with_db(world.pool.clone(), &world.keys)
        .with_app_env("development")
        .with_internal_token(Some(INTERNAL))
        .with_admin_url(Some("https://app.example.test"))
        .with_encryption_key(Some(EncryptionKey::from_bytes([0x5a; 32])))
        .with_provider_endpoints(ProviderEndpoints {
            plunk: "http://127.0.0.1:9".to_owned(),
            appstract_sms: "http://127.0.0.1:9".to_owned(),
            onesignal: "http://127.0.0.1:9".to_owned(),
            paystack: "http://127.0.0.1:9".to_owned(),
        });
    app(state)
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn log_row(
    pool: &PgPool,
    org: Uuid,
    channel: &str,
    provider: &str,
    status: &str,
    route: Option<&str>,
    event: Option<&str>,
    delivered_via: Option<&str>,
    created: OffsetDateTime,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.notification_log
            (org_id, channel, provider, template, recipient_masked, recipient_hash, status,
             route, event, delivered_via, created_at, final_at)
         VALUES ($1, $2::app.notification_channel, $3, 'booking_confirmed', 'g***@example.com', 'hash',
                 $4::app.notification_status, $5, $6, $7, $8,
                 CASE WHEN $4::app.notification_status IN ('delivered', 'undelivered', 'failed') THEN $8 END)
         RETURNING id",
    )
    .bind(org)
    .bind(channel)
    .bind(provider)
    .bind(status)
    .bind(route)
    .bind(event)
    .bind(delivered_via)
    .bind(created)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn attempt_row(
    pool: &PgPool,
    org: Uuid,
    log: Uuid,
    seq: i16,
    provider: &str,
    status: &str,
    message: Option<&str>,
    cost: Option<(i64, &str)>,
    created: OffsetDateTime,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.notification_attempts
            (org_id, log_id, seq, provider, status, provider_message_id, segments, encoding,
             cost_minor, cost_currency, sent_at, created_at)
         VALUES ($1, $2, $3, $4, $5::app.notification_status, $6, 1, 'GSM-7', $7, $8, $9, $9)
         RETURNING id",
    )
    .bind(org)
    .bind(log)
    .bind(seq)
    .bind(provider)
    .bind(status)
    .bind(message)
    .bind(cost.map(|(minor, _)| minor))
    .bind(cost.map(|(_, currency)| currency))
    .bind(created)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn status_event(
    pool: &PgPool,
    org: Uuid,
    attempt: Uuid,
    source: &str,
    status: &str,
    applied: bool,
) {
    sqlx::query(
        "INSERT INTO app.notification_status_events (org_id, attempt_id, source, status, occurred_at, applied)
         VALUES ($1, $2, $3, $4::app.notification_status, now(), $5)",
    )
    .bind(org)
    .bind(attempt)
    .bind(source)
    .bind(status)
    .bind(applied)
    .execute(pool)
    .await
    .unwrap();
}

fn today() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

fn iso_date(moment: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        moment.year(),
        u8::from(moment.month()),
        moment.day()
    )
}

// ---------------------------------------------------------------------------------------------
// Negative first: the roles and the org boundary.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaners_and_maintenance_get_403_on_list_detail_and_stats(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let log = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "sent",
        Some("ghana_sms"),
        Some("booking.confirmed"),
        None,
        today(),
    )
    .await;

    for token in [&w.support, &w.cleaner, &w.maintenance] {
        for path in [
            "/notifications/log".to_owned(),
            format!("/notifications/log/{log}"),
            "/notifications/stats".to_owned(),
        ] {
            let (status, body) = send(
                &app,
                Method::GET,
                &path,
                Some(token.as_str()),
                Some(w.org),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
        }
    }
}

#[sqlx::test]
async fn owners_admins_and_managers_can_read_the_log(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let log = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "sent",
        Some("ghana_sms"),
        None,
        None,
        today(),
    )
    .await;

    for token in [&w.owner, &w.admin, &w.manager] {
        for path in [
            "/notifications/log".to_owned(),
            format!("/notifications/log/{log}"),
            "/notifications/stats".to_owned(),
        ] {
            let (status, body) = send(
                &app,
                Method::GET,
                &path,
                Some(token.as_str()),
                Some(w.org),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{path}: {body}");
        }
    }
}

#[sqlx::test]
async fn another_orgs_log_id_is_404_and_its_rows_are_not_listed(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let (status, body) = send(
        &app,
        Method::GET,
        &format!("/notifications/log/{}", w.other_log),
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let (status, list) = send(
        &app,
        Method::GET,
        "/notifications/log",
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list["data"].as_array().unwrap().is_empty(),
        "another org's row is listed: {list}"
    );
    let _ = w.other_org;
}

#[sqlx::test]
async fn a_bad_filter_or_range_is_400(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let today = iso_date(today());
    for path in [
        "/notifications/log?from=2026-13-01&to=2026-12-02".to_owned(),
        format!("/notifications/log?from={today}"),
        format!("/notifications/log?to={today}"),
        format!("/notifications/log?from=2020-01-01&to={today}"),
        format!("/notifications/log?from={today}&to={today}"),
        "/notifications/log?route=carrier_pigeon".to_owned(),
        "/notifications/log?provider=paystack".to_owned(),
        "/notifications/log?event=Booking%20Confirmed".to_owned(),
        "/notifications/stats?from=2026-12-02".to_owned(),
    ] {
        let (status, body) = send(
            &app,
            Method::GET,
            &path,
            Some(w.owner.as_str()),
            Some(w.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
    }
}

// ---------------------------------------------------------------------------------------------
// The list: the new fields and filters.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_list_keeps_the_old_fields_and_adds_the_new_ones(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let log = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "delivered",
        Some("ghana_sms"),
        Some("booking.confirmed"),
        Some("sms"),
        today(),
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        log,
        1,
        "appstract_sms",
        "delivered",
        Some("msg_list_1"),
        Some((4, "GHS")),
        today(),
    )
    .await;

    let (status, page) = send(
        &app,
        Method::GET,
        "/notifications/log",
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let row = &page["data"][0];
    assert_eq!(row["id"], json!(log));
    assert_eq!(row["recipient"], "g***@example.com");
    assert_eq!(
        row["providerMessageId"],
        Value::Null,
        "the log row is unchanged until the mirror writes it"
    );
    for key in [
        "channel",
        "provider",
        "template",
        "status",
        "error",
        "test",
        "reservationId",
        "createdAt",
        "event",
        "route",
        "deliveredVia",
        "attemptCount",
        "finalAt",
    ] {
        assert!(row.get(key).is_some(), "{key} is missing: {row}");
    }
    assert_eq!(row["event"], "booking.confirmed");
    assert_eq!(row["route"], "ghana_sms");
    assert_eq!(row["deliveredVia"], "sms");
    assert_eq!(row["attemptCount"], 1);
    let text = page.to_string();
    assert!(!text.contains("+233") && !text.contains("body"), "{text}");
}

#[sqlx::test]
async fn the_list_filters_by_provider_event_route_and_the_org_day_range(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let now = today();
    let recent = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "sent",
        Some("ghana_sms"),
        Some("booking.confirmed"),
        None,
        now,
    )
    .await;
    let three_days = log_row(
        &w.pool,
        w.org,
        "sms",
        "onesignal",
        "delivered",
        Some("international_sms"),
        Some("chat.reply"),
        Some("rcs"),
        now - TimeDuration::days(3),
    )
    .await;
    let ten_days = log_row(
        &w.pool,
        w.org,
        "email",
        "onesignal",
        "delivered",
        Some("email"),
        Some("review.requested"),
        Some("email"),
        now - TimeDuration::days(10),
    )
    .await;

    let owner = w.owner.clone();
    let cases: Vec<(String, Vec<Uuid>)> = vec![
        (
            "/notifications/log?provider=onesignal".to_owned(),
            vec![three_days, ten_days],
        ),
        ("/notifications/log?provider=log".to_owned(), vec![]),
        (
            "/notifications/log?event=chat.reply".to_owned(),
            vec![three_days],
        ),
        (
            "/notifications/log?route=ghana_sms".to_owned(),
            vec![recent],
        ),
        (
            "/notifications/log?channel=email".to_owned(),
            vec![ten_days],
        ),
        // Half-open: `to` is excluded, `from` included, both in org-local days.
        (
            format!(
                "/notifications/log?from={}&to={}",
                iso_date(now - TimeDuration::days(3)),
                iso_date(now)
            ),
            vec![three_days],
        ),
        (
            format!(
                "/notifications/log?from={}&to={}",
                iso_date(now - TimeDuration::days(10)),
                iso_date(now + TimeDuration::days(1))
            ),
            vec![recent, three_days, ten_days],
        ),
    ];
    for (path, expected) in cases {
        let (status, body) = send(
            &app,
            Method::GET,
            &path,
            Some(owner.as_str()),
            Some(w.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        let mut got: Vec<String> = body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect();
        got.sort();
        let mut want: Vec<String> = expected.iter().map(Uuid::to_string).collect();
        want.sort();
        assert_eq!(got, want, "{path}");
    }
}

// ---------------------------------------------------------------------------------------------
// The detail: attempts, status history and no full recipient.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_detail_shows_attempts_with_their_status_history(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let log = log_row(
        &w.pool,
        w.org,
        "sms",
        "onesignal",
        "delivered",
        Some("international_sms"),
        Some("booking.confirmed"),
        Some("rcs"),
        today(),
    )
    .await;
    let first = attempt_row(
        &w.pool,
        w.org,
        log,
        1,
        "appstract_sms",
        "failed",
        Some("msg_first"),
        Some((4, "GHS")),
        today(),
    )
    .await;
    let second = attempt_row(
        &w.pool,
        w.org,
        log,
        2,
        "onesignal",
        "delivered",
        Some("msg_second"),
        None,
        today(),
    )
    .await;
    sqlx::query("UPDATE app.notification_attempts SET error_code = 'appstract.timeout', error = 'failed earlier', final_at = now() WHERE id = $1")
        .bind(first)
        .execute(&w.pool)
        .await
        .unwrap();
    status_event(&w.pool, w.org, first, "send", "failed", true).await;
    status_event(&w.pool, w.org, second, "send", "queued", true).await;
    status_event(&w.pool, w.org, second, "webhook", "delivered", true).await;
    status_event(&w.pool, w.org, second, "webhook", "undelivered", false).await;

    let (status, detail) = send(
        &app,
        Method::GET,
        &format!("/notifications/log/{log}"),
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    let attempts = detail["attempts"].as_array().expect("attempts");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["seq"], 1);
    assert_eq!(attempts[0]["provider"], "appstract_sms");
    assert_eq!(attempts[0]["status"], "failed");
    assert_eq!(attempts[0]["errorCode"], "appstract.timeout");
    assert_eq!(
        attempts[0]["cost"],
        json!({ "amountMinor": 4, "currency": "GHS" })
    );
    assert_eq!(attempts[1]["seq"], 2);
    assert_eq!(attempts[1]["cost"], Value::Null);
    let history = attempts[1]["events"].as_array().expect("events");
    assert_eq!(history.len(), 3);
    assert_eq!(history[1]["source"], "webhook");
    assert_eq!(
        history[2]["applied"], false,
        "a status that could not move the attempt is shown as not applied"
    );
    let text = detail.to_string();
    assert!(
        !text.contains("payload") && !text.contains("body"),
        "{text}"
    );
}

// ---------------------------------------------------------------------------------------------
// The stats: per channel and provider, per currency, from the latest attempt.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_stats_count_by_channel_and_provider_and_sum_cost_per_currency_from_the_latest_attempt(
    pool: PgPool,
) {
    let w = world(pool).await;
    let app = app_for(&w);
    let now = today();
    // Two Ghana texts on AppStract: one delivered, one undelivered; each cost 4 GHS.
    let a = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "delivered",
        Some("ghana_sms"),
        None,
        Some("sms"),
        now,
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        a,
        1,
        "appstract_sms",
        "delivered",
        Some("msg_a"),
        Some((4, "GHS")),
        now,
    )
    .await;
    let b = log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "undelivered",
        Some("ghana_sms"),
        None,
        None,
        now,
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        b,
        1,
        "appstract_sms",
        "undelivered",
        Some("msg_b"),
        Some((4, "GHS")),
        now,
    )
    .await;
    // One OneSignal text that fell back: the first try failed on AppStract (cost not counted), the latest
    // OneSignal try was delivered by RCS.
    let e = log_row(
        &w.pool,
        w.org,
        "sms",
        "onesignal",
        "delivered",
        Some("ghana_sms"),
        None,
        Some("rcs"),
        now,
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        e,
        1,
        "appstract_sms",
        "failed",
        None,
        Some((9, "GHS")),
        now,
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        e,
        2,
        "onesignal",
        "delivered",
        Some("msg_e"),
        None,
        now,
    )
    .await;
    // An email, and a skipped international text in a foreign currency.
    log_row(
        &w.pool,
        w.org,
        "email",
        "onesignal",
        "delivered",
        Some("email"),
        None,
        Some("email"),
        now,
    )
    .await;
    let s = log_row(
        &w.pool,
        w.org,
        "sms",
        "onesignal",
        "skipped",
        Some("international_sms"),
        None,
        None,
        now,
    )
    .await;
    attempt_row(
        &w.pool,
        w.org,
        s,
        1,
        "onesignal",
        "skipped",
        None,
        Some((120, "USD")),
        now,
    )
    .await;

    let (status, stats) = send(
        &app,
        Method::GET,
        "/notifications/stats",
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["timezone"], "Africa/Accra");
    let rows = stats["byChannel"].as_array().expect("byChannel");
    let find = |channel: &str, provider: &str| -> Value {
        rows.iter()
            .find(|row| row["channel"] == channel && row["provider"] == provider)
            .cloned()
            .unwrap_or_else(|| panic!("no {channel}/{provider} row in {stats}"))
    };
    // Grouped by the log row's channel and provider; counts come from the log row's status.
    let appstract = find("sms", "appstract_sms");
    assert_eq!(appstract["total"], 2);
    assert_eq!(appstract["delivered"], 1);
    assert_eq!(appstract["failed"], 1, "undelivered counts as failed");
    assert_eq!(appstract["deliveredViaSms"], 1);
    assert_eq!(
        appstract["cost"],
        json!([{ "currency": "GHS", "amountMinor": 8 }])
    );
    // Log rows E (delivered by RCS, latest attempt OneSignal with no cost) and S (skipped, USD 1.20).
    let onesignal_sms = find("sms", "onesignal");
    assert_eq!(onesignal_sms["total"], 2);
    assert_eq!(onesignal_sms["delivered"], 1);
    assert_eq!(onesignal_sms["skipped"], 1, "logged and skipped together");
    assert_eq!(onesignal_sms["deliveredViaRcs"], 1);
    assert_eq!(
        onesignal_sms["cost"],
        json!([{ "currency": "USD", "amountMinor": 120 }]),
        "the failed AppStract try of row E is not the latest attempt and is not counted"
    );
    let email = find("email", "onesignal");
    assert_eq!(email["delivered"], 1);
    assert_eq!(email["deliveredViaRcs"], 0);
    assert_eq!(email["cost"], json!([]));
}

#[sqlx::test]
async fn the_stats_default_to_the_last_seven_days(pool: PgPool) {
    let w = world(pool).await;
    let app = app_for(&w);
    let now = today();
    log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "delivered",
        Some("ghana_sms"),
        None,
        Some("sms"),
        now - TimeDuration::days(3),
    )
    .await;
    log_row(
        &w.pool,
        w.org,
        "sms",
        "appstract_sms",
        "delivered",
        Some("ghana_sms"),
        None,
        Some("sms"),
        now - TimeDuration::days(30),
    )
    .await;

    let (status, stats) = send(
        &app,
        Method::GET,
        "/notifications/stats",
        Some(w.owner.as_str()),
        Some(w.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["to"], json!(iso_date(now + TimeDuration::days(1))));
    assert_eq!(stats["from"], json!(iso_date(now - TimeDuration::days(6))));
    assert_eq!(
        stats["byChannel"][0]["total"], 1,
        "a row from thirty days ago is outside the default range"
    );
}
