// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn me_lists_memberships_and_the_user(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "me-owner", "me@example.com", "Mia").await;
    let org = insert_org(&pool, owner, "Harbour Works").await;
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "me-owner", "me@example.com", "Mia");

    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user"]["email"], "me@example.com");
    assert_eq!(body["user"]["emailVerified"], true);
    assert_eq!(body["memberships"][0]["orgId"], org.to_string());
    assert_eq!(body["memberships"][0]["role"], "owner");
    assert_eq!(body["pendingInvitations"], 0);
}

#[sqlx::test]
async fn an_unverified_email_sees_no_invitations_and_accepts_none(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "inv-owner", "owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Harbour Works").await;
    let owner_token = token_for(&keys, "inv-owner", "owner@example.com", "Owen");
    let app = app(state_with_db(pool.clone(), &keys));
    let (status, _) = send(
        &app,
        Method::POST,
        "/org/invitations",
        Some(&owner_token),
        Some(org),
        Some(json!({ "email": "invitee@example.com", "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let unverified = unverified_token_for(&keys, "inv-invitee", "invitee@example.com", "Gus");
    let (status, body) = send(&app, Method::GET, "/me", Some(&unverified), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["pendingInvitations"], 0);

    let (status, body) = send(
        &app,
        Method::POST,
        "/onboarding",
        Some(&unverified),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["memberships"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn a_verified_invitee_joins_the_org_at_onboarding(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "inv-owner", "owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Harbour Works").await;
    let owner_token = token_for(&keys, "inv-owner", "owner@example.com", "Owen");
    let app = app(state_with_db(pool.clone(), &keys));
    send(
        &app,
        Method::POST,
        "/org/invitations",
        Some(&owner_token),
        Some(org),
        Some(json!({ "email": "new@example.com", "role": "admin" })),
    )
    .await;

    // The invitee has never signed in: their first verified request creates the user row.
    let invitee = token_for(&keys, "inv-new", "new@example.com", "Nia");
    let (status, before) = send(&app, Method::GET, "/me", Some(&invitee), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(before["pendingInvitations"], 1);

    let (status, body) = send(
        &app,
        Method::POST,
        "/onboarding",
        Some(&invitee),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["memberships"][0]["orgId"], org.to_string());
    assert_eq!(body["memberships"][0]["role"], "admin");
    assert_eq!(body["pendingInvitations"], 0);

    let status_now: String = sqlx::query_scalar(
        "SELECT status::text FROM app.invitations WHERE org_id = $1 AND email = 'new@example.com'",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status_now, "accepted");

    // Onboarding again changes nothing.
    let (status, again) = send(
        &app,
        Method::POST,
        "/onboarding",
        Some(&invitee),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["memberships"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn onboarding_refuses_unknown_fields(pool: PgPool) {
    let keys = TestKeys::new();
    insert_user(&pool, "ob-user", "ob@example.com", "Ob").await;
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "ob-user", "ob@example.com", "Ob");
    let (status, body) = send(
        &app,
        Method::POST,
        "/onboarding",
        Some(&token),
        None,
        Some(json!({ "orgName": "Sneaky" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
}

#[sqlx::test]
async fn a_user_with_no_membership_has_no_memberships(pool: PgPool) {
    let keys = TestKeys::new();
    insert_user(&pool, "lonely", "lonely@example.com", "Lo").await;
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "lonely", "lonely@example.com", "Lo");
    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["memberships"].as_array().unwrap().is_empty());
}
