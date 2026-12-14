// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::auth::Actor;
use superhost::enums::MemberRole;
use uuid::Uuid;

struct Env {
    app: axum::Router,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    cleaner_user: Uuid,
    cleaner2: String,
    maintenance: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "k-owner", "k-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let manager = insert_user(&pool, "k-mgr", "k-mgr@example.com", "Mo").await;
    let cleaner_user = insert_user(&pool, "k-cln", "k-cln@example.com", "Casey").await;
    let cleaner2 = insert_user(&pool, "k-cln2", "k-cln2@example.com", "Riley").await;
    let fixit = insert_user(&pool, "k-fix", "k-fix@example.com", "Frank").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, cleaner_user, "cleaner").await;
    add_member(&pool, org, cleaner2, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune House') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', 'Dune', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("2".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        property,
        listing,
        owner: token_for(&keys, "k-owner", "k-owner@example.com", "Owen"),
        manager: token_for(&keys, "k-mgr", "k-mgr@example.com", "Mo"),
        cleaner: token_for(&keys, "k-cln", "k-cln@example.com", "Casey"),
        cleaner_user,
        cleaner2: token_for(&keys, "k-cln2", "k-cln2@example.com", "Riley"),
        maintenance: token_for(&keys, "k-fix", "k-fix@example.com", "Frank"),
    }
}

async fn set_checklist(e: &Env, labels: &[&str]) {
    let items: Vec<Value> = labels.iter().map(|l| json!({ "label": l })).collect();
    let (status, _) = send(
        &e.app,
        Method::PUT,
        &format!("/properties/{}/checklist", e.property),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "items": items })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

async fn stay_and_check_out(e: &Env, check_in: &str, check_out: &str) -> (String, Value) {
    let (status, created) = send(
        &e.app,
        Method::POST,
        "/reservations",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "listingId": e.listing, "guestName": "Guest", "checkIn": check_in, "checkOut": check_out })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["id"].as_str().unwrap().to_owned();
    let (status, out) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{id}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{out}");
    (id, out)
}

async fn task(e: &Env, token: &str, id: &str) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::GET,
        &format!("/cleaning-tasks/{id}"),
        Some(token),
        Some(e.org),
        None,
    )
    .await
}

async fn move_to(
    e: &Env,
    token: &str,
    id: &str,
    to: &str,
    note: Option<&str>,
) -> (StatusCode, Value) {
    let mut body = json!({ "status": to });
    if let Some(note) = note {
        body["issueNote"] = json!(note);
    }
    send(
        &e.app,
        Method::POST,
        &format!("/cleaning-tasks/{id}/status"),
        Some(token),
        Some(e.org),
        Some(body),
    )
    .await
}

#[sqlx::test]
async fn check_out_creates_one_turnover_with_the_checklist_copied(pool: PgPool) {
    let e = env(pool.clone()).await;
    set_checklist(&e, &["Strip beds", "Restock towels", "Lock doors"]).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let cleaning = &out["cleaningTask"];
    assert_eq!(cleaning["kind"], "turnover");
    assert_eq!(cleaning["status"], "scheduled");
    assert_eq!(cleaning["scheduledFor"], "2026-12-04");
    assert!(
        cleaning["assignee"].is_null(),
        "no earlier turnover to inherit from"
    );
    assert_eq!(cleaning["items"].as_array().unwrap().len(), 3);
    assert_eq!(cleaning["items"][0]["label"], "Strip beds");
    assert_eq!(cleaning["items"][2]["position"], 2);
    assert_eq!(cleaning["progress"], json!({ "done": 0, "total": 3 }));
    assert_eq!(cleaning["property"]["name"], "Dune House");
    assert_eq!(
        cleaning["property"]["access"]["visible"], true,
        "owners see the vault"
    );

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.cleaning_tasks WHERE kind = 'turnover'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn a_second_check_out_and_a_repeated_turnover_yield_one_task(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (reservation, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let first_id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();

    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/reservations/{reservation}/check-out"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");

    // The service itself is idempotent: calling it again returns the same task.
    let owner_user: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'k-owner'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let actor = Actor {
        user_id: owner_user,
        org_id: e.org,
        role: MemberRole::Owner,
    };
    let reservation_id: Uuid = reservation.parse().unwrap();
    let mut tx = pool.begin().await.unwrap();
    let again =
        superhost::features::cleaning::service::create_turnover(&mut tx, &actor, reservation_id)
            .await
            .expect("idempotent");
    tx.commit().await.unwrap();
    assert_eq!(again.id.to_string(), first_id);

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.cleaning_tasks WHERE reservation_id = $1")
            .bind(reservation_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn the_next_turnover_inherits_the_most_recent_assignee(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, first) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let first_id = first["cleaningTask"]["id"].as_str().unwrap();
    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{first_id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, second) = stay_and_check_out(&e, "2026-12-10", "2026-12-12").await;
    assert_eq!(
        second["cleaningTask"]["assignee"]["userId"],
        e.cleaner_user.to_string()
    );
    assert_eq!(second["cleaningTask"]["assignee"]["name"], "Casey");
}

#[sqlx::test]
async fn cleaners_see_only_their_tasks_and_maintenance_sees_none(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, mine) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let (_, theirs) = stay_and_check_out(&e, "2026-12-10", "2026-12-12").await;
    let mine_id = mine["cleaningTask"]["id"].as_str().unwrap().to_owned();
    let theirs_id = theirs["cleaningTask"]["id"].as_str().unwrap().to_owned();
    for id in [&mine_id, &theirs_id] {
        send(
            &e.app,
            Method::PATCH,
            &format!("/cleaning-tasks/{id}"),
            Some(&e.manager),
            Some(e.org),
            Some(json!({ "assigneeUserId": e.cleaner_user })),
        )
        .await;
    }
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{theirs_id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": null })),
    )
    .await;

    let (status, body) = send(
        &e.app,
        Method::GET,
        "/cleaning-tasks",
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["data"].as_array().unwrap().len(),
        1,
        "only the assigned task"
    );
    assert_eq!(body["data"][0]["id"], mine_id);
    assert_eq!(body["data"][0]["items"], json!([]), "lists omit items");
    assert!(body["data"][0]["progress"].is_object());

    let (_, body) = send(
        &e.app,
        Method::GET,
        "/cleaning-tasks?assignee=unassigned",
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        body["data"].as_array().unwrap().len(),
        1,
        "the cleaner's filter is forced to their own tasks"
    );

    let (status, _) = task(&e, &e.cleaner, &theirs_id).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "someone else's task is invisible, not forbidden"
    );
    let (status, _) = task(&e, &e.cleaner2, &mine_id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body) = send(
        &e.app,
        Method::GET,
        "/cleaning-tasks",
        Some(&e.maintenance),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"], json!([]));
    let (status, _) = task(&e, &e.maintenance, &mine_id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn assignee_must_be_a_cleaner_manager_or_owner(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap();
    let fixit: Uuid = sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'k-fix'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": fixit })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "invalid_assignee");
}

#[sqlx::test]
async fn done_requires_every_checklist_item(pool: PgPool) {
    let e = env(pool.clone()).await;
    set_checklist(&e, &["Strip beds", "Lock doors"]).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["startedAt"].is_string());

    let (status, body) = status_done(&e, &id).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "checklist_incomplete");

    let items = task(&e, &e.cleaner, &id).await.1["items"].clone();
    let first = items[0]["id"].as_str().unwrap();
    let second = items[1]["id"].as_str().unwrap();
    for item in [first, second] {
        let (status, body) = send(
            &e.app,
            Method::PATCH,
            &format!("/cleaning-tasks/{id}/items/{item}"),
            Some(&e.cleaner),
            Some(e.org),
            Some(json!({ "done": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    assert_eq!(
        task(&e, &e.cleaner, &id).await.1["progress"],
        json!({ "done": 2, "total": 2 })
    );

    let (status, body) = status_done(&e, &id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "done");
    assert!(body["completedAt"].is_string());
    assert_eq!(body["items"][0]["done"], true);
    assert!(body["items"][0]["doneAt"].is_string());
}

async fn status_done(e: &Env, id: &str) -> (StatusCode, Value) {
    move_to(e, &e.cleaner, id, "done", None).await
}

#[sqlx::test]
async fn reopening_a_done_task_is_owner_or_manager_only(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;
    move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    move_to(&e, &e.cleaner, &id, "done", None).await;

    let (status, _) = move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the assignee cannot reopen");

    let (status, body) = move_to(&e, &e.manager, &id, "in_progress", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["completedAt"].is_null(), "reopening clears completion");
}

#[sqlx::test]
async fn issues_need_a_note_and_resolve_back_to_in_progress(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "issue", Some("   ")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["issueNote"].is_string());

    let (status, body) = move_to(&e, &e.cleaner, &id, "issue", Some("Hot tub cover broken")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "issue");
    assert_eq!(body["issueNote"], "Hot tub cover broken");

    let (status, _) = status_done(&e, &id).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "issue cannot jump straight to done"
    );

    let (status, body) = move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "in_progress");
}

#[sqlx::test]
async fn transition_matrix_rejects_invalid_moves(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "scheduled", None).await;
    assert_eq!(status, StatusCode::OK, "same status is a no-op");
    assert_eq!(body["status"], "scheduled");

    let (status, body) = move_to(&e, &e.cleaner, &id, "scheduled", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "scheduled");

    move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    let (status, body) = move_to(&e, &e.cleaner, &id, "scheduled", None).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "no way back to scheduled"
    );
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");
}

#[sqlx::test]
async fn item_toggles_are_scoped_to_the_assignee_and_audited(pool: PgPool) {
    let e = env(pool.clone()).await;
    set_checklist(&e, &["Strip beds"]).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;
    let item = task(&e, &e.cleaner, &id).await.1["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}/items/{item}"),
        Some(&e.cleaner2),
        Some(e.org),
        Some(json!({ "done": true })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another cleaner's task");

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}/items/{item}"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "done": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["items"][0]["done"], true);

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}/items/{}", Uuid::new_v4()),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "done": false })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "notes": "x" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "cleaners cannot edit task fields"
    );

    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'cleaning.item'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audits, 1);
}

#[sqlx::test]
async fn next_check_in_is_the_next_stay_at_the_property(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    assert!(
        out["cleaningTask"]["nextCheckIn"].is_null(),
        "nothing booked after yet"
    );
    let (status, _) = send(
        &e.app,
        Method::POST,
        "/reservations",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "listingId": e.listing, "guestName": "Next", "checkIn": "2026-12-06", "checkOut": "2026-12-08" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = out["cleaningTask"]["id"].as_str().unwrap();
    let (_, body) = task(&e, &e.owner, id).await;
    assert_eq!(body["nextCheckIn"], "2026-12-06");
}

#[sqlx::test]
async fn adhoc_tasks_copy_the_checklist_and_refuse_archived_properties(pool: PgPool) {
    let e = env(pool.clone()).await;
    set_checklist(&e, &["Deep clean fridge", "Replace filters"]).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/cleaning-tasks",
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "propertyId": e.property, "scheduledFor": "2026-12-15", "notes": "Before the owners arrive" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["kind"], "adhoc");
    assert!(body["reservationId"].is_null());
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["notes"], "Before the owners arrive");

    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(e.property)
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/cleaning-tasks",
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "propertyId": e.property, "scheduledFor": "2026-12-16" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "property_archived");
}

#[sqlx::test]
async fn cleaner_vault_follows_open_tasks_at_the_property(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;

    let (_, body) = task(&e, &e.cleaner, &id).await;
    assert_eq!(body["property"]["access"]["visible"], true);
    assert_eq!(body["property"]["access"]["doorCode"], "");

    move_to(&e, &e.cleaner, &id, "in_progress", None).await;
    move_to(&e, &e.cleaner, &id, "issue", Some("Stuck")).await;
    let (_, body) = task(&e, &e.cleaner, &id).await;
    assert_eq!(
        body["property"]["access"]["visible"], true,
        "an open task keeps the vault"
    );
}

#[sqlx::test]
async fn patching_a_task_is_audited_and_validates_the_date(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "scheduledFor": "2026-02-30" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["scheduledFor"].is_string());

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "scheduledFor": "2026-12-05", "notes": "Late checkout" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["scheduledFor"], "2026-12-05");
    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'cleaning.update'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audits, 1);
}

#[sqlx::test]
async fn a_cleaner_loses_the_vault_in_the_response_to_their_done_call(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;
    move_to(&e, &e.cleaner, &id, "in_progress", None).await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "done", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["property"]["access"]["visible"], false, "{body}");
    assert!(body["property"]["access"]["wifiPassword"].is_null());
    assert!(body["property"]["access"]["doorCode"].is_null());

    let (status, body) = status_done(&e, &id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["property"]["access"]["visible"], false,
        "a repeated done is a no-op and must not reveal the vault"
    );
    assert!(body["property"]["access"]["doorCode"].is_null());
}

#[sqlx::test]
async fn the_vault_stays_while_another_open_task_remains_at_the_property(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;
    let (status, _) = send(
        &e.app,
        Method::POST,
        "/cleaning-tasks",
        Some(&e.manager),
        Some(e.org),
        Some(json!({
            "propertyId": e.property,
            "scheduledFor": "2026-12-09",
            "assigneeUserId": e.cleaner_user
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    move_to(&e, &e.cleaner, &id, "in_progress", None).await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "done", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["property"]["access"]["visible"], true, "{body}");
    assert!(body["property"]["access"]["doorCode"].is_string());
}

#[sqlx::test]
async fn a_scheduled_task_cannot_jump_straight_to_done(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, out) = stay_and_check_out(&e, "2026-12-01", "2026-12-04").await;
    let id = out["cleaningTask"]["id"].as_str().unwrap().to_owned();
    send(
        &e.app,
        Method::PATCH,
        &format!("/cleaning-tasks/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "assigneeUserId": e.cleaner_user })),
    )
    .await;

    let (status, body) = move_to(&e, &e.cleaner, &id, "done", None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");

    let (_, body) = task(&e, &e.cleaner, &id).await;
    assert_eq!(body["status"], "scheduled");
    assert!(body["startedAt"].is_null());
    assert!(body["completedAt"].is_null());
}
