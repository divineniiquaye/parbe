// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct Fixture {
    app: axum::Router,
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner_token: String,
    manager_token: String,
    cleaner_token: String,
    maintenance_token: String,
    admin_token: String,
    manager_member: Uuid,
    cleaner_member: Uuid,
    owner_member: Uuid,
    admin_member: Uuid,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "o-sub", "owner@example.com", "Owen Owner").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let manager = insert_user(&pool, "m-sub", "manager@example.com", "Mo Manager").await;
    let cleaner = insert_user(&pool, "c-sub", "cleaner@example.com", "Casey Clean").await;
    let fixit = insert_user(&pool, "x-sub", "fixit@example.com", "Frank Fixit").await;
    let admin = insert_user(&pool, "a-sub", "admin@example.com", "Ada Admin").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, admin, "admin").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;

    let member_id = |user: Uuid| {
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
    let owner_member = member_id(owner).await;
    let manager_member = member_id(manager).await;
    let cleaner_member = member_id(cleaner).await;
    let admin_member = member_id(admin).await;

    let app = app(state_with_db(pool.clone(), &keys));
    Fixture {
        owner_token: token_for(&keys, "o-sub", "owner@example.com", "Owen Owner"),
        manager_token: token_for(&keys, "m-sub", "manager@example.com", "Mo Manager"),
        cleaner_token: token_for(&keys, "c-sub", "cleaner@example.com", "Casey Clean"),
        maintenance_token: token_for(&keys, "x-sub", "fixit@example.com", "Frank Fixit"),
        admin_token: token_for(&keys, "a-sub", "admin@example.com", "Ada Admin"),
        app,
        keys,
        pool,
        org,
        manager_member,
        cleaner_member,
        owner_member,
        admin_member,
    }
}

#[sqlx::test]
async fn any_member_reads_org_with_their_role(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.cleaner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Coastline Stays");
    assert_eq!(body["myRole"], "cleaner");
    assert_eq!(body["defaultCurrency"], "USD");
}

#[sqlx::test]
async fn non_member_and_other_org_are_403_on_org_routes(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let outsider_owner = insert_user(&pool, "outsider", "out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, outsider_owner, "Elsewhere").await;
    // A storefront owner who is not a member of the other org.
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

    // A member of a non-storefront org is refused too: the membership grants nothing.
    let storefront_owner: Uuid =
        sqlx::query_scalar("SELECT user_id FROM app.members WHERE id = $1")
            .bind(f.owner_member)
            .fetch_one(&pool)
            .await
            .unwrap();
    add_member(&pool, other_org, storefront_owner, "owner").await;
    for header in [other_org, Uuid::new_v4()] {
        let (status, body) = send(
            &f.app,
            Method::GET,
            "/org",
            Some(&f.owner_token),
            Some(header),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["error"]["code"], "FORBIDDEN");
    }
}

#[sqlx::test]
async fn only_owner_patches_org_settings(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        "/org",
        Some(&f.manager_token),
        Some(f.org),
        Some(json!({ "name": "Nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        "/org",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "name": "Coastline Stays Co", "timezone": "America/New_York", "defaultCurrency": "EUR" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Coastline Stays Co");
    assert_eq!(body["defaultCurrency"], "EUR");

    let audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'org.update'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(audit, 1);
}

#[sqlx::test]
async fn org_patch_validates_currency_timezone_and_name(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        "/org",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "defaultCurrency": "usd", "timezone": "not a zone", "name": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = &body["error"]["details"]["fields"];
    assert!(fields["defaultCurrency"].is_string());
    assert!(fields["timezone"].is_string());
    assert!(fields["name"].is_string());
}

#[sqlx::test]
async fn members_list_is_owner_admin_and_manager_only_and_filterable(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org/members",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 5);
    assert!(body["nextCursor"].is_null());

    let (status, _) = send(
        &f.app,
        Method::GET,
        "/org/members",
        Some(&f.manager_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &f.app,
        Method::GET,
        "/org/members",
        Some(&f.admin_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for token in [&f.cleaner_token, &f.maintenance_token] {
        let (status, _) = send(
            &f.app,
            Method::GET,
            "/org/members",
            Some(token),
            Some(f.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org/members?role=cleaner",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["role"], "cleaner");
}

#[sqlx::test]
async fn only_owner_changes_roles_and_cross_org_member_is_404(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let path = format!("/org/members/{}", f.cleaner_member);
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &path,
        Some(&f.manager_token),
        Some(f.org),
        Some(json!({ "role": "maintenance" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A member id from a different org is invisible here: 404, not 403.
    let outsider = insert_user(&pool, "elsewhere-m", "em@example.com", "Em").await;
    let other_org = insert_other_org(&pool, outsider, "Other").await;
    let other_member: Uuid = sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1")
        .bind(other_org)
        .fetch_one(&pool)
        .await
        .unwrap();
    let foreign = format!("/org/members/{other_member}");
    for (method, body) in [
        (Method::PATCH, Some(json!({ "role": "manager" }))),
        (Method::DELETE, None),
    ] {
        let (status, _) = send(
            &f.app,
            method,
            &foreign,
            Some(&f.owner_token),
            Some(f.org),
            body,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let unchanged: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.members WHERE id = $1 AND role = 'owner'")
            .bind(other_member)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(unchanged, 1, "the foreign member is unchanged");

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &path,
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "maintenance" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["role"], "maintenance");
}

#[sqlx::test]
async fn demoting_or_removing_the_last_owner_is_422(pool: PgPool) {
    let f = fixture(pool).await;
    let owner_path = format!("/org/members/{}", f.owner_member);
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &owner_path,
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "manager" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "last_owner");

    let (status, body) = send(
        &f.app,
        Method::DELETE,
        &owner_path,
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "last_owner");
}

#[sqlx::test]
async fn second_owner_lets_the_first_step_down(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.manager_member),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "owner" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.owner_member),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "manager" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "another owner exists, so demotion is allowed"
    );
}

#[sqlx::test]
async fn owner_removes_a_member_and_their_open_work_is_unassigned(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune') RETURNING id",
    )
    .bind(f.org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let cleaner_user: Uuid = sqlx::query_scalar("SELECT user_id FROM app.members WHERE id = $1")
        .bind(f.cleaner_member)
        .fetch_one(&pool)
        .await
        .unwrap();
    let task: Uuid = sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, scheduled_for, assignee_user_id)
         VALUES ($1, $2, 'adhoc', '2026-12-05', $3) RETURNING id",
    )
    .bind(f.org)
    .bind(property)
    .bind(cleaner_user)
    .fetch_one(&pool)
    .await
    .unwrap();

    let path = format!("/org/members/{}", f.cleaner_member);
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &path,
        Some(&f.manager_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "managers cannot remove others"
    );

    let (status, body) = send(
        &f.app,
        Method::DELETE,
        &path,
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    let assignee: Option<Uuid> =
        sqlx::query_scalar("SELECT assignee_user_id FROM app.cleaning_tasks WHERE id = $1")
            .bind(task)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(assignee.is_none(), "open task is unassigned");
}

#[sqlx::test]
async fn anyone_may_remove_themselves_but_not_the_last_owner(pool: PgPool) {
    let f = fixture(pool).await;
    let path = format!("/org/members/{}", f.cleaner_member);
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &path,
        Some(&f.cleaner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "self-removal is allowed for any role"
    );

    let owner_path = format!("/org/members/{}", f.owner_member);
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &owner_path,
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn invite_known_user_joins_immediately(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let known = insert_user(&pool, "known-sub", "known@example.com", "Known").await;
    verify_email(&pool, known).await;
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "email": "Known@Example.com", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["result"], "member_added");
    assert_eq!(body["member"]["email"], "known@example.com");
    assert_eq!(body["member"]["role"], "cleaner");

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "email": "known@example.com", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "already a member");
    assert_eq!(body["error"]["code"], "CONFLICT");
}

#[sqlx::test]
async fn invite_known_but_unverified_user_waits_for_a_verified_email(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let squatter = insert_user(&pool, "unv-sub", "unverified@example.com", "Unverified").await;
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "email": "unverified@example.com", "role": "manager" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "invited");
    let memberships: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.members WHERE user_id = $1")
            .bind(squatter)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(memberships, 0);
}

#[sqlx::test]
async fn invite_unknown_email_creates_pending_invitation_and_duplicates_conflict(pool: PgPool) {
    let f = fixture(pool).await;
    let invite = json!({ "email": "new@example.com", "role": "cleaner" });
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(invite.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["result"], "invited");
    assert_eq!(body["invitation"]["status"], "pending");
    assert_eq!(body["invitation"]["invitedBy"]["name"], "Owen Owner");
    let invitation_id = body["invitation"]["id"].as_str().unwrap().to_owned();

    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.owner_token),
        Some(f.org),
        Some(invite),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org/invitations",
        Some(&f.manager_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 1);

    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/invitations/{invitation_id}"),
        Some(&f.manager_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/invitations/{invitation_id}"),
        Some(&f.manager_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "already revoked");
}

#[sqlx::test]
async fn managers_invite_staff_but_never_owners(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.manager_token),
        Some(f.org),
        Some(json!({ "email": "boss@example.com", "role": "owner" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.manager_token),
        Some(f.org),
        Some(json!({ "email": "helper@example.com", "role": "maintenance" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    for token in [&f.cleaner_token, &f.maintenance_token] {
        let (status, _) = send(
            &f.app,
            Method::POST,
            "/org/invitations",
            Some(token),
            Some(f.org),
            Some(json!({ "email": "nope@example.com", "role": "cleaner" })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}

#[sqlx::test]
async fn invitation_revoke_is_scoped_to_the_org(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let outsider = insert_user(&pool, "elsewhere-i", "ei@example.com", "Ei").await;
    let other_org = insert_other_org(&pool, outsider, "Other Inc").await;
    let foreign_invitation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.invitations (org_id, email, role, invited_by) VALUES ($1, 'x@example.com', 'cleaner', $2) RETURNING id",
    )
    .bind(other_org)
    .bind(outsider)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &format!("/org/invitations/{foreign_invitation}"),
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn role_change_is_audited_with_before_and_after(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &format!("/org/members/{}", f.cleaner_member),
        Some(&f.owner_token),
        Some(f.org),
        Some(json!({ "role": "maintenance" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let changes: Value =
        sqlx::query_scalar("SELECT changes FROM app.audit_log WHERE action = 'member.update_role'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(changes["before"]["role"], "cleaner");
    assert_eq!(changes["after"]["role"], "maintenance");
}

// ---------------------------------------------------------------------------------------------
// Invitation email status and resend (EB-06, `docs/contracts/api.md` §3).
// ---------------------------------------------------------------------------------------------

struct InviteWorld {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    env: &'static str,
}

impl InviteWorld {
    fn app(&self) -> Router {
        app(state_with_db(self.pool.clone(), &self.keys).with_app_env(self.env))
    }
}

async fn invite_world(pool: PgPool, env: &'static str) -> InviteWorld {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "i-owner", "owner@invite.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    sqlx::query("UPDATE app.organizations SET is_storefront = true WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    let manager = insert_user(&pool, "i-manager", "manager@invite.test", "Mina").await;
    add_member(&pool, org, manager, "manager").await;
    let cleaner = insert_user(&pool, "i-cleaner", "cleaner@invite.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    InviteWorld {
        owner: token_for(&keys, "i-owner", "owner@invite.test", "Owen"),
        manager: token_for(&keys, "i-manager", "manager@invite.test", "Mina"),
        cleaner: token_for(&keys, "i-cleaner", "cleaner@invite.test", "Kofi"),
        keys,
        pool,
        org,
        env,
    }
}

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    org: Uuid,
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, Value) {
    use axum::body::Body;
    use axum::http::Request;
    let builder = Request::builder()
        .method(method)
        .uri(path)
        .header("authorization", format!("Bearer {token}"))
        .header("x-org-id", org.to_string());
    let request = match body {
        Some(value) => builder
            .header("content-type", "application/json")
            .body(Body::from(value.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, headers, json)
}

#[sqlx::test]
async fn a_known_email_joins_without_any_email_status(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let known = insert_user(&w.pool, "i-known", "known@invite.test", "Known").await;
    verify_email(&w.pool, known).await;
    let app = w.app();

    let (status, _, body) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "email": "known@invite.test", "role": "cleaner" })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "member_added");
    assert!(
        body.get("emailStatus").is_none(),
        "no email is sent for a member_added: {body}"
    );
}

#[sqlx::test]
async fn an_invited_email_reports_skipped_in_development_and_logs_the_row_as_logged(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let app = w.app();

    let (status, _, body) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "email": "fresh@invite.test", "role": "cleaner" })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "invited");
    assert_eq!(
        body["emailStatus"], "skipped",
        "api.md §3 values only: nothing was sent"
    );
    assert_eq!(body["invitation"]["email"], "fresh@invite.test");
    let (status_in_log,): (String,) = sqlx::query_as(
        "SELECT status::text FROM app.notification_log WHERE org_id = $1 AND template = 'staff_invitation'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        status_in_log, "logged",
        "the log row keeps the log sender's status"
    );
}

#[sqlx::test]
async fn resending_is_owner_and_manager_only_and_capped_at_three_an_hour(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let app = w.app();
    let (_, _, created) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "email": "again@invite.test", "role": "cleaner" })),
    )
    .await;
    let id = created["invitation"]["id"].as_str().unwrap().to_owned();
    let path = format!("/org/invitations/{id}/resend");

    let (status, _, _) = call(&app, Method::POST, &path, &w.cleaner, w.org, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "a cleaner cannot resend");

    for attempt in 1..=3 {
        let (status, _, body) = call(&app, Method::POST, &path, &w.manager, w.org, None).await;
        assert_eq!(status, StatusCode::OK, "attempt {attempt}: {body}");
        assert_eq!(body["emailStatus"], "skipped");
    }

    let (status, headers, body) = call(&app, Method::POST, &path, &w.owner, w.org, None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "RATE_LIMITED");
    let retry: i64 = headers[axum::http::header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((3000..=3600).contains(&retry), "retry {retry}");

    let (audited,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM app.audit_log
          WHERE org_id = $1 AND entity_type = 'invitation' AND action = 'invitation.resend'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(audited, 3, "one audit row per resend that was sent");
    let (logged,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM app.notification_log WHERE org_id = $1 AND template = 'staff_invitation'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        logged, 4,
        "the invitation and its three resends each have a log row"
    );
}

#[sqlx::test]
async fn only_a_pending_invitation_can_be_resent(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let app = w.app();
    let (_, _, created) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "email": "gone@invite.test", "role": "cleaner" })),
    )
    .await;
    let id = created["invitation"]["id"].as_str().unwrap().to_owned();
    let (revoked, _, _) = call(
        &app,
        Method::DELETE,
        &format!("/org/invitations/{id}"),
        &w.owner,
        w.org,
        None,
    )
    .await;
    assert_eq!(revoked, StatusCode::NO_CONTENT);

    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/org/invitations/{id}/resend"),
        &w.owner,
        w.org,
        None,
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "invitation_not_pending");
}

#[sqlx::test]
async fn another_orgs_invitation_is_404_on_resend(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let stranger = insert_user(&w.pool, "i-stranger", "stranger@elsewhere.test", "Stra").await;
    let other_org = insert_other_org(&w.pool, stranger, "Elsewhere").await;
    let foreign: Uuid = sqlx::query_scalar(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         VALUES ($1, 'foreign@elsewhere.test', 'cleaner', $2) RETURNING id",
    )
    .bind(other_org)
    .bind(stranger)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    let app = w.app();

    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/org/invitations/{foreign}/resend"),
        &w.owner,
        w.org,
        None,
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[sqlx::test]
async fn a_resend_without_a_provider_is_skipped_and_is_not_an_error(pool: PgPool) {
    let w = invite_world(pool, "production").await;
    let app = w.app();
    let (_, _, created) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "email": "later@invite.test", "role": "maintenance" })),
    )
    .await;
    assert_eq!(created["emailStatus"], "skipped");
    let id = created["invitation"]["id"].as_str().unwrap().to_owned();

    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/org/invitations/{id}/resend"),
        &w.owner,
        w.org,
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "emailStatus": "skipped" }));
}

#[sqlx::test]
async fn a_phone_invitation_is_pending_and_a_duplicate_conflicts(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let app = w.app();
    let (status, _, body) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "phone": "+233241234567", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "invited");
    assert!(body["invitation"]["email"].is_null(), "{body}");
    assert_eq!(body["invitation"]["phone"], "+233241234567");
    assert_eq!(body["smsStatus"], "skipped", "no provider in the test");
    assert!(body.get("emailStatus").is_none(), "{body}");

    let (status, _, body) = call(
        &app,
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "phone": "+233241234567", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[sqlx::test]
async fn a_known_phone_with_a_verified_phone_joins_at_once(pool: PgPool) {
    let w = invite_world(pool, "development").await;
    let known = insert_user(&w.pool, "i-known-phone", "phone@invite.test", "Ama").await;
    sqlx::query(
        "UPDATE app.users SET phone = '+233241234567', phone_verified = true WHERE id = $1",
    )
    .bind(known)
    .execute(&w.pool)
    .await
    .unwrap();

    let (status, _, body) = call(
        &w.app(),
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "phone": "+233 24 123 4567", "role": "cleaner" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "spaces are not E.164: {body}"
    );

    let (status, _, body) = call(
        &w.app(),
        Method::POST,
        "/org/invitations",
        &w.owner,
        w.org,
        Some(json!({ "phone": "+233241234567", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "member_added");
    assert_eq!(body["member"]["userId"], known.to_string());
    assert_eq!(body["member"]["role"], "cleaner");
}

#[sqlx::test]
async fn admins_manage_non_owner_roles_but_cannot_touch_owners_or_admins(pool: PgPool) {
    let f = fixture(pool).await;
    let cleaner_path = format!("/org/members/{}", f.cleaner_member);
    let owner_path = format!("/org/members/{}", f.owner_member);
    let admin_path = format!("/org/members/{}", f.admin_member);

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &cleaner_path,
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "role": "maintenance" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["role"], "maintenance");

    for (path, role) in [(&owner_path, "manager"), (&admin_path, "manager")] {
        let (status, _) = send(
            &f.app,
            Method::PATCH,
            path,
            Some(&f.admin_token),
            Some(f.org),
            Some(json!({ "role": role })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    let (status, _) = send(
        &f.app,
        Method::PATCH,
        &cleaner_path,
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "role": "admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &f.app,
        Method::DELETE,
        &owner_path,
        Some(&f.admin_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn admins_invite_operational_roles_but_not_owners_or_admins(pool: PgPool) {
    let f = fixture(pool).await;
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "email": "new-cleaner@example.com", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["result"], "invited");
    assert_eq!(body["invitation"]["role"], "cleaner");

    for role in ["owner", "admin"] {
        let (status, body) = send(
            &f.app,
            Method::POST,
            "/org/invitations",
            Some(&f.admin_token),
            Some(f.org),
            Some(json!({ "email": format!("new-{role}@example.com"), "role": role })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    }
}

#[sqlx::test]
async fn support_is_invited_by_the_team_but_cannot_invite(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let support = insert_user(&pool, "sup-sub", "support@example.com", "Sara Support").await;
    add_member(&pool, f.org, support, "support").await;
    let support_token = token_for(&f.keys, "sup-sub", "support@example.com", "Sara Support");

    for (token, who) in [
        (&f.owner_token, "owner"),
        (&f.admin_token, "admin"),
        (&f.manager_token, "manager"),
    ] {
        let (status, body) = send(
            &f.app,
            Method::POST,
            "/org/invitations",
            Some(token),
            Some(f.org),
            Some(json!({
                "email": format!("new-support-{who}@example.com"),
                "role": "support",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{who}: {body}");
        assert_eq!(body["invitation"]["role"], "support", "{who}");
    }

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/org/invitations",
        Some(&support_token),
        Some(f.org),
        Some(json!({ "email": "nope@example.com", "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    // The `role` filter decodes the new value too.
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org/members?role=support",
        Some(&f.owner_token),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{body}");
    assert_eq!(rows[0]["role"], "support");
    assert_eq!(rows[0]["email"], "support@example.com");
}

#[sqlx::test]
async fn admins_move_members_among_manager_support_cleaner_and_maintenance(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let support = insert_user(&pool, "sup2-sub", "support2@example.com", "Sam Support").await;
    add_member(&pool, f.org, support, "support").await;
    let support_member: Uuid =
        sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1 AND user_id = $2")
            .bind(f.org)
            .bind(support)
            .fetch_one(&pool)
            .await
            .unwrap();

    let cleaner_path = format!("/org/members/{}", f.cleaner_member);
    // An admin moves one member cleaner → support → maintenance → manager.
    for role in ["support", "maintenance", "manager"] {
        let (status, body) = send(
            &f.app,
            Method::PATCH,
            &cleaner_path,
            Some(&f.admin_token),
            Some(f.org),
            Some(json!({ "role": role })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "to {role}: {body}");
        assert_eq!(body["role"], role, "to {role}");
    }

    // A support member moves to cleaner, but an admin may not grant admin or owner.
    let support_path = format!("/org/members/{support_member}");
    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &support_path,
        Some(&f.admin_token),
        Some(f.org),
        Some(json!({ "role": "cleaner" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["role"], "cleaner");

    for role in ["admin", "owner"] {
        let (status, _) = send(
            &f.app,
            Method::PATCH,
            &support_path,
            Some(&f.admin_token),
            Some(f.org),
            Some(json!({ "role": role })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "an admin cannot grant {role}"
        );
    }
}
