// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const STAFF_READS: [&str; 6] = [
    "/org",
    "/org/members",
    "/properties",
    "/reservations",
    "/integrations",
    "/dashboard",
];

fn token_with(keys: &TestKeys, sub: &str, email: &str, extra: Value) -> String {
    let mut claims = valid_claims(sub, email, "Ama Mensah");
    for (key, value) in extra.as_object().unwrap() {
        claims[key] = value.clone();
    }
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

async fn storefront(pool: &PgPool) -> (Uuid, Uuid) {
    let owner = insert_user(pool, "sf-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(pool, owner, "Ebaar Homes").await;
    (org, owner)
}

fn owner_token(keys: &TestKeys) -> String {
    token_for(keys, "sf-owner", "owner@ebaarhomes.test", "Owen")
}

async fn get_with_org_header(app: &Router, path: &str, token: &str, org: &str) -> StatusCode {
    let request = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header("authorization", bearer(token))
        .header("x-org-id", org)
        .body(Body::empty())
        .unwrap();
    app.clone().oneshot(request).await.unwrap().status()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

// ---- the token ------------------------------------------------------------------------------

#[sqlx::test]
async fn guest_routes_need_a_token_from_the_single_issuer(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool).await;
    let app = app(state_with_db(pool.clone(), &keys));
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let good = || valid_claims("intruder", "intruder@example.com", "Intruder");
    let mut wrong_issuer = good();
    wrong_issuer["iss"] = json!("https://ebaarhomes.com");
    let mut wrong_audience = good();
    wrong_audience["aud"] = json!("https://ebaarhomes.com");
    let mut expired = good();
    expired["exp"] = json!(now - 120);
    let refused = [
        (
            "wrong issuer",
            sign_jwt(&keys.signing, &eddsa_header(), &wrong_issuer),
        ),
        (
            "wrong audience",
            sign_jwt(&keys.signing, &eddsa_header(), &wrong_audience),
        ),
        (
            "expired",
            sign_jwt(&keys.signing, &eddsa_header(), &expired),
        ),
        (
            "another key",
            sign_jwt(&keys.other, &eddsa_header(), &good()),
        ),
        ("not a token", "not-a-jwt".to_owned()),
    ];

    let (status, body) = send(&app, Method::GET, "/guest/me", None, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "no token: {body}");
    for (why, token) in &refused {
        let (status, body) = send(&app, Method::GET, "/guest/me", Some(token), None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{why}: {body}");
        assert_eq!(body["error"]["code"], "UNAUTHENTICATED", "{why}");
    }
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM app.users WHERE auth_user_id = 'intruder'"
        )
        .await,
        0,
        "a refused token mirrors no user"
    );
}

// ---- a guest on staff routes ----------------------------------------------------------------

#[sqlx::test]
async fn a_guest_reads_their_profile_and_is_refused_on_staff_routes(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _) = storefront(&pool).await;
    let app = app(state_with_db(pool.clone(), &keys));
    let guest = token_for(&keys, "g-ama", "Ama@Example.com", "Ama Mensah");

    let (status, body) = send(&app, Method::GET, "/guest/me", Some(&guest), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["email"], "ama@example.com");

    for path in STAFF_READS {
        let (status, body) = send(&app, Method::GET, path, Some(&guest), None, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (status, body) = send(&app, Method::GET, path, Some(&guest), Some(org), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
        assert_eq!(body["error"]["code"], "FORBIDDEN", "{path}");
    }
    let (status, _) = send(
        &app,
        Method::POST,
        "/properties",
        Some(&guest),
        Some(org),
        Some(json!({ "name": "Mine now" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(&app, Method::POST, "/onboarding", Some(&guest), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["memberships"], json!([]));
    assert_eq!(body["isStaff"], false);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM app.members").await,
        1,
        "only the storefront owner: a guest never gets a membership"
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM app.properties").await, 0);
}

#[sqlx::test]
async fn forged_role_and_org_claims_grant_nothing(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _) = storefront(&pool).await;
    let cleaner = insert_user(&pool, "sf-cleaner", "cleaner@ebaarhomes.test", "Kofi").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let app = app(state_with_db(pool, &keys));
    let claims = json!({
        "role": "owner", "roles": ["owner"], "orgId": org, "org_id": org, "isStaff": true,
        "memberships": [{ "orgId": org, "role": "owner" }]
    });
    let guest = token_with(&keys, "g-forger", "forger@example.com", claims.clone());

    for path in STAFF_READS {
        let (status, body) = send(&app, Method::GET, path, Some(&guest), Some(org), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
    }
    let (status, body) = send(&app, Method::GET, "/me", Some(&guest), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["isStaff"], false);
    assert_eq!(body["memberships"], json!([]));

    // A real cleaner whose token claims `owner` stays a cleaner.
    let cleaner = token_with(&keys, "sf-cleaner", "cleaner@ebaarhomes.test", claims);
    let (status, body) = send(
        &app,
        Method::PATCH,
        "/org",
        Some(&cleaner),
        Some(org),
        Some(json!({ "name": "Taken over" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, body) = send(&app, Method::GET, "/org", Some(&cleaner), Some(org), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["myRole"], "cleaner");
}

// ---- tenancy: only the storefront resolves ---------------------------------------------------

#[sqlx::test]
async fn only_the_storefront_org_resolves_as_the_active_org(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner) = storefront(&pool).await;
    // The same person also owns a legacy business org and a personal org from an earlier sign-up.
    let legacy = insert_other_org(&pool, owner, "Coastline Stays").await;
    let personal = insert_other_org(&pool, owner, "Owen's Stays").await;
    sqlx::query("UPDATE app.organizations SET is_personal = true WHERE id = $1")
        .bind(personal)
        .execute(&pool)
        .await
        .unwrap();
    let app = app(state_with_db(pool.clone(), &keys));
    let token = owner_token(&keys);

    for (why, header) in [
        ("legacy org", legacy),
        ("personal org", personal),
        ("unknown org", Uuid::new_v4()),
    ] {
        for path in STAFF_READS {
            let (status, body) =
                send(&app, Method::GET, path, Some(&token), Some(header), None).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{why} {path}: {body}");
        }
        let (status, _) = send(
            &app,
            Method::PATCH,
            "/org",
            Some(&token),
            Some(header),
            Some(json!({ "name": "Renamed" })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{why}: writes too");
    }
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM app.organizations WHERE name = 'Renamed'"
        )
        .await,
        0
    );

    let (status, body) = send(&app, Method::GET, "/org", Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["isStaff"], true);
    assert_eq!(
        body["memberships"],
        json!([{ "orgId": org, "orgName": "Ebaar Homes", "role": "owner", "isPersonal": false }]),
        "only the storefront membership is listed"
    );
}

#[sqlx::test]
async fn a_personal_org_is_refused_even_when_it_carries_the_storefront_flag(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _) = storefront(&pool).await;
    sqlx::query("UPDATE app.organizations SET is_personal = true WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    let app = app(state_with_db(pool, &keys));
    let token = owner_token(&keys);

    let (status, _) = send(&app, Method::GET, "/org", Some(&token), Some(org), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(body["isStaff"], false);
    assert_eq!(body["memberships"], json!([]));
}

#[sqlx::test]
async fn a_member_of_only_a_non_storefront_org_is_not_staff(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _) = storefront(&pool).await;
    let host = insert_user(&pool, "old-host", "host@example.com", "Hana").await;
    let legacy = insert_other_org(&pool, host, "Hana's Stays").await;
    let app = app(state_with_db(pool, &keys));
    let token = token_for(&keys, "old-host", "host@example.com", "Hana");

    for header in [org, legacy] {
        let (status, _) = send(&app, Method::GET, "/org", Some(&token), Some(header), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, body) = send(&app, Method::GET, "/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["isStaff"], false);
    assert_eq!(body["memberships"], json!([]));
    let (status, _) = send(&app, Method::GET, "/guest/me", Some(&token), None, None).await;
    assert_eq!(status, StatusCode::OK, "they are still a guest");
}

// ---- GET /v1/guest/me -------------------------------------------------------------------------

#[sqlx::test]
async fn guest_me_reports_exactly_the_contract_fields_from_the_claims(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool).await;
    let app = app(state_with_db(pool.clone(), &keys));
    let token = token_with(
        &keys,
        "g-full",
        "ama@example.com",
        json!({ "phoneNumber": "+233241234567", "phoneNumberVerified": true }),
    );

    let (status, body) = send(&app, Method::GET, "/guest/me", Some(&token), None, None).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let user_id: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'g-full'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        body,
        json!({
            "userId": user_id, "name": "Ama Mensah",
            "email": "ama@example.com", "emailVerified": true,
            "phone": "+233241234567", "phoneVerified": true,
            "openRequests": 0
        })
    );
}

#[sqlx::test]
async fn guest_me_hides_a_placeholder_email_and_never_calls_it_verified(pool: PgPool) {
    let keys = TestKeys::new();
    storefront(&pool).await;
    let app = app(state_with_db(pool, &keys));
    let token = token_with(
        &keys,
        "g-phone",
        "phone-0123456789abcdef@phone.ebaar.invalid",
        json!({ "emailVerified": true, "phoneNumber": "+233200000001" }),
    );

    let (status, body) = send(&app, Method::GET, "/guest/me", Some(&token), None, None).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["email"].is_null(), "{body}");
    assert_eq!(body["emailVerified"], false);
    assert_eq!(body["phone"], "+233200000001");
    assert_eq!(body["phoneVerified"], false, "no phoneNumberVerified claim");
}

#[sqlx::test]
async fn guest_routes_ignore_x_org_id(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner) = storefront(&pool).await;
    let other = insert_other_org(&pool, owner, "Coastline Stays").await;
    let app = app(state_with_db(pool, &keys));
    let token = token_for(&keys, "g-header", "header@example.com", "Hed");

    for header in [
        org.to_string(),
        other.to_string(),
        Uuid::new_v4().to_string(),
        "junk".to_owned(),
    ] {
        let status = get_with_org_header(&app, "/guest/me", &token, &header).await;
        assert_eq!(status, StatusCode::OK, "{header}");
    }
}

#[sqlx::test]
async fn guest_me_works_before_a_storefront_exists(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool, &keys));
    let token = token_for(&keys, "g-early", "early@example.com", "Early");

    let (status, body) = send(&app, Method::GET, "/guest/me", Some(&token), None, None).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["openRequests"], 0);
}

// ---- another guest's data --------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Home {
    org: Uuid,
    property: Uuid,
    listing: Uuid,
}

async fn home(pool: &PgPool, org: Uuid, token_seed: &str) -> Home {
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Osu Garden Flat') RETURNING id",
    )
    .bind(org)
    .fetch_one(pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu direct', 'GHS', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(token_seed.repeat(64))
    .fetch_one(pool)
    .await
    .unwrap();
    Home {
        org,
        property,
        listing,
    }
}

async fn booking(
    pool: &PgPool,
    home: Home,
    guest: Uuid,
    reference: &str,
    status: &str,
    hold_hours: Option<i32>,
    offset: i32,
) {
    sqlx::query(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, check_in, check_out,
            booking_ref, guest_user_id, hold_expires_at)
         VALUES ($1, $2, $3, 'website', $4::app.reservation_status, 'Guest',
                 CURRENT_DATE + $5, CURRENT_DATE + $5 + 2, $6, $7, now() + make_interval(hours => $8))",
    )
    .bind(home.org)
    .bind(home.property)
    .bind(home.listing)
    .bind(status)
    .bind(offset)
    .bind(reference)
    .bind(guest)
    .bind(hold_hours)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn open_requests_count_only_the_callers_live_storefront_requests(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, owner) = storefront(&pool).await;
    let other_org = insert_other_org(&pool, owner, "Elsewhere").await;
    let ours = home(&pool, org, "a").await;
    let theirs = home(&pool, other_org, "b").await;
    let ama = insert_user(&pool, "g-a", "ama@example.com", "Ama").await;
    let kojo = insert_user(&pool, "g-b", "kojo@example.com", "Kojo").await;
    booking(&pool, ours, ama, "EB-AAAAA1", "tentative", Some(5), 10).await;
    booking(&pool, ours, ama, "EB-AAAAA2", "tentative", Some(-1), 20).await;
    booking(&pool, ours, ama, "EB-AAAAA3", "confirmed", None, 30).await;
    booking(&pool, ours, ama, "EB-AAAAA4", "cancelled", Some(5), 40).await;
    booking(&pool, theirs, ama, "EB-AAAAA5", "tentative", Some(5), 50).await;
    booking(&pool, ours, kojo, "EB-BBBBB1", "tentative", Some(5), 60).await;
    booking(&pool, ours, kojo, "EB-BBBBB2", "tentative", Some(5), 70).await;
    let app = app(state_with_db(pool, &keys));

    for (sub, email, expected) in [
        ("g-a", "ama@example.com", 1),
        ("g-b", "kojo@example.com", 2),
        ("g-c", "new@example.com", 0),
    ] {
        let token = token_for(&keys, sub, email, "Guest");
        let (status, body) = send(&app, Method::GET, "/guest/me", Some(&token), None, None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["openRequests"], expected, "{sub}");
    }
}

#[sqlx::test]
async fn another_guests_booking_is_404(pool: PgPool) {
    let keys = TestKeys::new();
    let (org, _) = storefront(&pool).await;
    let ours = home(&pool, org, "c").await;
    let ama = insert_user(&pool, "g-a", "ama@example.com", "Ama").await;
    booking(&pool, ours, ama, "EB-7K3Q9P", "tentative", Some(5), 10).await;
    let app = app(state_with_db(pool, &keys));
    let kojo = token_for(&keys, "g-b", "kojo@example.com", "Kojo");

    for token in [&kojo, &owner_token(&keys)] {
        let (status, body) = send(
            &app,
            Method::GET,
            "/guest/bookings/EB-7K3Q9P",
            Some(token),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert!(!body.to_string().contains("Osu"), "{body}");
    }
}
