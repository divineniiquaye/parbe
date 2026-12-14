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
use uuid::Uuid;

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    other_org: Uuid,
    owner: String,
    admin: String,
    support: String,
    cleaner: String,
    maintenance: String,
    guest_id: Uuid,
    guest: String,
    stranger: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes Limited").await;
    for (sub, email, name, role) in [
        ("sub-admin", "admin@ebaarhomes.test", "Ada", "admin"),
        ("sub-support", "support@ebaarhomes.test", "Sena", "support"),
        ("sub-cleaner", "cleaner@ebaarhomes.test", "Kofi", "cleaner"),
        ("sub-maint", "maint@ebaarhomes.test", "Ama", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, email, name).await;
        add_member(&pool, org, user, role).await;
    }
    let guest_id = insert_user(&pool, "sub-guest", "ama@guest.test", "Ama Mensah").await;
    insert_user(&pool, "sub-stranger", "sam@guest.test", "Sam").await;
    let other_owner_id = insert_user(&pool, "sub-other", "other@elsewhere.test", "Ola").await;
    let other_org = insert_other_org(&pool, other_owner_id, "Other Homes").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        admin: token_for(&keys, "sub-admin", "admin@ebaarhomes.test", "Ada"),
        support: token_for(&keys, "sub-support", "support@ebaarhomes.test", "Sena"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        maintenance: token_for(&keys, "sub-maint", "maint@ebaarhomes.test", "Ama"),
        guest: token_for(&keys, "sub-guest", "ama@guest.test", "Ama Mensah"),
        stranger: token_for(&keys, "sub-stranger", "sam@guest.test", "Sam"),
        keys,
        pool,
        org,
        other_org,
        guest_id,
    }
}

impl World {
    fn app(&self) -> Router {
        app(state_with_db(self.pool.clone(), &self.keys))
    }

    async fn stored_rows(&self, user: Uuid) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.notification_preferences WHERE user_id = $1 AND org_id = $2",
        )
        .bind(user)
        .bind(self.org)
        .fetch_one(&self.pool)
        .await
        .expect("count preferences")
    }
}

fn change(topic: &str, channel: &str, enabled: bool) -> Value {
    json!({ "topic": topic, "channel": channel, "enabled": enabled })
}

fn topic<'a>(view: &'a Value, name: &str) -> &'a Value {
    view["topics"]
        .as_array()
        .expect("topics")
        .iter()
        .find(|t| t["topic"] == name)
        .unwrap_or_else(|| panic!("topic {name} is listed"))
}

fn topic_names(view: &Value) -> Vec<String> {
    view["topics"]
        .as_array()
        .expect("topics")
        .iter()
        .map(|t| t["topic"].as_str().expect("topic").to_owned())
        .collect()
}

fn channel_keys(view: &Value, name: &str) -> Vec<String> {
    let mut keys: Vec<String> = topic(view, name)["channels"]
        .as_object()
        .expect("channels")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

async fn put(app: &Router, path: &str, token: &str, org: Uuid, body: Value) -> (StatusCode, Value) {
    send(app, Method::PUT, path, Some(token), Some(org), Some(body)).await
}

async fn get(app: &Router, path: &str, token: &str, org: Uuid) -> (StatusCode, Value) {
    send(app, Method::GET, path, Some(token), Some(org), None).await
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_locked_pair_cannot_be_switched_off_or_changed(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let path = "/guest/notification-preferences";

    let (status, body) = put(
        &app,
        path,
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "email", false)] }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "preference_locked");

    // Turning it on is refused too: the pair is locked, so the request is not a change to keep.
    let (status, _) = put(
        &app,
        path,
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "email", true)] }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(
        world.stored_rows(world.guest_id).await,
        0,
        "nothing was stored"
    );
    let (_, view) = get(&app, path, &world.guest, world.org).await;
    let email = &topic(&view, "bookings")["channels"]["email"];
    assert_eq!(email["enabled"], true);
    assert_eq!(email["locked"], true);
}

#[sqlx::test]
async fn a_topic_or_channel_not_listed_for_the_caller_is_400(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let cases = [
        (
            &world.guest,
            "/guest/notification-preferences",
            change("payments", "email", false),
        ),
        (
            &world.guest,
            "/guest/notification-preferences",
            change("account", "push", false),
        ),
        (
            &world.guest,
            "/guest/notification-preferences",
            change("chat", "email", true),
        ),
        (
            &world.cleaner,
            "/notifications/preferences",
            change("bookings", "push", false),
        ),
        (
            &world.maintenance,
            "/notifications/preferences",
            change("chat", "push", false),
        ),
        (
            &world.support,
            "/notifications/preferences",
            change("payments", "push", false),
        ),
        (
            &world.support,
            "/notifications/preferences",
            change("bookings", "sms", false),
        ),
        (
            &world.support,
            "/notifications/preferences",
            change("account", "push", false),
        ),
        (
            &world.admin,
            "/notifications/preferences",
            change("account", "push", false),
        ),
    ];
    for (token, path, bad) in cases {
        let org = world.org;
        let (status, body) = put(&app, path, token, org, json!({ "changes": [bad.clone()] })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path} {bad} gave {body}");
        assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    }
    assert_eq!(world.stored_rows(world.guest_id).await, 0);
}

#[sqlx::test]
async fn a_batch_with_one_bad_change_writes_nothing(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, _) = put(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "sms", false), change("payments", "sms", false)] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "payments has no sms");
    assert_eq!(
        world.stored_rows(world.guest_id).await,
        0,
        "the good change is not kept"
    );

    let (status, _) = put(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "sms", false), change("bookings", "email", false)] }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the locked change refuses the batch"
    );
    assert_eq!(world.stored_rows(world.guest_id).await, 0);
}

#[sqlx::test]
async fn bad_bodies_are_400(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let many: Vec<Value> = (0..31).map(|_| change("chat", "push", true)).collect();
    let bodies = [
        json!({}),
        json!({ "changes": [] }),
        json!({ "changes": many }),
        json!({ "changes": [change("marketing", "push", true)] }),
        json!({ "changes": [change("chat", "fax", true)] }),
        json!({ "changes": [{ "topic": "chat", "channel": "push", "enabled": "yes" }] }),
        json!({ "changes": [change("chat", "push", true)], "extra": 1 }),
    ];
    for body in bodies {
        let (status, response) = put(
            &app,
            "/guest/notification-preferences",
            &world.guest,
            world.org,
            body.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body} gave {response}");
    }
}

#[sqlx::test]
async fn a_stranger_has_no_staff_preferences(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, _) = get(
        &app,
        "/notifications/preferences",
        &world.stranger,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = get(
        &app,
        "/notifications/preferences",
        &world.owner,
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
async fn the_guest_catalogue_lists_the_topics_and_channels_of_the_contract(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, view) = get(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["audience"], "guest");
    assert_eq!(
        topic_names(&view),
        ["bookings", "payments", "reviews", "chat"]
    );
    assert_eq!(channel_keys(&view, "bookings"), ["email", "push", "sms"]);
    assert_eq!(channel_keys(&view, "payments"), ["push"]);
    assert_eq!(channel_keys(&view, "reviews"), ["email", "push", "sms"]);
    assert_eq!(channel_keys(&view, "chat"), ["push"]);
    assert_eq!(
        topic(&view, "bookings")["channels"]["email"]["locked"],
        true
    );
    assert_eq!(topic(&view, "bookings")["channels"]["sms"]["locked"], false);
    assert_eq!(
        topic(&view, "bookings")["channels"]["sms"]["enabled"],
        true,
        "the default is on"
    );
}

#[sqlx::test]
async fn a_change_is_stored_per_user_and_read_back(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, view) = put(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "sms", false), change("reviews", "push", false)] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(
        topic(&view, "bookings")["channels"]["sms"]["enabled"],
        false
    );
    assert_eq!(
        topic(&view, "reviews")["channels"]["push"]["enabled"],
        false
    );
    assert_eq!(world.stored_rows(world.guest_id).await, 2);

    let (_, again) = get(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
    )
    .await;
    assert_eq!(
        topic(&again, "bookings")["channels"]["sms"]["enabled"],
        false
    );

    // Switching back on keeps one row per pair.
    let (status, _) = put(
        &app,
        "/guest/notification-preferences",
        &world.guest,
        world.org,
        json!({ "changes": [change("bookings", "sms", true)] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(world.stored_rows(world.guest_id).await, 2);
}

#[sqlx::test]
async fn staff_topics_follow_the_role(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (_, owner) = get(&app, "/notifications/preferences", &world.owner, world.org).await;
    assert_eq!(owner["audience"], "staff");
    assert_eq!(
        topic_names(&owner),
        ["bookings", "payments", "reviews", "chat", "account"]
    );
    assert_eq!(channel_keys(&owner, "bookings"), ["email", "push"]);
    assert_eq!(channel_keys(&owner, "chat"), ["email", "push", "sms"]);
    assert_eq!(channel_keys(&owner, "account"), ["push"]);

    let (_, admin) = get(&app, "/notifications/preferences", &world.admin, world.org).await;
    assert_eq!(
        topic_names(&admin),
        ["bookings", "payments", "reviews", "chat"]
    );

    let (_, support) = get(
        &app,
        "/notifications/preferences",
        &world.support,
        world.org,
    )
    .await;
    assert_eq!(topic_names(&support), ["bookings", "reviews", "chat"]);
    assert_eq!(channel_keys(&support, "reviews"), ["push"]);

    for token in [&world.cleaner, &world.maintenance] {
        let (status, view) = get(&app, "/notifications/preferences", token, world.org).await;
        assert_eq!(status, StatusCode::OK, "a member gets the route");
        assert_eq!(
            view["topics"],
            json!([]),
            "no topics for cleaners and maintenance"
        );
    }
}

#[sqlx::test]
async fn staff_and_guest_choices_stay_apart(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    // The owner is also a guest: the same user, two audiences.
    let (status, _) = put(
        &app,
        "/notifications/preferences",
        &world.owner,
        world.org,
        json!({ "changes": [change("bookings", "push", false)] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, guest) = get(
        &app,
        "/guest/notification-preferences",
        &world.owner,
        world.org,
    )
    .await;
    assert_eq!(
        topic(&guest, "bookings")["channels"]["push"]["enabled"],
        true,
        "the guest push choice is untouched"
    );
    let (_, staff) = get(&app, "/notifications/preferences", &world.admin, world.org).await;
    assert_eq!(
        topic(&staff, "bookings")["channels"]["push"]["enabled"],
        true,
        "another user's choice is untouched"
    );
}
