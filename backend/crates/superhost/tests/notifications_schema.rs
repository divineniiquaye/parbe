// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::borrow::Cow;

use common::insert_user;
use serde_json::json;
use sqlx::PgPool;
use superhost::enums::{NotificationChannel, NotificationStatus, Provider};
use uuid::Uuid;

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const NOT_NULL_VIOLATION: &str = "23502";
const INVALID_TEXT: &str = "22P02";

fn refused<T: std::fmt::Debug>(result: Result<T, sqlx::Error>, expected: &str) {
    match result {
        Ok(value) => panic!("expected SQLSTATE {expected}, but the statement succeeded: {value:?}"),
        Err(err) => {
            let code = err
                .as_database_error()
                .and_then(|e| e.code())
                .map(|c| c.into_owned());
            assert_eq!(code.as_deref(), Some(expected), "unexpected error: {err}");
        }
    }
}

async fn migrate_through(pool: &PgPool, last: i64) {
    let mut partial = sqlx::migrate!("./migrations");
    partial.migrations = Cow::Owned(
        partial
            .migrations
            .iter()
            .filter(|m| m.version <= last)
            .cloned()
            .collect::<Vec<_>>(),
    );
    partial.run(pool).await.unwrap();
}

async fn owner_and_org(pool: &PgPool, sub: &str) -> (Uuid, Uuid) {
    let owner = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, default_currency)
         VALUES ($1, $2, 'GHS') RETURNING id",
    )
    .bind(format!("{sub} homes"))
    .bind(owner)
    .fetch_one(pool)
    .await
    .unwrap();
    (owner, org)
}

async fn log_row(pool: &PgPool, org: Uuid, provider: &str) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.notification_log
           (org_id, channel, provider, template, recipient_masked, recipient_hash, status)
         VALUES ($1, 'email', $2, 'booking_confirmed', 'g***@example.com', 'hash-1', 'queued')
         RETURNING id",
    )
    .bind(org)
    .bind(provider)
    .fetch_one(pool)
    .await
}

async fn attempt(
    pool: &PgPool,
    org: Uuid,
    log: Uuid,
    seq: i16,
    provider: &str,
    status: &str,
    message_id: Option<&str>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.notification_attempts (org_id, log_id, seq, provider, status, provider_message_id)
         VALUES ($1, $2, $3, $4, $5::app.notification_status, $6) RETURNING id",
    )
    .bind(org)
    .bind(log)
    .bind(seq)
    .bind(provider)
    .bind(status)
    .bind(message_id)
    .fetch_one(pool)
    .await
}

async fn status_event(
    pool: &PgPool,
    org: Uuid,
    attempt: Uuid,
    source: &str,
    status: &str,
    provider_event_id: Option<&str>,
    applied: Option<bool>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.notification_status_events
           (org_id, attempt_id, source, status, provider_event_id, occurred_at, applied)
         VALUES ($1, $2, $3, $4::app.notification_status, $5, now(), $6) RETURNING id",
    )
    .bind(org)
    .bind(attempt)
    .bind(source)
    .bind(status)
    .bind(provider_event_id)
    .bind(applied)
    .fetch_one(pool)
    .await
}

async fn notification(
    pool: &PgPool,
    org: Uuid,
    user: Uuid,
    link_path: Option<&str>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.notifications (org_id, user_id, audience, event, title, link_path)
         VALUES ($1, $2, 'guest', 'booking.confirmed', 'Booking confirmed', $3) RETURNING id",
    )
    .bind(org)
    .bind(user)
    .bind(link_path)
    .fetch_one(pool)
    .await
}

// ---- notification_log and notification_attempts --------------------------------------------

#[sqlx::test]
async fn log_and_attempt_refuse_providers_outside_the_known_set(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-providers").await;
    refused(log_row(&pool, org, "twilio").await, CHECK_VIOLATION);
    let log = log_row(&pool, org, "onesignal")
        .await
        .expect("onesignal is a known log provider");
    refused(
        attempt(&pool, org, log, 1, "twilio", "queued", None).await,
        CHECK_VIOLATION,
    );
    attempt(&pool, org, log, 1, "onesignal", "queued", None)
        .await
        .expect("onesignal is a known attempt provider");
    attempt(&pool, org, log, 2, "log", "logged", None)
        .await
        .expect("the log provider is still known");
}

#[sqlx::test]
async fn attempt_seq_is_one_or_two_and_unique_per_log(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-seq").await;
    let log = log_row(&pool, org, "plunk").await.unwrap();
    refused(
        attempt(&pool, org, log, 3, "plunk", "queued", None).await,
        CHECK_VIOLATION,
    );
    refused(
        attempt(&pool, org, log, 0, "plunk", "queued", None).await,
        CHECK_VIOLATION,
    );
    attempt(&pool, org, log, 1, "plunk", "sent", None)
        .await
        .unwrap();
    refused(
        attempt(&pool, org, log, 1, "plunk", "sent", None).await,
        UNIQUE_VIOLATION,
    );
    attempt(&pool, org, log, 2, "appstract_sms", "queued", None)
        .await
        .expect("the second try of the same message is seq 2");
}

#[sqlx::test]
async fn provider_message_id_is_unique_per_provider_and_nulls_pass(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-msgid").await;
    let first = log_row(&pool, org, "onesignal").await.unwrap();
    let second = log_row(&pool, org, "onesignal").await.unwrap();
    attempt(&pool, org, first, 1, "onesignal", "queued", Some("msg-1"))
        .await
        .unwrap();
    refused(
        attempt(&pool, org, second, 1, "onesignal", "sent", Some("msg-1")).await,
        UNIQUE_VIOLATION,
    );
    attempt(&pool, org, second, 1, "plunk", "sent", Some("msg-1"))
        .await
        .expect("the same id under another provider is a different message");
    let third = log_row(&pool, org, "onesignal").await.unwrap();
    let fourth = log_row(&pool, org, "onesignal").await.unwrap();
    attempt(&pool, org, third, 1, "onesignal", "queued", None)
        .await
        .expect("two NULL provider_message_id values are allowed");
    attempt(&pool, org, fourth, 1, "onesignal", "queued", None)
        .await
        .expect("two NULL provider_message_id values are allowed");
}

#[sqlx::test]
async fn attempt_cost_needs_its_amount_and_currency_together(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-cost").await;
    let log = log_row(&pool, org, "onesignal").await.unwrap();
    let refuse_alone: Result<Uuid, sqlx::Error> = sqlx::query_scalar(
        "INSERT INTO app.notification_attempts (org_id, log_id, seq, provider, status, cost_minor)
         VALUES ($1, $2, 1, 'onesignal', 'queued', 120) RETURNING id",
    )
    .bind(org)
    .bind(log)
    .fetch_one(&pool)
    .await;
    refused(refuse_alone, CHECK_VIOLATION);
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO app.notification_attempts
           (org_id, log_id, seq, provider, status, cost_minor, cost_currency)
         VALUES ($1, $2, 1, 'onesignal', 'queued', 120, 'USD') RETURNING id",
    )
    .bind(org)
    .bind(log)
    .fetch_one(&pool)
    .await
    .expect("an amount with its currency is stored");
}

#[sqlx::test]
async fn attempt_status_takes_the_new_values_and_refuses_unknown_ones(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-status").await;
    for status in [
        "delivered",
        "undelivered",
        "expired",
        "bounced",
        "suppressed",
    ] {
        let log = log_row(&pool, org, "onesignal").await.unwrap();
        attempt(&pool, org, log, 1, "onesignal", status, None)
            .await
            .unwrap_or_else(|err| panic!("status {status} must be accepted: {err}"));
    }
    let log = log_row(&pool, org, "onesignal").await.unwrap();
    refused(
        attempt(&pool, org, log, 1, "onesignal", "read", None).await,
        INVALID_TEXT,
    );
}

#[sqlx::test]
async fn log_routing_summary_takes_contract_values_only(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-route").await;
    let log = log_row(&pool, org, "onesignal").await.unwrap();
    refused(
        sqlx::query("UPDATE app.notification_log SET event = 'Booking.Confirmed' WHERE id = $1")
            .bind(log)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    sqlx::query("UPDATE app.notification_log SET event = 'booking.confirmed' WHERE id = $1")
        .bind(log)
        .execute(&pool)
        .await
        .unwrap();
    refused(
        sqlx::query("UPDATE app.notification_log SET route = 'fax' WHERE id = $1")
            .bind(log)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    sqlx::query("UPDATE app.notification_log SET route = 'push' WHERE id = $1")
        .bind(log)
        .execute(&pool)
        .await
        .unwrap();
    refused(
        sqlx::query(
            "UPDATE app.notification_log SET delivered_via = 'carrier_pigeon' WHERE id = $1",
        )
        .bind(log)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    sqlx::query("UPDATE app.notification_log SET delivered_via = 'rcs' WHERE id = $1")
        .bind(log)
        .execute(&pool)
        .await
        .unwrap();
    refused(
        sqlx::query("UPDATE app.notification_log SET attempt_count = 3 WHERE id = $1")
            .bind(log)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    sqlx::query("UPDATE app.notification_log SET attempt_count = 2 WHERE id = $1")
        .bind(log)
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn status_events_need_a_known_source_and_unique_provider_event_ids(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-events").await;
    let log = log_row(&pool, org, "onesignal").await.unwrap();
    let att = attempt(&pool, org, log, 1, "onesignal", "sent", None)
        .await
        .unwrap();
    refused(
        status_event(&pool, org, att, "carrier", "sent", None, Some(true)).await,
        CHECK_VIOLATION,
    );
    refused(
        status_event(&pool, org, att, "webhook", "delivered", Some("evt-1"), None).await,
        NOT_NULL_VIOLATION,
    );
    status_event(
        &pool,
        org,
        att,
        "webhook",
        "delivered",
        Some("evt-1"),
        Some(true),
    )
    .await
    .unwrap();
    refused(
        status_event(
            &pool,
            org,
            att,
            "webhook",
            "delivered",
            Some("evt-1"),
            Some(true),
        )
        .await,
        UNIQUE_VIOLATION,
    );
    status_event(&pool, org, att, "reconcile", "sent", None, Some(false))
        .await
        .expect("two NULL provider_event_id values are allowed");
    status_event(&pool, org, att, "reconcile", "sent", None, Some(false))
        .await
        .expect("two NULL provider_event_id values are allowed");
}

// ---- notification_settings -----------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn storefront_gets_exactly_one_default_settings_row(pool: PgPool) {
    // 0021 and 0022 insert the default row for a storefront that exists when they run, so the
    // storefront is created while only 0001–0020 are applied, then 0021 and 0022 run.
    migrate_through(&pool, 20).await;
    let owner = insert_user(&pool, "nt-store", "nt-store@example.com", "Owner").await;
    let storefront: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront, default_currency)
         VALUES ('Ebaar Homes', $1, true, 'GHS') RETURNING id",
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    migrate_through(&pool, 22).await;

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM app.notification_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1, "one row, for the storefront only");
    let (email, ghana, fallback, intl_sms, cap, otp, intl_otp, push, prefixes): (
        String,
        String,
        bool,
        bool,
        i32,
        bool,
        bool,
        bool,
        i32,
    ) = sqlx::query_as(
        "SELECT email_provider::text, ghana_sms_provider::text, fallback_enabled,
                international_sms_enabled, international_daily_cap, otp_via_onesignal,
                international_otp_enabled, push_enabled, cardinality(sms_country_prefixes)
         FROM app.notification_settings WHERE org_id = $1",
    )
    .bind(storefront)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((email.as_str(), ghana.as_str()), ("plunk", "appstract_sms"));
    assert!(fallback, "fallback is on by default");
    assert!(
        !intl_sms && !otp && !intl_otp && !push,
        "every switch is off by default"
    );
    assert_eq!(cap, 100);
    assert_eq!(
        prefixes, 38,
        "the 38 default country prefixes of data-model.md §12.2"
    );
}

#[sqlx::test(migrations = false)]
async fn no_storefront_means_no_settings_row(pool: PgPool) {
    migrate_through(&pool, 20).await;
    let (_owner, _org) = owner_and_org(&pool, "nt-plain").await;
    migrate_through(&pool, 22).await;
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM app.notification_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 0, "the default row is inserted for a storefront only");
}

#[sqlx::test]
async fn email_and_ghana_sms_providers_take_only_their_routing_values(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-routing").await;
    sqlx::query("INSERT INTO app.notification_settings (org_id) VALUES ($1)")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    refused(
        sqlx::query(
            "UPDATE app.notification_settings SET email_provider = 'appstract_sms'::app.provider WHERE org_id = $1",
        )
        .bind(org)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    sqlx::query(
        "UPDATE app.notification_settings SET email_provider = 'onesignal'::app.provider WHERE org_id = $1",
    )
    .bind(org)
    .execute(&pool)
    .await
    .unwrap();
    refused(
        sqlx::query(
            "UPDATE app.notification_settings SET ghana_sms_provider = 'plunk'::app.provider WHERE org_id = $1",
        )
        .bind(org)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    sqlx::query(
        "UPDATE app.notification_settings SET ghana_sms_provider = 'onesignal'::app.provider WHERE org_id = $1",
    )
    .bind(org)
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn sms_country_prefixes_refuse_233_bare_digits_and_long_lists(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-prefix").await;
    sqlx::query("INSERT INTO app.notification_settings (org_id) VALUES ($1)")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    let set = |values: Vec<String>| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "UPDATE app.notification_settings SET sms_country_prefixes = $1::text[] WHERE org_id = $2",
            )
            .bind(values)
            .bind(org)
            .execute(&pool)
            .await
            .map(|_| ())
        }
    };
    let list = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    refused(set(list(&["+233"])).await, CHECK_VIOLATION);
    refused(set(list(&["+1", "+233"])).await, CHECK_VIOLATION);
    refused(set(list(&["44"])).await, CHECK_VIOLATION);
    refused(set(list(&["+0"])).await, CHECK_VIOLATION);
    refused(set(vec!["+1".to_string(); 101]).await, CHECK_VIOLATION);
    set(list(&["+44", "+1"]))
        .await
        .expect("a list of plus-prefixed codes is accepted");
}

#[sqlx::test]
async fn international_otp_needs_international_sms_and_onesignal_codes(pool: PgPool) {
    let (_owner, org) = owner_and_org(&pool, "nt-otp").await;
    sqlx::query("INSERT INTO app.notification_settings (org_id) VALUES ($1)")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    refused(
        sqlx::query(
            "UPDATE app.notification_settings SET international_otp_enabled = true WHERE org_id = $1",
        )
        .bind(org)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    refused(
        sqlx::query(
            "UPDATE app.notification_settings
             SET international_otp_enabled = true, otp_via_onesignal = true WHERE org_id = $1",
        )
        .bind(org)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    sqlx::query(
        "UPDATE app.notification_settings
         SET international_otp_enabled = true, otp_via_onesignal = true, international_sms_enabled = true
         WHERE org_id = $1",
    )
    .bind(org)
    .execute(&pool)
    .await
    .expect("international OTP with international SMS and OneSignal codes is accepted");
}

// ---- notifications, push subscriptions and preferences -------------------------------------

#[sqlx::test]
async fn link_path_must_be_a_relative_path(pool: PgPool) {
    let (owner, org) = owner_and_org(&pool, "nt-link").await;
    refused(
        notification(&pool, org, owner, Some("https://x")).await,
        CHECK_VIOLATION,
    );
    refused(
        notification(&pool, org, owner, Some("//evil")).await,
        CHECK_VIOLATION,
    );
    refused(
        notification(&pool, org, owner, Some("/a//b")).await,
        CHECK_VIOLATION,
    );
    notification(&pool, org, owner, Some("/bookings/abc?tab=details"))
        .await
        .expect("a relative path with a query is accepted");
    notification(&pool, org, owner, None)
        .await
        .expect("a notification without a link is accepted");
}

#[sqlx::test]
async fn push_subscription_is_unique_per_surface_and_shaped_as_a_uuid(pool: PgPool) {
    let (owner, org) = owner_and_org(&pool, "nt-push").await;
    let sub = Uuid::new_v4().to_string();
    let insert = |surface: &'static str, id: String| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(org)
            .bind(owner)
            .bind(surface)
            .bind(id)
            .execute(&pool)
            .await
            .map(|_| ())
        }
    };
    insert("web", sub.clone()).await.unwrap();
    refused(insert("web", sub.clone()).await, UNIQUE_VIOLATION);
    insert("admin", sub.clone())
        .await
        .expect("the same id on the other surface is a separate subscription");
    refused(
        insert("staff", Uuid::new_v4().to_string()).await,
        CHECK_VIOLATION,
    );
    refused(
        insert("web", "not-a-uuid".to_string()).await,
        CHECK_VIOLATION,
    );
    refused(
        insert("web", Uuid::new_v4().to_string().to_uppercase()).await,
        CHECK_VIOLATION,
    );
}

#[sqlx::test]
async fn preference_rows_are_one_per_key_and_take_push(pool: PgPool) {
    let (owner, org) = owner_and_org(&pool, "nt-prefs").await;
    let set = |audience: &'static str, topic: &'static str, channel: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO app.notification_preferences (user_id, org_id, audience, topic, channel, enabled)
                 VALUES ($1, $2, $3, $4, $5::app.notification_channel, true)",
            )
            .bind(owner)
            .bind(org)
            .bind(audience)
            .bind(topic)
            .bind(channel)
            .execute(&pool)
            .await
            .map(|_| ())
        }
    };
    set("guest", "bookings", "push")
        .await
        .expect("push is a notification channel");
    refused(set("guest", "bookings", "push").await, UNIQUE_VIOLATION);
    refused(set("admin", "bookings", "email").await, CHECK_VIOLATION);
    refused(set("guest", "billing", "email").await, CHECK_VIOLATION);
}

// ---- enum values -----------------------------------------------------------------------------

#[sqlx::test]
async fn new_enum_values_round_trip_through_postgres(pool: PgPool) {
    for v in [Provider::Onesignal] {
        let back: Provider = sqlx::query_scalar("SELECT $1::app.provider")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [NotificationChannel::Push] {
        let back: NotificationChannel = sqlx::query_scalar("SELECT $1::app.notification_channel")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [
        NotificationStatus::Delivered,
        NotificationStatus::Undelivered,
        NotificationStatus::Expired,
        NotificationStatus::Bounced,
        NotificationStatus::Suppressed,
    ] {
        let back: NotificationStatus = sqlx::query_scalar("SELECT $1::app.notification_status")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
}

#[test]
fn new_enum_values_use_the_contract_wire_strings() {
    assert_eq!(
        serde_json::to_value(Provider::Onesignal).unwrap(),
        json!("onesignal")
    );
    assert_eq!(
        serde_json::to_value(NotificationChannel::Push).unwrap(),
        json!("push")
    );
    assert_eq!(
        serde_json::to_value(NotificationStatus::Undelivered).unwrap(),
        json!("undelivered")
    );
    assert!(serde_json::from_value::<NotificationStatus>(json!("Delivered")).is_err());
}
