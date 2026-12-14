// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Env {
    app: axum::Router,
    org: Uuid,
    property: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    cleaner2: String,
    fixit: String,
    fixit_user: Uuid,
    other_fixit: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "m-owner", "m-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let manager = insert_user(&pool, "m-mgr", "m-mgr@example.com", "Mo").await;
    let cleaner = insert_user(&pool, "m-cln", "m-cln@example.com", "Casey").await;
    let cleaner2 = insert_user(&pool, "m-cln2", "m-cln2@example.com", "Riley").await;
    let fixit = insert_user(&pool, "m-fix", "m-fix@example.com", "Frank Fixit").await;
    let fixit2 = insert_user(&pool, "m-fix2", "m-fix2@example.com", "Gus").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    add_member(&pool, org, cleaner2, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;
    add_member(&pool, org, fixit2, "maintenance").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Harbor Loft') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        property,
        owner: token_for(&keys, "m-owner", "m-owner@example.com", "Owen"),
        manager: token_for(&keys, "m-mgr", "m-mgr@example.com", "Mo"),
        cleaner: token_for(&keys, "m-cln", "m-cln@example.com", "Casey"),
        cleaner2: token_for(&keys, "m-cln2", "m-cln2@example.com", "Riley"),
        fixit: token_for(&keys, "m-fix", "m-fix@example.com", "Frank Fixit"),
        fixit_user: fixit,
        other_fixit: token_for(&keys, "m-fix2", "m-fix2@example.com", "Gus"),
    }
}

async fn report(e: &Env, token: &str, title: &str, extra: Value) -> Value {
    let mut body = json!({ "propertyId": e.property, "title": title });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let (status, json) = send(
        &e.app,
        Method::POST,
        "/maintenance-tickets",
        Some(token),
        Some(e.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    json
}

async fn ticket(e: &Env, token: &str, id: &str) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::GET,
        &format!("/maintenance-tickets/{id}"),
        Some(token),
        Some(e.org),
        None,
    )
    .await
}

async fn patch(e: &Env, token: &str, id: &str, body: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::PATCH,
        &format!("/maintenance-tickets/{id}"),
        Some(token),
        Some(e.org),
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn reporters_see_their_tickets_and_assignees_see_theirs(pool: PgPool) {
    let e = env(pool).await;
    let mine = report(&e, &e.cleaner, "Hot tub cover broken", json!({})).await;
    let id = mine["id"].as_str().unwrap();
    assert_eq!(mine["reportedBy"]["name"], "Casey");
    assert_eq!(mine["priority"], "medium");
    assert_eq!(mine["status"], "open");

    let (status, body) = ticket(&e, &e.cleaner, id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ticket"]["title"], "Hot tub cover broken");
    assert_eq!(body["comments"], json!([]));

    let (status, _) = ticket(&e, &e.cleaner2, id).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "another cleaner's report is invisible"
    );

    let (status, _) = ticket(&e, &e.fixit, id).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "maintenance sees only assigned or reported"
    );

    let (_, list) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets",
        Some(&e.fixit),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(list["data"], json!([]));
    let (_, list) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets",
        Some(&e.cleaner2),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(list["data"], json!([]));

    patch(&e, &e.owner, id, json!({ "assigneeUserId": e.fixit_user })).await;
    let (status, _) = ticket(&e, &e.fixit, id).await;
    assert_eq!(status, StatusCode::OK, "assigned maintenance can read");
}

#[sqlx::test]
async fn assigned_maintenance_patches_only_status_vendor_and_cost(pool: PgPool) {
    let e = env(pool).await;
    let t = report(
        &e,
        &e.owner,
        "Dishwasher leaking",
        json!({ "assigneeUserId": e.fixit_user, "priority": "high" }),
    )
    .await;
    let id = t["id"].as_str().unwrap();

    let (status, body) = patch(&e, &e.fixit, id, json!({ "title": "renamed" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "FORBIDDEN");
    let (status, _) = patch(&e, &e.fixit, id, json!({ "priority": "urgent" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = patch(
        &e,
        &e.fixit,
        id,
        json!({ "status": "waiting", "vendorName": "Brooklyn Appliance Co", "costMinor": 18000, "costCurrency": "USD" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "waiting");
    assert_eq!(body["vendorName"], "Brooklyn Appliance Co");
    assert_eq!(body["costMinor"], 18000);
    assert_eq!(body["costCurrency"], "USD");

    let (status, _) = patch(&e, &e.other_fixit, id, json!({ "status": "resolved" })).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a different maintenance user cannot even see the ticket"
    );

    let (status, _) = patch(
        &e,
        &e.manager,
        id,
        json!({ "title": "Dishwasher leaking badly", "priority": "urgent" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "managers patch every field");
}

#[sqlx::test]
async fn resolving_sets_and_reopening_clears_resolved_at(pool: PgPool) {
    let e = env(pool).await;
    let t = report(&e, &e.owner, "Smoke alarm chirping", json!({})).await;
    let id = t["id"].as_str().unwrap();
    assert!(t["resolvedAt"].is_null());

    let (_, body) = patch(&e, &e.manager, id, json!({ "status": "resolved" })).await;
    assert!(body["resolvedAt"].is_string());
    let (_, body) = patch(&e, &e.manager, id, json!({ "status": "in_progress" })).await;
    assert!(body["resolvedAt"].is_null(), "leaving resolved clears it");
}

#[sqlx::test]
async fn cost_must_come_as_a_pair(pool: PgPool) {
    let e = env(pool).await;
    let t = report(&e, &e.owner, "Gutter", json!({})).await;
    let id = t["id"].as_str().unwrap();

    let (status, body) = patch(&e, &e.manager, id, json!({ "costMinor": 500 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["costCurrency"].is_string());

    let (status, _) = patch(&e, &e.manager, id, json!({ "costCurrency": "USD" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = report_raw(&e, &e.owner, json!({ "costMinor": 500 })).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "create enforces the pair too"
    );

    let (status, _) = patch(
        &e,
        &e.manager,
        id,
        json!({ "costMinor": 500, "costCurrency": "usd" }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "currency must be uppercase ISO"
    );

    let (status, body) = patch(
        &e,
        &e.manager,
        id,
        json!({ "costMinor": null, "costCurrency": null }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["costMinor"].is_null() && body["costCurrency"].is_null());
}

async fn report_raw(e: &Env, token: &str, extra: Value) -> (StatusCode, Value) {
    let mut body = json!({ "propertyId": e.property, "title": "x" });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    send(
        &e.app,
        Method::POST,
        "/maintenance-tickets",
        Some(token),
        Some(e.org),
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn list_sorts_urgent_first_then_newest_and_pages_by_keyset(pool: PgPool) {
    let e = env(pool).await;
    report(&e, &e.owner, "low one", json!({ "priority": "low" })).await;
    report(&e, &e.owner, "urgent old", json!({ "priority": "urgent" })).await;
    report(&e, &e.owner, "high one", json!({ "priority": "high" })).await;
    report(&e, &e.owner, "urgent new", json!({ "priority": "urgent" })).await;

    let (_, list) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    let titles: Vec<&str> = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        vec!["urgent new", "urgent old", "high one", "low one"]
    );

    let (_, first) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?limit=2",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(first["data"].as_array().unwrap().len(), 2);
    let cursor = first["nextCursor"].as_str().expect("more").to_owned();
    let (_, second) = send(
        &e.app,
        Method::GET,
        &format!("/maintenance-tickets?limit=2&cursor={cursor}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    let rest: Vec<&str> = second["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(rest, vec!["high one", "low one"]);
    assert!(second["nextCursor"].is_null());
}

#[sqlx::test]
async fn filters_cover_open_assignee_status_and_priority(pool: PgPool) {
    let e = env(pool).await;
    let assigned = report(
        &e,
        &e.owner,
        "Assigned",
        json!({ "assigneeUserId": e.fixit_user, "priority": "high" }),
    )
    .await;
    report(&e, &e.owner, "Unassigned", json!({ "priority": "low" })).await;
    let done = report(&e, &e.owner, "Done", json!({})).await;
    patch(
        &e,
        &e.manager,
        done["id"].as_str().unwrap(),
        json!({ "status": "resolved" }),
    )
    .await;
    let _ = assigned;

    let count = |body: &Value| body["data"].as_array().unwrap().len();
    let (_, open) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?open=true",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(count(&open), 2, "resolved tickets are not open");
    let (_, mine) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?assignee=me",
        Some(&e.fixit),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(count(&mine), 1);
    let (_, unassigned) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?assignee=unassigned",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(count(&unassigned), 2);
    let (_, high) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?priority=high",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(count(&high), 1);
    let (_, resolved) = send(
        &e.app,
        Method::GET,
        "/maintenance-tickets?status=resolved",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(count(&resolved), 1);
}

#[sqlx::test]
async fn comments_are_oldest_first_and_follow_visibility(pool: PgPool) {
    let e = env(pool).await;
    let t = report(&e, &e.cleaner, "Leak under sink", json!({})).await;
    let id = t["id"].as_str().unwrap();

    for body in ["First look", "Parts ordered"] {
        let (status, saved) = send(
            &e.app,
            Method::POST,
            &format!("/maintenance-tickets/{id}/comments"),
            Some(&e.cleaner),
            Some(e.org),
            Some(json!({ "body": body })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{saved}");
        assert_eq!(saved["author"]["name"], "Casey");
    }
    let (_, detail) = ticket(&e, &e.owner, id).await;
    let texts: Vec<&str> = detail["comments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["body"].as_str().unwrap())
        .collect();
    assert_eq!(texts, vec!["First look", "Parts ordered"]);
    assert_eq!(detail["ticket"]["commentCount"], 2);

    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/maintenance-tickets/{id}/comments"),
        Some(&e.cleaner2),
        Some(e.org),
        Some(json!({ "body": "nosy" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/maintenance-tickets/{id}/comments"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "body": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn assignment_and_references_are_validated(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/maintenance-tickets",
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "propertyId": e.property, "title": "Try assign", "assigneeUserId": e.fixit_user })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "only owners and managers assign on create"
    );
    assert_eq!(body["error"]["code"], "FORBIDDEN");

    let stranger = Uuid::new_v4();
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/maintenance-tickets",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "propertyId": e.property, "title": "Ghost", "assigneeUserId": stranger })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "invalid_assignee");

    let t = report(&e, &e.owner, "Ref check", json!({})).await;
    let (status, body) = patch(
        &e,
        &e.manager,
        t["id"].as_str().unwrap(),
        json!({ "cleaningTaskId": Uuid::new_v4() }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["cleaningTaskId"].is_string());

    let (status, _) = send(
        &e.app,
        Method::POST,
        "/maintenance-tickets",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "propertyId": Uuid::new_v4(), "title": "No property" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'ticket.create'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audits, 1, "only the successful report is audited");
}

#[sqlx::test]
async fn removing_an_assignee_unassigns_their_open_tickets(pool: PgPool) {
    let e = env(pool.clone()).await;
    let t = report(
        &e,
        &e.owner,
        "Gate motor",
        json!({ "assigneeUserId": e.fixit_user }),
    )
    .await;
    let member: Uuid =
        sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1 AND user_id = $2")
            .bind(e.org)
            .bind(e.fixit_user)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &format!("/org/members/{member}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, detail) = ticket(&e, &e.owner, t["id"].as_str().unwrap()).await;
    assert!(detail["ticket"]["assignee"].is_null());
}
