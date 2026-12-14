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
use superhost::features::notifications::inbox::{self, Audience};
use uuid::Uuid;

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    other_org: Uuid,
    owner_id: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    guest_a_id: Uuid,
    guest_a: String,
    guest_b_id: Uuid,
    guest_b: String,
    stranger: String,
    other_owner: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes Limited").await;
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
    let guest_a_id = insert_user(&pool, "sub-guest-a", "ama@guest.test", "Ama Mensah").await;
    let guest_b_id = insert_user(&pool, "sub-guest-b", "kojo@guest.test", "Kojo Boateng").await;
    insert_user(&pool, "sub-stranger", "sam@guest.test", "Sam").await;
    let other_owner_id = insert_user(&pool, "sub-other", "other@elsewhere.test", "Ola").await;
    let other_org = insert_other_org(&pool, other_owner_id, "Other Homes").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        admin: token_for(&keys, "sub-admin", "admin@ebaarhomes.test", "Ada"),
        manager: token_for(&keys, "sub-manager", "manager@ebaarhomes.test", "Mina"),
        support: token_for(&keys, "sub-support", "support@ebaarhomes.test", "Sena"),
        cleaner: token_for(&keys, "sub-cleaner", "cleaner@ebaarhomes.test", "Kofi"),
        maintenance: token_for(&keys, "sub-maint", "maint@ebaarhomes.test", "Ama"),
        guest_a: token_for(&keys, "sub-guest-a", "ama@guest.test", "Ama Mensah"),
        guest_b: token_for(&keys, "sub-guest-b", "kojo@guest.test", "Kojo Boateng"),
        stranger: token_for(&keys, "sub-stranger", "sam@guest.test", "Sam"),
        other_owner: token_for(&keys, "sub-other", "other@elsewhere.test", "Ola"),
        keys,
        pool,
        org,
        other_org,
        owner_id,
        guest_a_id,
        guest_b_id,
    }
}

impl World {
    fn app(&self) -> Router {
        app(state_with_db(self.pool.clone(), &self.keys))
    }

    async fn row(&self, user: Uuid, audience: &str, title: &str, minutes_ago: i64) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO app.notifications (org_id, user_id, audience, event, title, body, link_path, created_at)
             VALUES ($1, $2, $3, 'booking.confirmed', $4, 'Villa, 2 to 4 Dec.', '/bookings/EB-7K3Q9P',
                     now() - make_interval(mins => $5::int))
             RETURNING id",
        )
        .bind(self.org)
        .bind(user)
        .bind(audience)
        .bind(title)
        .bind(minutes_ago as i32)
        .fetch_one(&self.pool)
        .await
        .expect("insert row")
    }

    async fn read_at_is_set(&self, id: Uuid) -> bool {
        sqlx::query_scalar("SELECT read_at IS NOT NULL FROM app.notifications WHERE id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .expect("read_at")
    }

    async fn row_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM app.notifications WHERE org_id = $1")
            .bind(self.org)
            .fetch_one(&self.pool)
            .await
            .expect("count")
    }
}

async fn get(app: &Router, path: &str, token: &str, org: Option<Uuid>) -> (StatusCode, Value) {
    send(app, Method::GET, path, Some(token), org, None).await
}

async fn post(
    app: &Router,
    path: &str,
    token: &str,
    org: Option<Uuid>,
    body: Value,
) -> (StatusCode, Value) {
    send(app, Method::POST, path, Some(token), org, Some(body)).await
}

fn ids(page: &Value) -> Vec<String> {
    page["data"]
        .as_array()
        .expect("data array")
        .iter()
        .map(|row| row["id"].as_str().expect("id").to_owned())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn another_guests_rows_are_never_listed_and_their_ids_are_ignored(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let a_row = world
        .row(world.guest_a_id, "guest", "Request A received", 5)
        .await;
    let b_row = world
        .row(world.guest_b_id, "guest", "Request B received", 4)
        .await;

    let (status, page) = get(
        &app,
        "/guest/notifications",
        &world.guest_b,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&page), vec![b_row.to_string()], "B sees only B's row");

    // B names A's row and their own. Only B's row changes.
    let (status, body) = post(
        &app,
        "/guest/notifications/read",
        &world.guest_b,
        Some(world.org),
        json!({ "ids": [a_row, b_row] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["unreadCount"], 0);
    assert!(!world.read_at_is_set(a_row).await, "A's row stays unread");
    assert!(world.read_at_is_set(b_row).await, "B's own row is marked");
}

#[sqlx::test]
async fn the_guest_feed_and_the_staff_feed_never_show_each_others_rows(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let owner_staff = world
        .row(world.owner_id, "staff", "New booking request EB-1", 3)
        .await;
    let owner_guest = world
        .row(world.owner_id, "guest", "Booking EB-2 is confirmed", 2)
        .await;

    let (status, guest_page) =
        get(&app, "/guest/notifications", &world.owner, Some(world.org)).await;
    assert_eq!(status, StatusCode::OK, "the owner is also a guest");
    assert_eq!(ids(&guest_page), vec![owner_guest.to_string()]);

    let (status, staff_page) =
        get(&app, "/notifications/inbox", &world.owner, Some(world.org)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&staff_page), vec![owner_staff.to_string()]);

    // Marking the staff feed read leaves the guest row unread, and the other way round.
    let (status, body) = post(
        &app,
        "/notifications/inbox/read",
        &world.owner,
        Some(world.org),
        json!({ "all": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["unreadCount"], 0);
    assert!(
        !world.read_at_is_set(owner_guest).await,
        "guest row untouched"
    );
    assert!(world.read_at_is_set(owner_staff).await);

    // A guest id that is a staff row is ignored by the guest route.
    let (status, body) = post(
        &app,
        "/guest/notifications/read",
        &world.owner,
        Some(world.org),
        json!({ "ids": [owner_staff] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["unreadCount"], 1, "the guest row is still unread");
}

#[sqlx::test]
async fn a_caller_without_storefront_membership_gets_403_on_the_staff_feed(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();

    let (status, body) = get(
        &app,
        "/notifications/inbox",
        &world.stranger,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, _) = get(
        &app,
        "/notifications/inbox",
        &world.owner,
        Some(world.other_org),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a non-storefront X-Org-Id is refused"
    );
    let (status, _) = get(
        &app,
        "/notifications/inbox",
        &world.other_owner,
        Some(world.other_org),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a member of another org is refused too"
    );
    let (status, _) = post(
        &app,
        "/notifications/inbox/read",
        &world.stranger,
        Some(world.org),
        json!({ "all": true }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn support_cleaner_and_maintenance_get_the_feed_and_no_settings_or_log(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    for (token, label) in [
        (&world.support, "support"),
        (&world.cleaner, "cleaner"),
        (&world.maintenance, "maintenance"),
    ] {
        let (status, _) = get(&app, "/notifications/inbox", token, Some(world.org)).await;
        assert_eq!(status, StatusCode::OK, "{label} has a staff feed");
        for path in ["/notifications/settings", "/notifications/log"] {
            let (status, _) = get(&app, path, token, Some(world.org)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{label} on {path}");
        }
    }
    // The feed is also open to every other member role; each sees only its own staff rows.
    for token in [&world.owner, &world.admin, &world.manager] {
        let (status, _) = get(&app, "/notifications/inbox", token, Some(world.org)).await;
        assert_eq!(status, StatusCode::OK);
    }
}

#[sqlx::test]
async fn a_read_body_is_exactly_ids_or_all(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let row = world
        .row(world.guest_a_id, "guest", "Request received", 1)
        .await;
    let many: Vec<Uuid> = (0..101).map(|_| Uuid::new_v4()).collect();
    let bad_bodies = [
        json!({}),
        json!({ "ids": [] }),
        json!({ "ids": [row], "all": true }),
        json!({ "all": false }),
        json!({ "ids": [row], "extra": 1 }),
        json!({ "ids": ["not-a-uuid"] }),
        json!({ "ids": many }),
    ];
    for body in bad_bodies {
        let (status, response) = post(
            &app,
            "/guest/notifications/read",
            &world.guest_a,
            Some(world.org),
            body.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body} gave {response}");
        assert_eq!(response["error"]["code"], "VALIDATION_ERROR");
    }
    assert!(
        !world.read_at_is_set(row).await,
        "no bad body changed a row"
    );
}

#[sqlx::test]
async fn a_bad_feed_query_is_400(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let (status, body) = get(
        &app,
        "/guest/notifications?unread=maybe",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, _) = get(
        &app,
        "/guest/notifications?cursor=%%%25",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------------------------------------
// The contract.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_guest_feed_is_newest_first_with_a_limit_of_twenty_and_a_cursor(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let mut created = Vec::new();
    for minutes in 0..25 {
        created.push(
            world
                .row(world.guest_a_id, "guest", "Booking update", minutes)
                .await
                .to_string(),
        );
    }

    let (status, first) = get(
        &app,
        "/guest/notifications",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        first["data"].as_array().unwrap().len(),
        20,
        "default limit is 20"
    );
    assert_eq!(first["unreadCount"], 25);
    assert_eq!(
        ids(&first),
        created[..20].to_vec(),
        "newest first (minutes_ago 0 is newest)"
    );
    let row = &first["data"][0];
    for key in [
        "id",
        "event",
        "title",
        "body",
        "linkPath",
        "createdAt",
        "readAt",
    ] {
        assert!(row.get(key).is_some(), "missing {key}");
    }
    assert!(row["readAt"].is_null());
    let cursor = first["nextCursor"].as_str().expect("a cursor").to_owned();

    let (status, second) = get(
        &app,
        &format!("/guest/notifications?cursor={cursor}"),
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&second), created[20..].to_vec());
    assert!(second["nextCursor"].is_null());
}

#[sqlx::test]
async fn the_unread_filter_and_marking_by_id_move_the_count(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    let first = world.row(world.guest_a_id, "guest", "One", 3).await;
    let second = world.row(world.guest_a_id, "guest", "Two", 2).await;
    world.row(world.guest_a_id, "guest", "Three", 1).await;

    let (status, body) = post(
        &app,
        "/guest/notifications/read",
        &world.guest_a,
        Some(world.org),
        json!({ "ids": [first, second] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["unreadCount"], 1);

    let (_, unread) = get(
        &app,
        "/guest/notifications?unread=true",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(unread["data"].as_array().unwrap().len(), 1);
    assert_eq!(unread["unreadCount"], 1);

    let (_, read) = get(
        &app,
        "/guest/notifications?unread=false",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(read["data"].as_array().unwrap().len(), 2);
    assert!(
        read["data"][0]["readAt"].is_string(),
        "a read row carries readAt"
    );
}

#[sqlx::test]
async fn the_insert_function_adds_one_row_per_dedupe_key(pool: PgPool) {
    let world = world(pool).await;
    let reservation = Uuid::new_v4();
    let key = format!("booking.confirmed:{reservation}:{}", world.guest_a_id);

    let first = inbox::insert(
        &world.pool,
        world.org,
        world.guest_a_id,
        Audience::Guest,
        "booking.confirmed",
        "Booking EB-7K3Q9P is confirmed",
        "Villa, 2 to 4 Dec. Pay to secure your stay.",
        Some("/bookings/EB-7K3Q9P"),
        None,
        Some(&key),
    )
    .await
    .expect("first insert");
    let repeat = inbox::insert(
        &world.pool,
        world.org,
        world.guest_a_id,
        Audience::Guest,
        "booking.confirmed",
        "Booking EB-7K3Q9P is confirmed",
        "Villa, 2 to 4 Dec. Pay to secure your stay.",
        Some("/bookings/EB-7K3Q9P"),
        None,
        Some(&key),
    )
    .await
    .expect("repeat insert");
    assert!(first, "the first row is added");
    assert!(!repeat, "a repeated dedupe key adds nothing");
    assert_eq!(world.row_count().await, 1);
}

#[sqlx::test]
async fn the_insert_function_refuses_bad_links_and_contact_details(pool: PgPool) {
    let world = world(pool).await;
    let bad_links = [
        "https://x.test/a",
        "//evil.test",
        "/a//b",
        "/bookings/EB 7",
        "bookings",
    ];
    for link in bad_links {
        let result = inbox::insert(
            &world.pool,
            world.org,
            world.guest_a_id,
            Audience::Guest,
            "booking.confirmed",
            "Title",
            "Body",
            Some(link),
            None,
            None,
        )
        .await;
        assert!(result.is_err(), "link {link} must be refused");
    }
    let contact_bodies = [
        "Call +233 24 123 4567 about the stay",
        "Reply to ama@guest.test",
        "Your code is 0244123456",
    ];
    for body in contact_bodies {
        let result = inbox::insert(
            &world.pool,
            world.org,
            world.guest_a_id,
            Audience::Guest,
            "booking.confirmed",
            "Title",
            body,
            None,
            None,
            None,
        )
        .await;
        assert!(result.is_err(), "body {body} must be refused");
    }
    assert_eq!(world.row_count().await, 0, "nothing was written");
}

#[sqlx::test]
async fn a_feed_body_never_carries_the_callers_contact_details(pool: PgPool) {
    let world = world(pool).await;
    let app = world.app();
    inbox::insert(
        &world.pool,
        world.org,
        world.guest_a_id,
        Audience::Guest,
        "booking.confirmed",
        "Booking EB-7K3Q9P is confirmed",
        "Villa, 2 to 4 Dec. Pay to secure your stay.",
        Some("/bookings/EB-7K3Q9P"),
        None,
        None,
    )
    .await
    .expect("insert");

    let (status, page) = get(
        &app,
        "/guest/notifications",
        &world.guest_a,
        Some(world.org),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let text = page.to_string();
    assert!(!text.contains('@'), "no email in a feed row");
    assert!(!text.contains("0244"), "no phone in a feed row");
}
