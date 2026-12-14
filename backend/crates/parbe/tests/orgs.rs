// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

struct Fixture {
    app: axum::Router,
    org: Uuid,
    owner_token: String,
    admin_token: String,
    member_token: String,
    member_row: Uuid,
    owner_row: Uuid,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "o-sub", "owner@example.com", "Owen Owner").await;
    let org = insert_org(&pool, owner, "Harbour Works").await;
    let admin = insert_user(&pool, "a-sub", "admin@example.com", "Ada Admin").await;
    let member = insert_user(&pool, "m-sub", "member@example.com", "Mo Member").await;
    add_member(&pool, org, admin, "admin").await;
    add_member(&pool, org, member, "member").await;

    let row = |user: Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM app.members WHERE org_id = $1 AND user_id = $2",
            )
            .bind(org)
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let owner_row = row(owner).await;
    let member_row = row(member).await;

    Fixture {
        owner_token: token_for(&keys, "o-sub", "owner@example.com", "Owen Owner"),
        admin_token: token_for(&keys, "a-sub", "admin@example.com", "Ada Admin"),
        member_token: token_for(&keys, "m-sub", "member@example.com", "Mo Member"),
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        owner_row,
        member_row,
    }
}

#[sqlx::test]
async fn any_member_reads_the_org_with_their_role(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Harbour Works");
    assert_eq!(body["myRole"], "member");
    assert_eq!(body["defaultCurrency"], "USD");
}

#[sqlx::test]
async fn a_non_member_gets_403_for_an_org(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let outsider = insert_user(&pool, "outsider", "out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    // The owner of one org names another org in X-Org-Id: the membership grants nothing there.
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.owner_token),
        Some(other_org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "FORBIDDEN");
}

#[sqlx::test]
async fn only_the_owner_changes_org_settings(pool: PgPool) {
    let f = fixture(pool).await;
    let body = json!({ "name": "Harbour Works Ltd" });
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        "/org",
        Some(&f.admin_token),
        Some(f.org),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, updated) = send(
        &f.app,
        Method::PATCH,
        "/org",
        Some(&f.owner_token),
        Some(f.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Harbour Works Ltd");
}

#[sqlx::test]
async fn org_settings_are_validated(pool: PgPool) {
    let f = fixture(pool).await;
    for bad in [
        json!({ "defaultCurrency": "usd" }),
        json!({ "timezone": "New York" }),
        json!({ "name": "   " }),
        json!({ "unknown": true }),
    ] {
        let (status, body) = send(
            &f.app,
            Method::PATCH,
            "/org",
            Some(&f.owner_token),
            Some(f.org),
            Some(bad),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    }
}

#[sqlx::test]
async fn members_are_listed_for_owners_and_admins_only(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::GET,
        "/org/members",
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org/members",
        Some(&f.admin_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 3);
}

#[sqlx::test]
async fn an_admin_cannot_change_an_owner_or_grant_admin(pool: PgPool) {
    let f = fixture(pool).await;
    // The admin promotes a member to admin: refused, because admins manage members only.
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.member_row),
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The admin demotes the owner: refused.
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.owner_row),
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn the_owner_changes_roles_and_a_foreign_member_is_404(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.member_row),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["role"], "admin");

    let outsider = insert_user(&pool, "outsider", "out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let foreign: Uuid =
        sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1 AND user_id = $2")
            .bind(other_org)
            .bind(outsider)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{foreign}"),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn the_last_owner_cannot_step_down_or_leave(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.owner_row),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "last_owner");

    let (status, body) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/members/{}", f.owner_row),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "last_owner");
}

#[sqlx::test]
async fn anyone_may_leave_but_only_owners_and_admins_remove_others(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/members/{}", f.owner_row),
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/members/{}", f.member_row),
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "a member may leave");
}

#[sqlx::test]
async fn an_admin_invites_members_but_never_owners_or_admins(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "email": "new@example.com", "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "email": "New@Example.com ", "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        body["email"], "new@example.com",
        "stored lowercased and trimmed"
    );
    assert_eq!(body["status"], "pending");
}

#[sqlx::test]
async fn a_member_cannot_invite_or_list_invitations(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.member_token),
        Some(f.org),
        Some(json!({ "email": "new@example.com", "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &f.app,
        Method::GET,
        "/org/invitations",
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn a_second_pending_invitation_or_an_existing_member_conflicts(pool: PgPool) {
    let f = fixture(pool).await;
    let invite = json!({ "email": "fresh@example.com", "role": "member" });
    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(invite.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(invite),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "CONFLICT");

    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "email": "member@example.com", "role": "member" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "an existing member is not invited again"
    );
}

#[sqlx::test]
async fn revoking_is_scoped_to_the_org(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let (_, created) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "email": "gone@example.com", "role": "member" })),
    )
    .await;
    let id = created["id"].as_str().unwrap().to_owned();

    let outsider = insert_user(&pool, "outsider", "out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/invitations/{id}"),
        Some(&f.owner_token),
        Some(other_org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the owner is not a member of the other org"
    );

    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/invitations/{id}"),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, listed) = send(
        &f.app,
        Method::GET,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(listed["data"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn a_role_change_is_audited_with_before_and_after(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.member_row),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (changes,): (serde_json::Value,) = sqlx::query_as(
        "SELECT changes FROM app.audit_log WHERE org_id = $1 AND action = 'member.update_role'",
    )
    .bind(f.org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(changes["before"]["role"], "member");
    assert_eq!(changes["after"]["role"], "admin");
}
