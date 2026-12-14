// Integration tests: an unwrap or expect failure is the test failure.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::{
    TestKeys, add_member, app, insert_org, insert_other_org, insert_user, send, state_with_db,
    token_for,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use uuid::Uuid;

const PLUNK_KEY: &str = "re_live_settings_KEYVALUE_7890";

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    other_org: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    other_owner: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes Limited").await;
    for (sub, email, name, role) in [
        ("sub-admin", "admin@ebaarhomes.test", "Ada", "admin"),
        ("sub-manager", "manager@ebaarhomes.test", "Mina", "manager"),
        ("sub-support", "support@ebaarhomes.test", "Sena", "support"),
        ("sub-cleaner", "cleaner@ebaarhomes.test", "Kofi", "cleaner"),
        ("sub-maint", "maint@ebaarhomes.test", "Ama", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, email, name).await;
        add_member(&pool, org, user, role).await;
    }
    let other_owner = insert_user(&pool, "sub-other", "other@elsewhere.test", "Ola").await;
    let other_org = insert_other_org(&pool, other_owner, "Other Homes").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        admin: token_for(&keys, "sub-admin", "admin@ebaarhomes.test", "Ada"),
        manager: token_for(&keys, "sub-manager", "manager@ebaarhomes.test", "Mina"),
        support: token_for(&keys, "sub-support", "support@ebaarhomes.test", "Sena"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        maintenance: token_for(&keys, "sub-maint", "maint@ebaarhomes.test", "Ama"),
        other_owner: token_for(&keys, "sub-other", "other@elsewhere.test", "Ola"),
        keys,
        pool,
        org,
        other_org,
    }
}

impl World {
    fn app(&self) -> Router {
        // Every provider host is a closed port: a send would fail, and a log row would show it.
        let endpoints = superhost::features::integrations::ProviderEndpoints {
            plunk: "http://127.0.0.1:9".to_owned(),
            appstract_sms: "http://127.0.0.1:9".to_owned(),
            onesignal: "http://127.0.0.1:9".to_owned(),
            paystack: "http://127.0.0.1:9".to_owned(),
        };
        app(state_with_db(self.pool.clone(), &self.keys)
            .with_encryption_key(Some(master_key()))
            .with_provider_endpoints(endpoints))
    }

    async fn counts(&self) -> (i64, i64) {
        let audit: i64 = sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE org_id = $1")
            .bind(self.org)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let log: i64 =
            sqlx::query_scalar("SELECT count(*) FROM app.notification_log WHERE org_id = $1")
                .bind(self.org)
                .fetch_one(&self.pool)
                .await
                .unwrap();
        (audit, log)
    }
}

fn settings_body() -> Value {
    json!({
        "emailProvider": "plunk",
        "ghanaSmsProvider": "appstract_sms",
        "fallbackEnabled": true,
        "internationalSms": { "enabled": false, "dailyCap": 100, "countryPrefixes": ["+44", "+1"] },
        "otp": { "viaOnesignal": false, "internationalEnabled": false },
        "pushEnabled": false
    })
}

async fn get(app: &Router, token: &str, org: Uuid) -> (StatusCode, Value) {
    send(
        app,
        Method::GET,
        "/notifications/settings",
        Some(token),
        Some(org),
        None,
    )
    .await
}

async fn put(app: &Router, token: &str, org: Uuid, body: Value) -> (StatusCode, Value) {
    send(
        app,
        Method::PUT,
        "/notifications/settings",
        Some(token),
        Some(org),
        Some(body),
    )
    .await
}

async fn preview(app: &Router, token: &str, org: Uuid, to: &str) -> (StatusCode, Value) {
    send(
        app,
        Method::POST,
        "/notifications/settings/preview",
        Some(token),
        Some(org),
        Some(json!({ "to": to, "purpose": "message" })),
    )
    .await
}

fn route<'a>(body: &'a Value, name: &str) -> &'a Value {
    body["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["route"] == name)
        .unwrap()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaner_and_maintenance_are_forbidden_on_every_settings_route(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    for token in [&world.support, &world.cleaner, &world.maintenance] {
        let (status, _) = get(&app, token, world.org).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "read");
        let (status, _) = put(&app, token, world.org, settings_body()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "write");
        let (status, _) = preview(&app, token, world.org, "guest@example.com").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "preview");
    }
    assert_eq!(
        world.counts().await,
        (0, 0),
        "a refused caller writes nothing"
    );
}

#[sqlx::test]
async fn admin_and_manager_read_but_cannot_write_or_preview(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    for token in [&world.admin, &world.manager] {
        let (status, _) = get(&app, token, world.org).await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = put(&app, token, world.org, settings_body()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = preview(&app, token, world.org, "guest@example.com").await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    assert_eq!(world.counts().await, (0, 0));
}

#[sqlx::test]
async fn a_role_refusal_wins_over_a_bad_body(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, _) = put(&app, &world.admin, world.org, json!({ "nope": true })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn bad_settings_bodies_are_400_and_write_nothing(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut cases: Vec<(&str, Value)> = Vec::new();

    let mut body = settings_body();
    body["internationalSms"]["countryPrefixes"] = json!(["44"]);
    cases.push(("prefix without plus", body));

    let mut body = settings_body();
    body["internationalSms"]["countryPrefixes"] = json!(["+233"]);
    cases.push(("+233 in the list", body));

    let mut body = settings_body();
    body["internationalSms"]["countryPrefixes"] = json!(
        (0..101)
            .map(|n| format!("+{}", 1 + n % 9))
            .collect::<Vec<_>>()
    );
    cases.push(("101 prefixes", body));

    let mut body = settings_body();
    body["internationalSms"]["countryPrefixes"] = json!(["+44", "+44"]);
    cases.push(("duplicate prefix", body));

    let mut body = settings_body();
    body["internationalSms"]["dailyCap"] = json!(2001);
    cases.push(("daily cap above 2000", body));

    let mut body = settings_body();
    body.as_object_mut().unwrap().remove("pushEnabled");
    cases.push(("missing key", body));

    let mut body = settings_body();
    body["extra"] = json!(true);
    cases.push(("unknown key", body));

    let mut body = settings_body();
    body["emailProvider"] = json!("sendgrid");
    cases.push(("unknown provider", body));

    for (label, body) in cases {
        let (status, _) = put(&app, &world.owner, world.org, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label}");
    }
    assert_eq!(
        world.counts().await,
        (0, 0),
        "a refused body writes nothing"
    );
}

#[sqlx::test]
async fn international_otp_needs_both_switches_and_is_422_without_them(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let mut only_otp = settings_body();
    only_otp["otp"] = json!({ "viaOnesignal": true, "internationalEnabled": true });
    let (status, body) = put(&app, &world.owner, world.org, only_otp).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body["error"]["details"]["rule"],
        "international_otp_requires_switches"
    );

    let mut sms_only = settings_body();
    sms_only["internationalSms"]["enabled"] = json!(true);
    sms_only["otp"] = json!({ "viaOnesignal": false, "internationalEnabled": true });
    let (status, body) = put(&app, &world.owner, world.org, sms_only).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body["error"]["details"]["rule"],
        "international_otp_requires_switches"
    );
    assert_eq!(world.counts().await, (0, 0));
}

#[sqlx::test]
async fn international_sms_and_push_are_off_by_default(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let (status, body) = get(&app, &world.owner, world.org).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["emailProvider"], "plunk");
    assert_eq!(body["ghanaSmsProvider"], "appstract_sms");
    assert_eq!(body["fallbackEnabled"], true);
    assert_eq!(body["internationalSms"]["enabled"], false);
    assert_eq!(body["internationalSms"]["dailyCap"], 100);
    assert_eq!(body["internationalSms"]["sentToday"], 0);
    assert_eq!(
        body["otp"],
        json!({ "viaOnesignal": false, "internationalEnabled": false })
    );
    assert_eq!(body["pushEnabled"], false);
    assert_eq!(body["updatedAt"], Value::Null);
    assert_eq!(body["updatedBy"], Value::Null);
    assert_eq!(route(&body, "international_sms")["effective"], "off");
    assert_eq!(route(&body, "push")["effective"], "off");
}

#[sqlx::test]
async fn another_orgs_settings_are_never_visible_or_changed(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut body = settings_body();
    body["internationalSms"]["dailyCap"] = json!(77);
    let (status, _) = put(&app, &world.owner, world.org, body).await;
    assert_eq!(status, StatusCode::OK);

    // The other org's owner is not a member of this org: the org header is refused, not answered.
    let (status, _) = get(&app, &world.other_owner, world.org).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = put(&app, &world.other_owner, world.org, settings_body()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Only the storefront is served on this header (`api.md` §0.2): the other org is refused too.
    let (status, _) = get(&app, &world.other_owner, world.other_org).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, ours) = get(&app, &world.owner, world.org).await;
    assert_eq!(ours["internationalSms"]["dailyCap"], 77);
}

#[sqlx::test]
async fn a_preview_with_a_bad_body_is_400_and_a_placeholder_is_invalid_not_sent(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let (status, _) = send(
        &app,
        Method::POST,
        "/notifications/settings/preview",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "guest@example.com", "purpose": "shout" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = preview(&app, &world.owner, world.org, "guest@phone.ebaar.invalid").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["blocked"], "invalid_recipient");
    assert_eq!(body["attempts"], json!([]));

    let (_, body) = preview(&app, &world.owner, world.org, "0241234567").await;
    assert_eq!(body["blocked"], "invalid_recipient");
    assert_eq!(world.counts().await, (0, 0), "a preview writes nothing");
}

// ---------------------------------------------------------------------------------------------
// Behaviour
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_route_table_is_computed_in_the_contract_order(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let (status, body) = get(&app, &world.owner, world.org).await;

    assert_eq!(status, StatusCode::OK);
    let names: Vec<&str> = body["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["route"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "email",
            "otp_email",
            "ghana_sms",
            "otp_ghana_sms",
            "international_sms",
            "otp_international_sms",
            "push"
        ]
    );
    // Nothing is live without a saved provider: email is logged, and the switches say why.
    assert_eq!(route(&body, "email")["primary"], "plunk");
    assert_eq!(route(&body, "email")["effective"], "log");
    // Fallback is on, so OneSignal (the email fallback) is named as not live too.
    assert_eq!(
        route(&body, "email")["problems"],
        json!(["plunk_not_live", "onesignal_not_live"])
    );
    assert_eq!(
        route(&body, "international_sms")["problems"],
        json!(["international_off"])
    );
    assert_eq!(route(&body, "push")["problems"], json!(["push_off"]));
}

#[sqlx::test]
async fn a_put_round_trips_and_audits_only_the_changed_fields(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut body = settings_body();
    body["internationalSms"]["enabled"] = json!(true);
    body["internationalSms"]["dailyCap"] = json!(150);

    let (status, saved) = put(&app, &world.owner, world.org, body).await;

    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["internationalSms"]["enabled"], true);
    assert_eq!(saved["internationalSms"]["dailyCap"], 150);
    assert_eq!(saved["updatedBy"]["userId"], json!(world.owner_id().await));
    let (_, read) = get(&app, &world.owner, world.org).await;
    assert_eq!(read["internationalSms"]["dailyCap"], 150);
    let audit: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, changes::text FROM app.audit_log
          WHERE org_id = $1 AND action = 'notification_settings.update'",
    )
    .bind(world.org)
    .fetch_all(&world.pool)
    .await
    .unwrap();
    assert_eq!(audit.len(), 1);
    assert!(
        audit[0].1.contains("internationalSms.enabled"),
        "{}",
        audit[0].1
    );
    assert!(
        audit[0].1.contains("internationalSms.dailyCap"),
        "{}",
        audit[0].1
    );
    assert!(
        !audit[0].1.contains("pushEnabled"),
        "unchanged fields are not audited"
    );
}

#[sqlx::test]
async fn a_switch_on_a_provider_that_is_not_live_is_saved_and_shown_as_a_problem(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut body = settings_body();
    body["ghanaSmsProvider"] = json!("onesignal");
    body["pushEnabled"] = json!(true);

    let (status, saved) = put(&app, &world.owner, world.org, body).await;

    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(route(&saved, "ghana_sms")["primary"], "onesignal");
    assert_eq!(route(&saved, "ghana_sms")["effective"], "log");
    // Fallback to AppStract is on, so AppStract is named as not live as well.
    assert_eq!(
        route(&saved, "ghana_sms")["problems"],
        json!([
            "appstract_not_live",
            "onesignal_not_live",
            "onesignal_ghana_unsupported"
        ])
    );
    assert_eq!(
        route(&saved, "push")["problems"],
        json!(["onesignal_not_live", "admin_app_missing"])
    );
}

#[sqlx::test]
async fn preview_shows_the_route_and_sends_and_writes_nothing(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    // Plunk is saved and enabled, so an email would go to Plunk. The closed port proves nothing is sent.
    let (status, _) = send(
        &app,
        Method::PUT,
        "/integrations/plunk",
        Some(&world.owner),
        Some(world.org),
        Some(json!({
            "config": { "fromEmail": "bookings@ebaarhomes.com", "fromName": null, "replyTo": null },
            "secrets": { "apiKey": PLUNK_KEY },
            "enabled": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let before = world.counts().await;

    let (status, body) = preview(&app, &world.owner, world.org, "guest@example.com").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["route"], "email");
    assert_eq!(body["blocked"], Value::Null);
    assert_eq!(
        body["attempts"],
        json!([{ "provider": "plunk", "sender": null }])
    );
    assert_eq!(
        world.counts().await,
        before,
        "a preview adds no audit row and no log row"
    );
}

#[sqlx::test]
async fn international_sms_is_blocked_for_each_reason_in_order(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    // Switch off.
    let (_, body) = preview(&app, &world.owner, world.org, "+447700900123").await;
    assert_eq!(body["route"], "international_sms");
    assert_eq!(body["blocked"], "international_off");
    assert_eq!(body["note"], Value::Null, "a blocked route has no note");

    // Switch on, prefix not allowed.
    let mut body_on = settings_body();
    body_on["internationalSms"]["enabled"] = json!(true);
    body_on["internationalSms"]["dailyCap"] = json!(0);
    put(&app, &world.owner, world.org, body_on).await;
    let (_, body) = preview(&app, &world.owner, world.org, "+2348012345678").await;
    assert_eq!(body["blocked"], "country_not_allowed");

    // Prefix allowed, cap of zero.
    let (_, body) = preview(&app, &world.owner, world.org, "+447700900123").await;
    assert_eq!(body["blocked"], "daily_cap");

    // Cap open, OneSignal not saved: nothing can carry it.
    let mut body_open = settings_body();
    body_open["internationalSms"]["enabled"] = json!(true);
    put(&app, &world.owner, world.org, body_open).await;
    let (_, body) = preview(&app, &world.owner, world.org, "+447700900123").await;
    assert_eq!(body["blocked"], "provider_off");
    assert_eq!(body["attempts"], json!([]));
    assert_eq!(world.counts().await, (2, 0), "two saves, no sends");
}

#[sqlx::test]
async fn otp_international_needs_its_own_two_switches(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut body = settings_body();
    body["internationalSms"]["enabled"] = json!(true);
    put(&app, &world.owner, world.org, body).await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/notifications/settings/preview",
        Some(&world.owner),
        Some(world.org),
        Some(json!({ "to": "+447700900123", "purpose": "otp" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["blocked"], "otp_international_off");
}

#[sqlx::test]
async fn a_ghana_number_with_no_live_provider_is_logged_and_not_blocked(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let (_, body) = preview(&app, &world.owner, world.org, "+233241234567").await;

    assert_eq!(body["route"], "ghana_sms");
    assert_eq!(body["blocked"], Value::Null);
    assert_eq!(
        body["attempts"],
        json!([]),
        "AppStract is not saved, so the message would be logged"
    );
    assert!(
        body["note"].is_string(),
        "no live provider: the note says it is logged"
    );
}

#[sqlx::test]
async fn the_settings_are_read_back_by_admin_and_manager(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut body = settings_body();
    body["pushEnabled"] = json!(true);
    put(&app, &world.owner, world.org, body).await;

    for token in [&world.admin, &world.manager] {
        let (status, read) = get(&app, token, world.org).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(read["pushEnabled"], true);
        assert_eq!(read["updatedBy"]["name"], "Owen");
    }
}

impl World {
    async fn owner_id(&self) -> Uuid {
        sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'sub-owner'")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}
