// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn me_requires_a_token(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool, &keys));
    let (status, body) = send(&app, Method::GET, "/me", None, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
}

#[sqlx::test]
async fn me_returns_user_memberships_and_pending_count(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-ada", "ada@example.com", "Ada").await;
    let org = insert_org(&pool, owner, "Ada's Stays").await;
    sqlx::query("INSERT INTO app.invitations (org_id, email, role, invited_by) VALUES ($1, 'new@example.com', 'cleaner', $2)")
        .bind(org)
        .bind(owner)
        .execute(&pool)
        .await
        .unwrap();

    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "sub-ada", "ada@example.com", "Ada");
    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user"]["email"], "ada@example.com");
    assert_eq!(body["user"]["authUserId"], "sub-ada");
    assert_eq!(body["memberships"][0]["orgName"], "Ada's Stays");
    assert_eq!(body["memberships"][0]["role"], "owner");
    assert_eq!(body["isStaff"], true);
    assert_eq!(
        body["pendingInvitations"], 0,
        "the invitation is for someone else"
    );
}

async fn org_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.organizations")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn onboarding_never_creates_an_org_and_is_idempotent(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "sub-new", "New.Guest@Example.com", "New Guest");

    for body in [None, Some(json!({}))] {
        let (status, view) =
            send(&app, Method::POST, "/onboarding", Some(&token), None, body).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        assert!(view["createdOrgId"].is_null(), "{view}");
        assert!(
            view.as_object().unwrap().contains_key("createdOrgId"),
            "the key is always present"
        );
        assert_eq!(view["memberships"], json!([]));
        assert_eq!(view["isStaff"], false);
        assert_eq!(view["pendingInvitations"], 0);
        assert_eq!(view["user"]["email"], "new.guest@example.com");
    }
    assert_eq!(org_count(&pool).await, 0);
}

#[sqlx::test]
async fn onboarding_ignores_org_name(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "sub-named", "named@example.com", "Named");
    let long = "n".repeat(500);
    for name in ["  Harbor Co  ", "   ", long.as_str()] {
        let (status, body) = send(
            &app,
            Method::POST,
            "/onboarding",
            Some(&token),
            None,
            Some(json!({ "orgName": name })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body["createdOrgId"].is_null());
        assert_eq!(body["memberships"], json!([]));
    }
    assert_eq!(org_count(&pool).await, 0);
}

#[sqlx::test]
async fn onboarding_rejects_unknown_fields(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool, &keys));
    let token = token_for(&keys, "sub-bad", "bad@example.com", "Bad");

    let (status, body) = send(
        &app,
        Method::POST,
        "/onboarding",
        Some(&token),
        None,
        Some(json!({ "surprise": 1 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
}

#[sqlx::test]
async fn invitations_of_other_orgs_are_neither_counted_nor_accepted(pool: PgPool) {
    let keys = TestKeys::new();
    let host = insert_user(&pool, "sub-host", "host@example.com", "Host").await;
    let storefront = insert_org(&pool, host, "Ebaar Homes").await;
    let legacy = insert_other_org(&pool, host, "Coastline Stays").await;
    let personal = insert_other_org(&pool, host, "Host's Stays").await;
    sqlx::query("UPDATE app.organizations SET is_personal = true WHERE id = $1")
        .bind(personal)
        .execute(&pool)
        .await
        .unwrap();
    for org in [storefront, legacy, personal] {
        sqlx::query(
            "INSERT INTO app.invitations (org_id, email, role, invited_by)
             VALUES ($1, 'casey@example.com', 'manager', $2)",
        )
        .bind(org)
        .bind(host)
        .execute(&pool)
        .await
        .unwrap();
    }
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "sub-casey", "casey@example.com", "Casey");

    let (_, before) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(before["pendingInvitations"], 1, "{before}");

    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["pendingInvitations"], 0);
    assert_eq!(body["memberships"].as_array().unwrap().len(), 1);
    assert_eq!(body["memberships"][0]["orgId"], json!(storefront));

    let untouched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.invitations WHERE org_id IN ($1, $2) AND status = 'pending'",
    )
    .bind(legacy)
    .bind(personal)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(untouched, 2);
    let joined: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.members m JOIN app.users u ON u.id = m.user_id
          WHERE u.auth_user_id = 'sub-casey'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(joined, 1, "the storefront membership only");
}

#[sqlx::test]
async fn onboarding_accepts_pending_invitations_for_the_email(pool: PgPool) {
    let keys = TestKeys::new();
    let host = insert_user(&pool, "sub-host", "host@example.com", "Host").await;
    let org = insert_org(&pool, host, "Coastline Stays").await;
    sqlx::query(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         VALUES ($1, 'cleaner@example.com', 'cleaner', $2)",
    )
    .bind(org)
    .bind(host)
    .execute(&pool)
    .await
    .unwrap();

    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "sub-cleaner", "Cleaner@Example.com", "Casey");

    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["pendingInvitations"], 1,
        "the invitation is visible before onboarding"
    );

    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["pendingInvitations"], 0);
    let memberships = body["memberships"].as_array().unwrap();
    let joined = memberships
        .iter()
        .find(|m| m["orgName"] == "Coastline Stays")
        .expect("joined the inviting org");
    assert_eq!(joined["role"], "cleaner");
    assert_eq!(joined["isPersonal"], false);
    assert_eq!(body["isStaff"], true);
    assert!(body["createdOrgId"].is_null());
    assert_eq!(memberships.len(), 1);

    let status_now: String = sqlx::query_scalar(
        "SELECT status::text FROM app.invitations WHERE email = 'cleaner@example.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status_now, "accepted");

    let audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'invitation.accept'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audit, 1, "acceptance is audited");
}

async fn assert_unverified_identity_is_not_joined(
    pool: PgPool,
    keys: &TestKeys,
    token: String,
    email: &str,
) {
    let owner = insert_user(&pool, "sub-inviter", "inviter@example.com", "Ines").await;
    let org = insert_org(&pool, owner, "Invite Org").await;
    sqlx::query(
        "INSERT INTO app.invitations (org_id, email, role, invited_by) VALUES ($1, $2, 'manager', $3)",
    )
    .bind(org)
    .bind(email)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    let app = app(state_with_db(pool.clone(), keys));
    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["createdOrgId"].is_null(), "no org is created: {body}");
    assert_eq!(body["memberships"], json!([]), "{body}");
    assert_eq!(body["isStaff"], false);
    assert_eq!(body["pendingInvitations"], 0);

    let status_after: String = sqlx::query_scalar(
        "SELECT status::text FROM app.invitations WHERE org_id = $1 AND email = $2",
    )
    .bind(org)
    .bind(email)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        status_after, "pending",
        "the invitation waits for a verified email"
    );

    let joined: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.members m JOIN app.users u ON u.id = m.user_id
          WHERE m.org_id = $1 AND u.email = $2",
    )
    .bind(org)
    .bind(email)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(joined, 0, "no membership in the inviting org");
}

#[sqlx::test]
async fn an_unverified_email_cannot_accept_an_invitation(pool: PgPool) {
    let keys = TestKeys::new();
    let token = unverified_token_for(&keys, "sub-unv", "victim@example.com", "Mallory");
    assert_unverified_identity_is_not_joined(pool, &keys, token, "victim@example.com").await;
}

#[sqlx::test]
async fn a_token_without_the_email_verified_claim_cannot_accept_an_invitation(pool: PgPool) {
    let keys = TestKeys::new();
    let token = token_without_verified_claim(&keys, "sub-noclaim", "claimless@example.com", "Cy");
    assert_unverified_identity_is_not_joined(pool, &keys, token, "claimless@example.com").await;
}

#[sqlx::test]
async fn onboarding_accepts_a_phone_invitation_for_a_verified_phone(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner-phone", "owner@example.com", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    sqlx::query(
        "INSERT INTO app.invitations (org_id, phone, role, invited_by)
         VALUES ($1, '+233241234567', 'cleaner', $2)",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();

    let app = app(state_with_db(pool.clone(), &keys));
    let token = phone_token_for(
        &keys,
        "sub-phone-staff",
        "phone-abc@phone.ebaar.invalid",
        "+233241234567",
    );

    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["pendingInvitations"], 1, "{body}");

    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["memberships"][0]["role"], "cleaner", "{body}");
    assert_eq!(body["memberships"][0]["orgName"], "Ebaar Homes");

    let accepted: String =
        sqlx::query_scalar("SELECT status::text FROM app.invitations WHERE org_id = $1")
            .bind(org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(accepted, "accepted");
}

#[sqlx::test]
async fn onboarding_leaves_a_phone_invitation_pending_until_the_phone_is_verified(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner-unverified", "owner2@example.com", "Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    sqlx::query(
        "INSERT INTO app.invitations (org_id, phone, role, invited_by)
         VALUES ($1, '+233241234567', 'manager', $2)",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();

    let app = app(state_with_db(pool.clone(), &keys));
    let token = unverified_phone_token_for(
        &keys,
        "sub-phone-unverified",
        "phone-def@phone.ebaar.invalid",
        "+233241234567",
    );

    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["pendingInvitations"], 0, "{body}");
    assert_eq!(body["isStaff"], false);

    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["memberships"], json!([]), "{body}");

    let pending: String =
        sqlx::query_scalar("SELECT status::text FROM app.invitations WHERE org_id = $1")
            .bind(org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(pending, "pending");
}
