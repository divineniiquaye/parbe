// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::*;
use parbe::rate_limit::RateLimitConfig;
use parbe::state::AppState;
use sqlx::PgPool;
use uuid::Uuid;

/// Two members and a stranger. The organization may make `org_requests` requests in each minute.
struct Fixture {
    app: axum::Router,
    org: Uuid,
    owner_token: String,
    admin_token: String,
    member_token: String,
    stranger_token: String,
}

async fn fixture(pool: PgPool, org_requests: u32) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "rl-owner", "rl-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Limited Works").await;
    let admin = insert_user(&pool, "rl-admin", "rl-admin@example.com", "Ada").await;
    let member = insert_user(&pool, "rl-member", "rl-member@example.com", "Mo").await;
    add_member(&pool, org, admin, "admin").await;
    add_member(&pool, org, member, "member").await;
    insert_user(&pool, "rl-stranger", "rl-stranger@example.com", "Sam").await;

    let config = RateLimitConfig {
        requests: 120,
        org_requests,
        window: Duration::from_secs(60),
        trust_proxy: false,
    };
    let state = AppState::new(Some(pool), Some(verifier(&keys))).with_org_limit(&config);
    Fixture {
        app: app(state),
        org,
        owner_token: token_for(&keys, "rl-owner", "rl-owner@example.com", "Owen"),
        admin_token: token_for(&keys, "rl-admin", "rl-admin@example.com", "Ada"),
        member_token: token_for(&keys, "rl-member", "rl-member@example.com", "Mo"),
        stranger_token: token_for(&keys, "rl-stranger", "rl-stranger@example.com", "Sam"),
    }
}

async fn read_org(f: &Fixture, token: &str) -> StatusCode {
    send(&f.app, Method::GET, "/org", Some(token), Some(f.org), None)
        .await
        .0
}

#[sqlx::test]
async fn a_member_is_refused_once_the_organization_allowance_is_spent(pool: PgPool) {
    let f = fixture(pool, 2).await;
    assert_eq!(read_org(&f, &f.member_token).await, StatusCode::OK);
    assert_eq!(read_org(&f, &f.member_token).await, StatusCode::OK);

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.member_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
}

#[sqlx::test]
async fn members_share_the_organization_allowance(pool: PgPool) {
    // The count is per organization, so one busy member cannot be spent past by another's requests.
    let f = fixture(pool, 2).await;
    assert_eq!(read_org(&f, &f.member_token).await, StatusCode::OK);
    assert_eq!(read_org(&f, &f.admin_token).await, StatusCode::OK);
    assert_eq!(
        read_org(&f, &f.owner_token).await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[sqlx::test]
async fn a_stranger_cannot_spend_another_organization_allowance(pool: PgPool) {
    // The org id comes from a header and is trusted only after the membership check. Refused strangers must not
    // count against the organization, or anyone could lock its members out by naming its id.
    let f = fixture(pool, 2).await;
    for _ in 0..5 {
        assert_eq!(read_org(&f, &f.stranger_token).await, StatusCode::FORBIDDEN);
    }

    assert_eq!(read_org(&f, &f.member_token).await, StatusCode::OK);
    assert_eq!(read_org(&f, &f.member_token).await, StatusCode::OK);
    assert_eq!(
        read_org(&f, &f.member_token).await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[sqlx::test]
async fn without_an_org_limit_members_are_not_refused_by_it(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "rl-off-owner", "rl-off-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Unlimited Works").await;
    let token = token_for(&keys, "rl-off-owner", "rl-off-owner@example.com", "Owen");
    let state = AppState::new(Some(pool), Some(verifier(&keys)));
    let app = app(state);
    for _ in 0..5 {
        let (status, _) = send(&app, Method::GET, "/org", Some(&token), Some(org), None).await;
        assert_eq!(status, StatusCode::OK);
    }
}
