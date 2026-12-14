// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::*;
use serde_json::{Value, json};
use superhost::auth::{Actor, AuthError, AuthUser, JwtVerifier, StaticJwks, TokenVerifier};
use superhost::state::AppState;
use tower::ServiceExt;

fn verifier_for(keys: &TestKeys) -> JwtVerifier {
    JwtVerifier::new(Arc::new(StaticJwks::new(keys.jwks())), ISSUER, AUDIENCE)
}

async fn verify(keys: &TestKeys, token: &str) -> Result<superhost::auth::VerifiedToken, AuthError> {
    verifier_for(keys).verify(token).await
}

fn with_claims(mut claims: Value, key: &str, value: Value) -> Value {
    claims[key] = value;
    claims
}

// ---- token verification (no database) -------------------------------------------

#[tokio::test]
async fn valid_token_verifies_and_lowercases_email() {
    let keys = TestKeys::new();
    let token = token_for(&keys, "user_123", "Demo@SuperHost.app", "Demo Host");
    let verified = verify(&keys, &token).await.expect("valid token");
    assert_eq!(verified.sub, "user_123");
    assert_eq!(verified.email, "demo@superhost.app");
    assert_eq!(verified.name, "Demo Host");
}

#[tokio::test]
async fn expired_token_is_rejected() {
    let keys = TestKeys::new();
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let claims = with_claims(valid_claims("u", "a@b.co", "A"), "exp", json!(now - 120));
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn expiry_inside_the_30_second_leeway_is_accepted() {
    let keys = TestKeys::new();
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let claims = with_claims(valid_claims("u", "a@b.co", "A"), "exp", json!(now - 10));
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert!(verify(&keys, &token).await.is_ok());
}

#[tokio::test]
async fn wrong_issuer_is_rejected() {
    let keys = TestKeys::new();
    let claims = with_claims(
        valid_claims("u", "a@b.co", "A"),
        "iss",
        json!("https://evil.test"),
    );
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn wrong_audience_is_rejected() {
    let keys = TestKeys::new();
    let claims = with_claims(
        valid_claims("u", "a@b.co", "A"),
        "aud",
        json!("https://other.test"),
    );
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn audience_list_containing_ours_is_accepted() {
    let keys = TestKeys::new();
    let claims = with_claims(
        valid_claims("u", "a@b.co", "A"),
        "aud",
        json!(["https://other.test", AUDIENCE]),
    );
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert!(verify(&keys, &token).await.is_ok());
}

#[tokio::test]
async fn hs256_token_is_rejected_even_with_a_known_kid() {
    let keys = TestKeys::new();
    let header = json!({ "alg": "HS256", "typ": "JWT", "kid": KID });
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap()),
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&valid_claims("u", "a@b.co", "A")).unwrap()),
    );
    let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode([7u8; 32]));
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn alg_none_is_rejected() {
    let keys = TestKeys::new();
    let header = json!({ "alg": "none", "typ": "JWT", "kid": KID });
    let token = format!(
        "{}.{}.",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap()),
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&valid_claims("u", "a@b.co", "A")).unwrap()),
    );
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn unknown_kid_is_rejected() {
    let keys = TestKeys::new();
    let header = json!({ "alg": "EdDSA", "typ": "JWT", "kid": "rotated-away" });
    let token = sign_jwt(&keys.signing, &header, &valid_claims("u", "a@b.co", "A"));
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn tampered_payload_is_rejected() {
    let keys = TestKeys::new();
    let token = token_for(&keys, "user_1", "a@b.co", "A");
    let mut parts: Vec<String> = token.split('.').map(str::to_owned).collect();
    let forged = with_claims(
        valid_claims("admin_999", "a@b.co", "A"),
        "name",
        json!("Mallory"),
    );
    parts[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&forged).unwrap());
    let tampered = parts.join(".");
    assert_eq!(verify(&keys, &tampered).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn signature_from_another_key_is_rejected() {
    let keys = TestKeys::new();
    let token = sign_jwt(
        &keys.other,
        &eddsa_header(),
        &valid_claims("u", "a@b.co", "A"),
    );
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn missing_exp_is_rejected() {
    let keys = TestKeys::new();
    let mut claims = valid_claims("u", "a@b.co", "A");
    claims.as_object_mut().unwrap().remove("exp");
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn missing_email_is_rejected() {
    let keys = TestKeys::new();
    let mut claims = valid_claims("u", "a@b.co", "A");
    claims.as_object_mut().unwrap().remove("email");
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    assert_eq!(verify(&keys, &token).await, Err(AuthError::Rejected));
}

#[tokio::test]
async fn garbage_is_rejected() {
    let keys = TestKeys::new();
    assert_eq!(verify(&keys, "not-a-jwt").await, Err(AuthError::Rejected));
    assert_eq!(verify(&keys, "").await, Err(AuthError::Rejected));
}

// ---- extractors over HTTP (database) ---------------------------------------------

fn probe_app(state: AppState) -> Router {
    Router::new()
        .route(
            "/probe/me",
            get(|user: AuthUser| async move {
                Json(json!({ "userId": user.user_id, "email": user.email, "name": user.name }))
            }),
        )
        .route(
            "/probe/org",
            get(|actor: Actor| async move {
                Json(json!({ "role": actor.role, "orgId": actor.org_id, "userId": actor.user_id }))
            }),
        )
        .with_state(state)
}

async fn call(app: Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    (status, json_body(response).await)
}

#[sqlx::test]
async fn missing_token_gets_401_envelope(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool, &keys));
    let (status, body) = call(app, Request::get("/probe/me").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
}

#[sqlx::test]
async fn forged_token_gets_401(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool, &keys));
    let forged = sign_jwt(
        &keys.other,
        &eddsa_header(),
        &valid_claims("u", "a@b.co", "A"),
    );
    let (status, body) = call(
        app,
        Request::get("/probe/me")
            .header("authorization", bearer(&forged))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
}

#[sqlx::test]
async fn wrong_audience_token_gets_401_over_http(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool, &keys));
    let claims = with_claims(
        valid_claims("u", "a@b.co", "A"),
        "aud",
        json!("https://other.test"),
    );
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    let (status, _) = call(
        app,
        Request::get("/probe/me")
            .header("authorization", bearer(&token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn valid_token_upserts_mirror_row_with_lowercased_email(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    let token = token_for(&keys, "ba-user-1", "Host@Example.com", "First Name");
    let (status, body) = call(
        app,
        Request::get("/probe/me")
            .header("authorization", bearer(&token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["email"], "host@example.com");

    let row: (String, String) =
        sqlx::query_as("SELECT email, name FROM app.users WHERE auth_user_id = 'ba-user-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row, ("host@example.com".into(), "First Name".into()));
}

#[sqlx::test]
async fn changed_email_or_name_updates_the_mirror_row(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    for (email, name) in [("old@example.com", "Old"), ("new@example.com", "New")] {
        let token = token_for(&keys, "ba-user-2", email, name);
        let (status, _) = call(
            app.clone(),
            Request::get("/probe/me")
                .header("authorization", bearer(&token))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let (email, name): (String, String) =
        sqlx::query_as("SELECT email, name FROM app.users WHERE auth_user_id = 'ba-user-2'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((email.as_str(), name.as_str()), ("new@example.com", "New"));
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.users WHERE auth_user_id = 'ba-user-2'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1, "upsert must not duplicate the user");
}

#[sqlx::test]
async fn org_route_without_x_org_id_is_400(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool, &keys));
    let token = token_for(&keys, "ba-user-3", "u3@example.com", "U3");
    let (status, body) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert!(body["error"]["details"]["fields"]["X-Org-Id"].is_string());
}

#[sqlx::test]
async fn org_route_with_malformed_x_org_id_is_400(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool, &keys));
    let token = token_for(&keys, "ba-user-4", "u4@example.com", "U4");
    let (status, body) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&token))
            .header("x-org-id", "not-a-uuid")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
}

#[sqlx::test]
async fn non_member_gets_403_for_an_org(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "owner-a", "owner-a@example.com", "Owner A").await;
    let org = insert_org(&pool, owner, "Org A").await;
    let outsider = token_for(&keys, "outsider-1", "outsider@example.com", "Outsider");
    let app = probe_app(state_with_db(pool, &keys));
    let (status, body) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&outsider))
            .header("x-org-id", org.to_string())
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "FORBIDDEN");
}

#[sqlx::test]
async fn member_gets_their_membership_role(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "owner-b", "owner-b@example.com", "Owner B").await;
    let org = insert_org(&pool, owner, "Org B").await;
    let cleaner = insert_user(&pool, "cleaner-b", "cleaner-b@example.com", "Cleaner B").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let token = token_for(&keys, "cleaner-b", "cleaner-b@example.com", "Cleaner B");
    let app = probe_app(state_with_db(pool, &keys));
    let (status, body) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&token))
            .header("x-org-id", org.to_string())
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["role"], "cleaner");
}

#[sqlx::test]
async fn role_claim_in_the_token_is_ignored(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "owner-c", "owner-c@example.com", "Owner C").await;
    let org = insert_org(&pool, owner, "Org C").await;
    let maintenance = insert_user(&pool, "fix-c", "fix-c@example.com", "Fix C").await;
    add_member(&pool, org, maintenance, "maintenance").await;
    // The token claims owner; membership says maintenance. Membership wins.
    let claims = with_claims(
        valid_claims("fix-c", "fix-c@example.com", "Fix C"),
        "role",
        json!("owner"),
    );
    let token = sign_jwt(&keys.signing, &eddsa_header(), &claims);
    let app = probe_app(state_with_db(pool, &keys));
    let (status, body) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&token))
            .header("x-org-id", org.to_string())
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["role"], "maintenance");
}

#[sqlx::test]
async fn token_for_org_a_cannot_act_in_org_b(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "owner-d", "owner-d@example.com", "Owner D").await;
    let org_a = insert_org(&pool, owner, "Org D1").await;
    let org_b = insert_org(&pool, owner, "Org D2").await;
    let _ = org_a;
    let stranger = insert_user(&pool, "stranger-d", "stranger-d@example.com", "Stranger").await;
    add_member(&pool, org_a, stranger, "cleaner").await;
    let token = token_for(&keys, "stranger-d", "stranger-d@example.com", "Stranger");
    let app = probe_app(state_with_db(pool, &keys));
    let (status, _) = call(
        app,
        Request::get("/probe/org")
            .header("authorization", bearer(&token))
            .header("x-org-id", org_b.to_string())
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn missing_database_turns_authenticated_routes_into_500() {
    let keys = TestKeys::new();
    let app = probe_app(AppState::new(None, Some(verifier(&keys))));
    let token = token_for(&keys, "no-db", "nodb@example.com", "No DB");
    let (status, body) = call(
        app,
        Request::get("/probe/me")
            .header("authorization", bearer(&token))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"]["code"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["message"], "Something went wrong.");
}

// ---- claims mirror into app.users (EB-03, api.md §0.2) ----------------------------

fn token_with_claims(keys: &TestKeys, sub: &str, extra: Value) -> String {
    let mut claims = valid_claims(sub, &format!("{sub}@example.com"), "Mirror");
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            claims.as_object_mut().unwrap().remove(key);
        } else {
            claims[key] = value.clone();
        }
    }
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

async fn mirror_of(pool: &sqlx::PgPool, sub: &str) -> (bool, Option<String>, bool) {
    sqlx::query_as(
        "SELECT email_verified, phone, phone_verified FROM app.users WHERE auth_user_id = $1",
    )
    .bind(sub)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn hit_probe(app: Router, token: &str) -> StatusCode {
    call(
        app,
        Request::get("/probe/me")
            .header("authorization", bearer(token))
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .0
}

#[tokio::test]
async fn verified_phone_claims_are_read_into_the_verified_token() {
    let keys = TestKeys::new();
    let token = token_with_claims(
        &keys,
        "phone-read",
        json!({ "phoneNumber": " +233244123456 ", "phoneNumberVerified": true }),
    );
    let verified = verify(&keys, &token).await.expect("valid token");
    assert_eq!(
        verified.phone.as_deref(),
        Some("+233244123456"),
        "trimmed E.164"
    );
    assert!(verified.phone_verified);
}

#[tokio::test]
async fn absent_phone_claims_read_as_no_phone_and_unverified() {
    let keys = TestKeys::new();
    let token = token_with_claims(&keys, "phone-absent", json!({}));
    let verified = verify(&keys, &token).await.expect("valid token");
    assert_eq!(verified.phone, None);
    assert!(!verified.phone_verified);
}

#[sqlx::test]
async fn verified_email_and_phone_claims_are_mirrored_into_app_users(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    let token = token_with_claims(
        &keys,
        "mirror-verified",
        json!({ "phoneNumber": "+233244123456", "phoneNumberVerified": true }),
    );
    assert_eq!(hit_probe(app, &token).await, StatusCode::OK);
    assert_eq!(
        mirror_of(&pool, "mirror-verified").await,
        (true, Some("+233244123456".to_owned()), true)
    );
}

#[sqlx::test]
async fn absent_claims_mirror_as_false_and_null(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    // No emailVerified, no phone claims at all.
    let token = token_with_claims(&keys, "mirror-absent", json!({ "emailVerified": null }));
    assert_eq!(hit_probe(app, &token).await, StatusCode::OK);
    assert_eq!(
        mirror_of(&pool, "mirror-absent").await,
        (false, None, false)
    );
}

#[sqlx::test]
async fn a_later_token_without_the_claims_clears_the_mirror(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    let verified = token_with_claims(
        &keys,
        "mirror-clear",
        json!({ "phoneNumber": "+233244123456", "phoneNumberVerified": true }),
    );
    assert_eq!(hit_probe(app.clone(), &verified).await, StatusCode::OK);
    assert_eq!(
        mirror_of(&pool, "mirror-clear").await,
        (true, Some("+233244123456".to_owned()), true)
    );

    // The mirror follows the latest token on every authenticated request, as the email and name do.
    let bare = token_with_claims(
        &keys,
        "mirror-clear",
        json!({ "emailVerified": null, "phoneNumber": null, "phoneNumberVerified": null }),
    );
    assert_eq!(hit_probe(app, &bare).await, StatusCode::OK);
    assert_eq!(mirror_of(&pool, "mirror-clear").await, (false, None, false));
}

#[sqlx::test]
async fn malformed_phone_is_stored_as_null_and_never_verified(pool: sqlx::PgPool) {
    let keys = TestKeys::new();
    let app = probe_app(state_with_db(pool.clone(), &keys));
    // A national number without the country code is not E.164; a verified flag on no number means nothing.
    let token = token_with_claims(
        &keys,
        "mirror-bad-phone",
        json!({ "phoneNumber": "0244123456", "phoneNumberVerified": true }),
    );
    assert_eq!(hit_probe(app, &token).await, StatusCode::OK);
    assert_eq!(
        mirror_of(&pool, "mirror-bad-phone").await,
        (true, None, false)
    );
}
