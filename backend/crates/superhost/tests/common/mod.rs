#![allow(dead_code)]
// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signer, SigningKey};
use jsonwebtoken::jwk::JwkSet;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::auth::{JwtVerifier, StaticJwks, TokenVerifier};
use superhost::state::AppState;
use uuid::Uuid;

pub const ISSUER: &str = "https://admin.superhost.test";
pub const AUDIENCE: &str = "https://admin.superhost.test";
pub const KID: &str = "test-kid";

pub struct TestKeys {
    pub signing: SigningKey,
    pub other: SigningKey,
}

impl TestKeys {
    pub fn new() -> Self {
        Self {
            signing: key_from_uuids(),
            other: key_from_uuids(),
        }
    }

    pub fn jwks(&self) -> JwkSet {
        jwks_for(&self.signing)
    }
}

impl Default for TestKeys {
    fn default() -> Self {
        Self::new()
    }
}

fn key_from_uuids() -> SigningKey {
    let mut seed = [0u8; 32];
    seed[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    seed[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    SigningKey::from_bytes(&seed)
}

pub fn jwks_for(signing: &SigningKey) -> JwkSet {
    let x = URL_SAFE_NO_PAD.encode(signing.verifying_key().to_bytes());
    serde_json::from_value(json!({
        "keys": [{ "kty": "OKP", "crv": "Ed25519", "x": x, "kid": KID, "alg": "EdDSA", "use": "sig" }]
    }))
    .expect("valid JWKS")
}

pub fn sign_jwt(signing: &SigningKey, header: &Value, payload: &Value) -> String {
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(header).unwrap()),
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(payload).unwrap()),
    );
    let signature = signing.sign(input.as_bytes()).to_bytes();
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature))
}

pub fn eddsa_header() -> Value {
    json!({ "alg": "EdDSA", "typ": "JWT", "kid": KID })
}

pub fn valid_claims(sub: &str, email: &str, name: &str) -> Value {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    json!({
        "sub": sub,
        "email": email,
        "name": name,
        "emailVerified": true,
        "iss": ISSUER,
        "aud": AUDIENCE,
        "iat": now,
        "exp": now + 900,
    })
}

pub fn unverified_token_for(keys: &TestKeys, sub: &str, email: &str, name: &str) -> String {
    let mut claims = valid_claims(sub, email, name);
    claims["emailVerified"] = json!(false);
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

pub fn token_without_verified_claim(keys: &TestKeys, sub: &str, email: &str, name: &str) -> String {
    let mut claims = valid_claims(sub, email, name);
    claims.as_object_mut().unwrap().remove("emailVerified");
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

pub fn phone_token_for(keys: &TestKeys, sub: &str, email: &str, phone: &str) -> String {
    let mut claims = valid_claims(sub, email, sub);
    claims["emailVerified"] = json!(false);
    claims["phoneNumber"] = json!(phone);
    claims["phoneNumberVerified"] = json!(true);
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

pub fn unverified_phone_token_for(keys: &TestKeys, sub: &str, email: &str, phone: &str) -> String {
    let mut claims = valid_claims(sub, email, sub);
    claims["emailVerified"] = json!(false);
    claims["phoneNumber"] = json!(phone);
    claims["phoneNumberVerified"] = json!(false);
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

pub fn token_for(keys: &TestKeys, sub: &str, email: &str, name: &str) -> String {
    sign_jwt(
        &keys.signing,
        &eddsa_header(),
        &valid_claims(sub, email, name),
    )
}

pub fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

pub fn verifier(keys: &TestKeys) -> Arc<dyn TokenVerifier> {
    Arc::new(JwtVerifier::new(
        Arc::new(StaticJwks::new(keys.jwks())),
        ISSUER,
        AUDIENCE,
    ))
}

pub fn state_with_db(pool: PgPool, keys: &TestKeys) -> AppState {
    AppState::new(Some(pool), Some(verifier(keys)))
}

pub async fn insert_user(pool: &PgPool, auth_sub: &str, email: &str, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(auth_sub)
    .bind(email)
    .bind(name)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

pub async fn insert_org(pool: &PgPool, owner: Uuid, name: &str) -> Uuid {
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront)
         VALUES ($1, $2, NOT EXISTS (SELECT 1 FROM app.organizations WHERE is_storefront))
         RETURNING id",
    )
    .bind(name)
    .bind(owner)
    .fetch_one(pool)
    .await
    .expect("insert org");
    add_member(pool, org, owner, "owner").await;
    org
}

pub async fn insert_other_org(pool: &PgPool, owner: Uuid, name: &str) -> Uuid {
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ($1, $2) RETURNING id",
    )
    .bind(name)
    .bind(owner)
    .fetch_one(pool)
    .await
    .expect("insert other org");
    add_member(pool, org, owner, "owner").await;
    org
}

pub async fn verify_email(pool: &PgPool, user: Uuid) {
    sqlx::query("UPDATE app.users SET email_verified = true WHERE id = $1")
        .bind(user)
        .execute(pool)
        .await
        .expect("verify email");
}

pub async fn add_member(pool: &PgPool, org: Uuid, user: Uuid, role: &str) {
    sqlx::query(
        "INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, $3::app.member_role)",
    )
    .bind(org)
    .bind(user)
    .bind(role)
    .execute(pool)
    .await
    .expect("insert member");
}

pub async fn json_body(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("JSON body")
}

pub fn app(state: AppState) -> axum::Router {
    superhost::router().with_state(state)
}

pub async fn send(
    app: &axum::Router,
    method: axum::http::Method,
    path: &str,
    token: Option<&str>,
    org: Option<Uuid>,
    body: Option<Value>,
) -> (axum::http::StatusCode, Value) {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header("authorization", bearer(token));
    }
    if let Some(org) = org {
        builder = builder.header("x-org-id", org.to_string());
    }
    let request = match body {
        Some(value) => builder
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&value).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("read body");
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}
