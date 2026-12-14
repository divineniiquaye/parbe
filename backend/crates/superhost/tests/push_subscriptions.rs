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
use superhost::features::integrations::ProviderEndpoints;
use uuid::Uuid;

const APP_ID: &str = "7f1d2c3a-4b5e-4f60-8a71-92b3c4d5e6f7";
const ADMIN_APP_ID: &str = "1a2b3c4d-5e6f-4071-8293-a4b5c6d7e8f9";
const ONESIGNAL_KEY: &str = "os_v2_app_example_KEYVALUE_123456789";
const ADMIN_KEY: &str = "os_v2_app_admin_KEYVALUE_987654321";

fn master_key() -> EncryptionKey {
    EncryptionKey::from_bytes([0x5a; 32])
}

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    other_org: Uuid,
    owner: String,
    cleaner: String,
    cleaner_id: Uuid,
    guest_a_id: Uuid,
    guest_a: String,
    guest_b: String,
    stranger: String,
    other_owner: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes Limited").await;
    let cleaner_id = insert_user(&pool, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi").await;
    add_member(&pool, org, cleaner_id, "cleaner").await;
    let guest_a_id = insert_user(&pool, "sub-guest-a", "ama@guest.test", "Ama Mensah").await;
    insert_user(&pool, "sub-guest-b", "kojo@guest.test", "Kojo Boateng").await;
    insert_user(&pool, "sub-stranger", "sam@guest.test", "Sam").await;
    let other_owner_id = insert_user(&pool, "sub-other", "other@elsewhere.test", "Ola").await;
    let other_org = insert_other_org(&pool, other_owner_id, "Other Homes").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        guest_a: token_for(&keys, "sub-guest-a", "ama@guest.test", "Ama Mensah"),
        guest_b: token_for(&keys, "sub-guest-b", "kojo@guest.test", "Kojo Boateng"),
        stranger: token_for(&keys, "sub-stranger", "sam@guest.test", "Sam"),
        other_owner: token_for(&keys, "sub-other", "other@elsewhere.test", "Ola"),
        keys,
        pool,
        org,
        other_org,
        cleaner_id,
        guest_a_id,
    }
}

impl World {
    fn app(&self) -> Router {
        // Every provider host is a closed port: nothing is sent, and a send would fail loudly.
        let endpoints = ProviderEndpoints {
            plunk: "http://127.0.0.1:9".to_owned(),
            appstract_sms: "http://127.0.0.1:9".to_owned(),
            onesignal: "http://127.0.0.1:9".to_owned(),
            paystack: "http://127.0.0.1:9".to_owned(),
        };
        app(state_with_db(self.pool.clone(), &self.keys)
            .with_encryption_key(Some(master_key()))
            .with_provider_endpoints(endpoints))
    }

    async fn configure_push(&self, app: &Router, admin: bool, push_on: bool) {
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
            app,
            Method::PUT,
            "/integrations/onesignal",
            Some(&self.owner),
            Some(self.org),
            Some(json!({ "config": config, "secrets": secrets, "enabled": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "OneSignal saved: {body}");
        let (status, body) = send(
            app,
            Method::PUT,
            "/notifications/settings",
            Some(&self.owner),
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

    async fn active_rows(&self, user: Uuid, surface: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.push_subscriptions
              WHERE org_id = $1 AND user_id = $2 AND surface = $3 AND revoked_at IS NULL",
        )
        .bind(self.org)
        .bind(user)
        .bind(surface)
        .fetch_one(&self.pool)
        .await
        .expect("count active")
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

fn sub_id() -> String {
    Uuid::new_v4().to_string()
}

async fn post(
    app: &Router,
    path: &str,
    token: &str,
    org: Uuid,
    body: Value,
) -> (StatusCode, Value) {
    send(app, Method::POST, path, Some(token), Some(org), Some(body)).await
}

async fn get(app: &Router, path: &str, token: &str, org: Uuid) -> (StatusCode, Value) {
    send(app, Method::GET, path, Some(token), Some(org), None).await
}

async fn delete(app: &Router, path: &str, token: &str, org: Uuid) -> (StatusCode, Value) {
    send(app, Method::DELETE, path, Some(token), Some(org), None).await
}

fn subscription_ids(list: &Value) -> Vec<String> {
    list["subscriptions"]
        .as_array()
        .expect("subscriptions")
        .iter()
        .map(|s| s["subscriptionId"].as_str().expect("id").to_owned())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn another_guests_subscription_is_404_and_stays_active(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;
    let subscription = sub_id();
    let (status, _) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = delete(
        &app,
        &format!("/guest/push-subscriptions/{subscription}"),
        &world.guest_b,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        !world.is_revoked(&subscription).await,
        "the row is not revoked"
    );
    assert_eq!(world.active_rows(world.guest_a_id, "web").await, 1);
}

#[sqlx::test]
async fn a_subscription_that_moved_to_another_user_is_not_removable_by_the_old_one(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;
    let subscription = sub_id();
    post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    // The same device signs in as B: the row moves to B.
    let (status, moved) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_b,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{moved}");

    let (status, _) = delete(
        &app,
        &format!("/guest/push-subscriptions/{subscription}"),
        &world.guest_a,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "A no longer owns it");
    let (_, a_list) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert!(subscription_ids(&a_list).is_empty());
    let (_, b_list) = get(&app, "/guest/push", &world.guest_b, world.org).await;
    assert_eq!(subscription_ids(&b_list), vec![subscription]);
}

#[sqlx::test]
async fn push_is_422_when_it_is_off_or_not_configured(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let subscription = sub_id();

    // Nothing configured.
    let (status, body) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "push_unavailable");
    let (_, status_body) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert_eq!(status_body["status"]["available"], false);
    assert!(status_body["status"]["appId"].is_null());

    // Configured, but the owner's push switch is off.
    world.configure_push(&app, true, false).await;
    let (status, body) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "push_unavailable");
    let (_, admin) = get(&app, "/notifications/push", &world.owner, world.org).await;
    assert_eq!(
        admin["status"]["available"], false,
        "the admin surface follows the switch too"
    );
    assert_eq!(world.active_rows(world.guest_a_id, "web").await, 0);
}

#[sqlx::test]
async fn a_malformed_subscription_id_is_400(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, true, true).await;
    for body in [
        json!({ "subscriptionId": "abc" }),
        json!({ "subscriptionId": 7 }),
        json!({}),
        json!({ "subscriptionId": sub_id(), "extra": true }),
    ] {
        let (status, response) = post(
            &app,
            "/guest/push-subscriptions",
            &world.guest_a,
            world.org,
            body.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body} gave {response}");
        assert_eq!(response["error"]["code"], "VALIDATION_ERROR");
    }
    let (status, _) = delete(
        &app,
        "/guest/push-subscriptions/abc",
        &world.guest_a,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = delete(
        &app,
        "/notifications/push-subscriptions/abc",
        &world.cleaner,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn a_stranger_has_no_admin_push_routes(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, true, true).await;
    let (status, _) = get(&app, "/notifications/push", &world.stranger, world.org).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = post(
        &app,
        "/notifications/push-subscriptions",
        &world.stranger,
        world.org,
        json!({ "subscriptionId": sub_id() }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = get(
        &app,
        "/notifications/push",
        &world.other_owner,
        world.other_org,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a foreign X-Org-Id is refused"
    );
}

// ---------------------------------------------------------------------------------------------
// The contract.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn status_names_the_website_app_and_counts_the_active_subscriptions(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;

    let (status, view) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["status"]["available"], true);
    assert_eq!(view["status"]["appId"], APP_ID);
    assert_eq!(view["status"]["active"], 0);
    assert_eq!(view["subscriptions"], json!([]));

    let subscription = sub_id();
    let (status, created) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(created["id"].is_string());
    assert_eq!(created["subscriptionId"], subscription);
    assert!(created["createdAt"].is_string());
    assert!(created["lastSeenAt"].is_string());

    let (_, view) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert_eq!(view["status"]["active"], 1);
    assert_eq!(subscription_ids(&view), vec![subscription]);
}

#[sqlx::test]
async fn subscriptions_are_kept_per_user_and_removing_one_leaves_the_others(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;
    let (first, second) = (sub_id(), sub_id());
    for subscription in [&first, &second] {
        let (status, _) = post(
            &app,
            "/guest/push-subscriptions",
            &world.guest_a,
            world.org,
            json!({ "subscriptionId": subscription }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    // Posting the same device again keeps one row.
    let (status, _) = post(
        &app,
        "/guest/push-subscriptions",
        &world.guest_a,
        world.org,
        json!({ "subscriptionId": second }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(world.active_rows(world.guest_a_id, "web").await, 2);

    let (status, _) = delete(
        &app,
        &format!("/guest/push-subscriptions/{first}"),
        &world.guest_a,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, view) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert_eq!(subscription_ids(&view), vec![second.clone()]);
    assert!(world.is_revoked(&first).await);
    assert!(!world.is_revoked(&second).await);
}

#[sqlx::test]
async fn an_eleventh_active_subscription_revokes_the_oldest(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;
    let mut all = Vec::new();
    for _ in 0..11 {
        let subscription = sub_id();
        let (status, _) = post(
            &app,
            "/guest/push-subscriptions",
            &world.guest_a,
            world.org,
            json!({ "subscriptionId": subscription }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        all.push(subscription);
    }
    let (_, view) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    let active = subscription_ids(&view);
    assert_eq!(active.len(), 10, "at most ten active");
    assert_eq!(view["status"]["active"], 10);
    assert!(!active.contains(&all[0]), "the oldest is revoked");
    assert!(world.is_revoked(&all[0]).await);
    assert!(active.contains(&all[10]), "the newest is kept");
}

#[sqlx::test]
async fn the_admin_surface_uses_the_admin_app_and_the_staff_routes(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, true, true).await;

    // Every member, the cleaner included, gets the admin push routes.
    let (status, status_body) = get(&app, "/notifications/push", &world.cleaner, world.org).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_body["status"]["available"], true);
    assert_eq!(
        status_body["status"]["appId"], ADMIN_APP_ID,
        "the admin app, not the website app"
    );

    let subscription = sub_id();
    let (status, _) = post(
        &app,
        "/notifications/push-subscriptions",
        &world.cleaner,
        world.org,
        json!({ "subscriptionId": subscription }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(world.active_rows(world.cleaner_id, "admin").await, 1);
    assert_eq!(
        world.active_rows(world.cleaner_id, "web").await,
        0,
        "a web row is never created"
    );

    // The owner does not see the cleaner's admin subscription.
    let (_, owner_view) = get(&app, "/notifications/push", &world.owner, world.org).await;
    assert_eq!(subscription_ids(&owner_view), Vec::<String>::new());

    let (status, _) = delete(
        &app,
        &format!("/notifications/push-subscriptions/{subscription}"),
        &world.cleaner,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(world.is_revoked(&subscription).await);
}

#[sqlx::test]
async fn admin_push_is_unavailable_without_the_admin_pair(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    world.configure_push(&app, false, true).await;

    let (status, body) = get(&app, "/notifications/push", &world.owner, world.org).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"]["available"], false, "no admin app id or key");
    assert!(body["status"]["appId"].is_null());

    let (status, body) = post(
        &app,
        "/notifications/push-subscriptions",
        &world.owner,
        world.org,
        json!({ "subscriptionId": sub_id() }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "push_unavailable");

    // The website surface is unaffected.
    let (_, guest) = get(&app, "/guest/push", &world.guest_a, world.org).await;
    assert_eq!(guest["status"]["available"], true);
}
