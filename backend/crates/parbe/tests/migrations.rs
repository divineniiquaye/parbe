// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

// These tests pin the constraints of the identity, tenancy and audit schema (migrations
// 0001–0003). Each runs on a fresh database with every migration applied, and asserts a
// rejection by SQLSTATE so a constraint that disappears fails loudly.

use sqlx::PgPool;
use uuid::Uuid;

const UNIQUE_VIOLATION: &str = "23505";
const CHECK_VIOLATION: &str = "23514";
const INVALID_TEXT_REPRESENTATION: &str = "22P02"; // unknown enum label

async fn make_user(pool: &PgPool, auth_user_id: &str, email: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name) VALUES ($1, $2, 'Test') RETURNING id",
    )
    .bind(auth_user_id)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn make_org(pool: &PgPool, owner: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ($1, $2) RETURNING id",
    )
    .bind(name)
    .bind(owner)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn sqlstate(err: &sqlx::Error) -> Option<String> {
    err.as_database_error()
        .and_then(|db| db.code().map(|code| code.into_owned()))
}

#[sqlx::test]
async fn auth_user_ids_and_emails_are_unique(pool: PgPool) {
    make_user(&pool, "auth-1", "one@example.com").await;

    let same_auth_id = sqlx::query(
        "INSERT INTO app.users (auth_user_id, email) VALUES ('auth-1', 'other@example.com')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&same_auth_id).as_deref(), Some(UNIQUE_VIOLATION));

    let same_email = sqlx::query(
        "INSERT INTO app.users (auth_user_id, email) VALUES ('auth-2', 'one@example.com')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&same_email).as_deref(), Some(UNIQUE_VIOLATION));
}

#[sqlx::test]
async fn one_membership_per_user_per_organization(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let member = make_user(&pool, "auth-member", "member@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;
    let other_org = make_org(&pool, owner, "Second Works").await;

    let add = |org: Uuid| {
        sqlx::query("INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, 'member')")
            .bind(org)
            .bind(member)
            .execute(&pool)
    };
    add(org).await.unwrap();

    let duplicate = add(org).await.unwrap_err();
    assert_eq!(sqlstate(&duplicate).as_deref(), Some(UNIQUE_VIOLATION));

    // The same user may belong to a different organization.
    add(other_org).await.unwrap();
}

#[sqlx::test]
async fn roles_are_limited_to_the_enum(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;

    // Only owner, admin and member exist; a role outside the enum is rejected.
    let err = sqlx::query(
        "INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, 'superuser'::app.member_role)",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(INVALID_TEXT_REPRESENTATION));
}

#[sqlx::test]
async fn only_one_pending_invitation_per_organization_and_email(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;
    let other_org = make_org(&pool, owner, "Second Works").await;

    let invite = |org: Uuid, email: &'static str| {
        sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO app.invitations (org_id, email, role, invited_by)
             VALUES ($1, $2, 'member', $3) RETURNING id",
        )
        .bind(org)
        .bind(email)
        .bind(owner)
        .fetch_one(&pool)
    };

    let first = invite(org, "new@example.com").await.unwrap();
    let duplicate = invite(org, "new@example.com").await.unwrap_err();
    assert_eq!(sqlstate(&duplicate).as_deref(), Some(UNIQUE_VIOLATION));

    // The same address may be invited to a different organization.
    invite(other_org, "new@example.com").await.unwrap();

    // Once revoked, the address can be invited again.
    sqlx::query("UPDATE app.invitations SET status = 'revoked' WHERE id = $1")
        .bind(first)
        .execute(&pool)
        .await
        .unwrap();
    invite(org, "new@example.com").await.unwrap();
}

#[sqlx::test]
async fn invitation_emails_are_stored_lowercase(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;

    let err = sqlx::query(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         VALUES ($1, 'New@Example.com', 'member', $2)",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
}

#[sqlx::test]
async fn default_currency_is_three_uppercase_letters(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;

    let err = sqlx::query(
        "INSERT INTO app.organizations (name, default_currency, created_by) VALUES ('Lower', 'usd', $1)",
    )
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));

    let default: String = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Defaulted', $1) RETURNING default_currency",
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(default, "USD");
}

#[sqlx::test]
async fn deleting_an_organization_removes_its_members_invitations_and_audit_rows(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;

    sqlx::query("INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, 'owner')")
        .bind(org)
        .bind(owner)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         VALUES ($1, 'new@example.com', 'member', $2)",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.audit_log (org_id, actor_user_id, action, entity_type)
         VALUES ($1, $2, 'organization.create', 'organization')",
    )
    .bind(org)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM app.organizations WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();

    let remaining: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM app.members WHERE org_id = $1)
              + (SELECT count(*) FROM app.invitations WHERE org_id = $1)
              + (SELECT count(*) FROM app.audit_log WHERE org_id = $1)",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, 0);
}

#[sqlx::test]
async fn audit_rows_outlive_their_actor(pool: PgPool) {
    let owner = make_user(&pool, "auth-owner", "owner@example.com").await;
    let actor = make_user(&pool, "auth-actor", "actor@example.com").await;
    let org = make_org(&pool, owner, "Harbour Works").await;

    sqlx::query(
        "INSERT INTO app.audit_log (org_id, actor_user_id, action, entity_type, entity_id)
         VALUES ($1, $2, 'member.update', 'member', $2)",
    )
    .bind(org)
    .bind(actor)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM app.users WHERE id = $1")
        .bind(actor)
        .execute(&pool)
        .await
        .unwrap();

    let (count, with_actor): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(actor_user_id) FROM app.audit_log WHERE org_id = $1",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        with_actor, 0,
        "a deleted actor becomes a system row, not a dangling id"
    );
}
