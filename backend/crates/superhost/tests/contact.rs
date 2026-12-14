#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Fixture {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "c-owner", "owner@contact.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let manager = insert_user(&pool, "c-manager", "manager@contact.test", "Mina").await;
    add_member(&pool, org, manager, "manager").await;
    let cleaner = insert_user(&pool, "c-cleaner", "cleaner@contact.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    Fixture {
        app: app(state_with_db(pool.clone(), &keys)),
        owner: token_for(&keys, "c-owner", "owner@contact.test", "Owen"),
        manager: token_for(&keys, "c-manager", "manager@contact.test", "Mina"),
        cleaner: token_for(&keys, "c-cleaner", "cleaner@contact.test", "Kofi"),
        pool,
        org,
    }
}

fn message(email: &str) -> Value {
    json!({
        "name": "Ama Guest",
        "email": email,
        "phone": "024 123 4567",
        "subject": "A stay in December",
        "message": "Is the Labone flat free from 18 to 21 December?",
    })
}

#[sqlx::test]
async fn a_visitor_can_send_a_message_to_the_storefront(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/public/contact",
        None,
        None,
        Some(message("  AMA@Example.com ")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["received"], true);

    let (org, email, subject, status): (Uuid, String, String, String) =
        sqlx::query_as("SELECT org_id, email, subject, status::text FROM app.contact_messages")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(org, f.org);
    assert_eq!(email, "ama@example.com");
    assert_eq!(subject, "A stay in December");
    assert_eq!(status, "new");

    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE action = 'contact.create' AND actor_user_id IS NULL",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(audits, 1);
}

#[sqlx::test]
async fn an_empty_or_tiny_message_is_refused_with_field_errors(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/public/contact",
        None,
        None,
        Some(json!({
            "name": "",
            "email": "not-an-email",
            "subject": "",
            "message": "hi",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    for field in ["name", "email", "subject", "message"] {
        assert!(
            body["error"]["details"]["fields"][field].is_string(),
            "{field}"
        );
    }
}

#[sqlx::test]
async fn the_same_email_cannot_send_twice_in_a_minute(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::POST,
        "/public/contact",
        None,
        None,
        Some(message("rate@example.com")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/public/contact",
        None,
        None,
        Some(message("rate@example.com")),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body["error"]["details"]["retryAfterSeconds"].is_number());

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM app.contact_messages")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test]
async fn owners_and_managers_read_the_inbox_but_cleaners_cannot(pool: PgPool) {
    let f = fixture(pool).await;
    for email in ["one@example.com", "two@example.com"] {
        let (status, _) = send(
            &f.app,
            Method::POST,
            "/public/contact",
            None,
            None,
            Some(message(email)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/contact-messages",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    assert_eq!(body["nextCursor"], Value::Null);

    let (status, _) = send(
        &f.app,
        Method::GET,
        "/contact-messages",
        Some(&f.manager),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &f.app,
        Method::GET,
        "/contact-messages",
        Some(&f.cleaner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn another_org_message_is_never_in_the_storefront_inbox(pool: PgPool) {
    let f = fixture(pool).await;
    let other_owner = insert_user(&f.pool, "c-other", "other@contact.test", "Other").await;
    let other_org = insert_other_org(&f.pool, other_owner, "Other Org").await;
    let other_id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.contact_messages (org_id, name, email, subject, message)
         VALUES ($1, 'Other', 'other@example.com', 'Elsewhere', 'This belongs to another org.')
         RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&f.pool)
    .await
    .unwrap();

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/contact-messages",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 0, "{body}");

    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/contact-messages/{other_id}"),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "status": "read" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn owners_can_mark_a_message_read_and_closed(pool: PgPool) {
    let f = fixture(pool).await;
    send(
        &f.app,
        Method::POST,
        "/public/contact",
        None,
        None,
        Some(message("triage@example.com")),
    )
    .await;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM app.contact_messages")
        .fetch_one(&f.pool)
        .await
        .unwrap();

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/contact-messages/{id}"),
        Some(&f.owner),
        Some(f.org),
        Some(json!({ "status": "read" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "read");
    assert_eq!(body["handledBy"]["name"], "Owen");

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/contact-messages/{id}"),
        Some(&f.manager),
        Some(f.org),
        Some(json!({ "status": "closed" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "closed");

    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE entity_type = 'contact_message' AND action IN ('contact.read', 'contact.close')",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(audits, 2);
}
