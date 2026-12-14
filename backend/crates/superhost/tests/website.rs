// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Env {
    app: axum::Router,
    org: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    property: Uuid,
    listing: Uuid,
}

async fn insert_home(pool: &PgPool, org: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id")
        .bind(org)
        .bind(name)
        .fetch_one(pool)
        .await
        .expect("insert property")
}

async fn insert_listing(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    price: i64,
    status: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.listings (
             org_id, property_id, channel, title, nightly_price_minor, currency, status,
             ical_export_token)
         VALUES ($1, $2, 'direct', 'Direct', $3, 'GHS', $4::app.listing_status, $5)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(price)
    .bind(status)
    .bind(Uuid::new_v4().simple().to_string())
    .fetch_one(pool)
    .await
    .expect("insert listing")
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "web-owner", "web-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let manager = insert_user(&pool, "web-mgr", "web-mgr@example.com", "Mo").await;
    let cleaner = insert_user(&pool, "web-cln", "web-cln@example.com", "Casey").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let property = insert_home(&pool, org, "Osu Garden Flat").await;
    let listing = insert_listing(&pool, org, property, 95_000, "active").await;
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        owner: token_for(&keys, "web-owner", "web-owner@example.com", "Owen"),
        manager: token_for(&keys, "web-mgr", "web-mgr@example.com", "Mo"),
        cleaner: token_for(&keys, "web-cln", "web-cln@example.com", "Casey"),
        property,
        listing,
    }
}

fn website_body(slug: Option<&str>, published: bool) -> Value {
    json!({
        "slug": slug,
        "published": published,
        "title": "Osu Garden Flat",
        "summary": "Two bedrooms around a shaded garden.",
        "description": "Plain text, paragraphs separated by blank lines.",
        "neighbourhood": "Osu",
        "minNights": 2,
        "maxNights": 30,
    })
}

async fn get(e: &Env, token: &str, property: Uuid) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::GET,
        &format!("/properties/{property}/website"),
        Some(token),
        Some(e.org),
        None,
    )
    .await
}

async fn put(e: &Env, token: &str, property: Uuid, payload: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::PUT,
        &format!("/properties/{property}/website"),
        Some(token),
        Some(e.org),
        Some(payload),
    )
    .await
}

#[sqlx::test]
async fn read_returns_defaults_and_every_problem_for_any_member(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = get(&e, &e.cleaner, e.property).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["slug"].is_null());
    assert_eq!(body["published"], false);
    assert!(body["publishedAt"].is_null());
    assert_eq!(body["title"], "");
    assert_eq!(body["summary"], "");
    assert_eq!(body["description"], "");
    assert_eq!(body["neighbourhood"], "");
    assert_eq!(body["minNights"], 1);
    assert_eq!(body["maxNights"], 30);
    assert_eq!(body["directListing"]["id"], e.listing.to_string());
    assert_eq!(body["directListing"]["status"], "active");
    assert_eq!(body["directListing"]["nightlyPriceMinor"], 95_000);
    assert_eq!(body["directListing"]["currency"], "GHS");
    assert_eq!(body["publicPhotoCount"], 0);
    assert!(body["publicUrlPath"].is_null());
    assert_eq!(body["problems"], json!(["no_public_photo", "no_slug"]));
}

#[sqlx::test]
async fn publishing_needs_a_slug_a_direct_listing_and_a_price(pool: PgPool) {
    let e = env(pool.clone()).await;

    let (status, body) = put(&e, &e.owner, e.property, website_body(None, true)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "not_publishable");
    let problems = body["error"]["details"]["problems"].as_array().unwrap();
    assert!(problems.contains(&json!("no_slug")));

    // A second active direct listing makes the price ambiguous.
    let org = e.org;
    let two = insert_home(&pool, org, "Two Listings").await;
    insert_listing(&pool, org, two, 50_000, "active").await;
    insert_listing(&pool, org, two, 60_000, "active").await;
    let (status, body) = put(&e, &e.owner, two, website_body(Some("two-listings"), true)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]["details"]["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("no_direct_listing"))
    );

    let zero = insert_home(&pool, org, "Zero Price").await;
    insert_listing(&pool, org, zero, 0, "active").await;
    let (status, body) = put(&e, &e.owner, zero, website_body(Some("zero-price"), true)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]["details"]["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("zero_price"))
    );

    let paused = insert_home(&pool, org, "Paused Only").await;
    insert_listing(&pool, org, paused, 40_000, "paused").await;
    let (status, body) = put(
        &e,
        &e.owner,
        paused,
        website_body(Some("paused-only"), true),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]["details"]["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("no_direct_listing"))
    );
}

#[sqlx::test]
async fn publish_saves_every_field_audits_and_keeps_the_first_instant(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (status, body) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("osu-garden-flat"), true),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["slug"], "osu-garden-flat");
    assert_eq!(body["published"], true);
    assert_eq!(body["publicUrlPath"], "/homes/osu-garden-flat");
    assert_eq!(body["title"], "Osu Garden Flat");
    assert_eq!(body["summary"], "Two bedrooms around a shaded garden.");
    assert_eq!(body["neighbourhood"], "Osu");
    assert_eq!(body["minNights"], 2);
    assert_eq!(body["maxNights"], 30);
    let first_published_at = body["publishedAt"].as_str().unwrap().to_owned();
    assert_eq!(
        body["problems"],
        json!(["no_public_photo"]),
        "a missing photo is a warning, not a refusal"
    );

    let audits: Vec<(String, Value)> = sqlx::query_as(
        "SELECT action, changes FROM app.audit_log
          WHERE entity_id = $1 AND entity_type = 'property' ORDER BY created_at",
    )
    .bind(e.property)
    .fetch_all(&pool)
    .await
    .unwrap();
    let website = audits
        .iter()
        .find(|(action, _)| action == "property.website")
        .expect("property.website audit row");
    assert_eq!(website.1["after"]["slug"], "osu-garden-flat");
    assert_eq!(website.1["after"]["published"], true);
    assert_eq!(website.1["before"]["published"], false);

    // Saving again keeps the original publication instant.
    let (status, again) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("osu-garden-flat"), true),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["publishedAt"], first_published_at);

    // Unpublishing clears the instant and the public path but keeps the slug.
    let (status, unpublished) = put(
        &e,
        &e.manager,
        e.property,
        website_body(Some("osu-garden-flat"), false),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unpublished}");
    assert_eq!(unpublished["published"], false);
    assert!(unpublished["publishedAt"].is_null());
    assert!(unpublished["publicUrlPath"].is_null());
    assert_eq!(unpublished["slug"], "osu-garden-flat");
    assert!(
        !unpublished["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("no_slug")),
        "the slug is still saved"
    );
}

#[sqlx::test]
async fn a_duplicate_slug_is_a_conflict(pool: PgPool) {
    let e = env(pool.clone()).await;
    let other = insert_home(&pool, e.org, "Labone Courtyard House").await;
    insert_listing(&pool, e.org, other, 160_000, "active").await;

    let (status, first) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("osu-garden-flat"), true),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");

    let (status, body) = put(
        &e,
        &e.owner,
        other,
        website_body(Some("osu-garden-flat"), true),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "CONFLICT");

    // The property keeps its own slug without conflict.
    let (status, body) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("osu-garden-flat"), true),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[sqlx::test]
async fn writes_are_owner_or_manager_only_and_validated(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = put(
        &e,
        &e.cleaner,
        e.property,
        website_body(Some("osu-garden-flat"), false),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    let mut invalid = website_body(Some("Not A Slug"), false);
    invalid["minNights"] = json!(30);
    invalid["maxNights"] = json!(5);
    let (status, body) = put(&e, &e.owner, e.property, invalid).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let fields = &body["error"]["details"]["fields"];
    assert!(fields["slug"].is_string());
    assert!(fields["maxNights"].is_string());

    let mut too_long = website_body(None, false);
    too_long["title"] = json!("x".repeat(121));
    let (status, body) = put(&e, &e.owner, e.property, too_long).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["error"]["details"]["fields"]["title"].is_string());

    let mut unknown = website_body(None, false);
    unknown["wifiPassword"] = json!("nope");
    let (status, _) = put(&e, &e.owner, e.property, unknown).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "unknown keys are refused");

    let (status, body) = put(
        &e,
        &e.manager,
        e.property,
        website_body(Some("osu-garden-flat"), false),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "managers may write: {body}");
}

#[sqlx::test]
async fn archived_homes_show_the_problem_and_cannot_be_published(pool: PgPool) {
    let e = env(pool.clone()).await;
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(e.property)
        .execute(&pool)
        .await
        .unwrap();

    let (_, body) = get(&e, &e.owner, e.property).await;
    assert!(
        body["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("archived"))
    );

    let (status, body) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("archived-home"), true),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]["details"]["problems"]
            .as_array()
            .unwrap()
            .contains(&json!("archived"))
    );

    let (status, body) = put(
        &e,
        &e.owner,
        e.property,
        website_body(Some("archived-home"), false),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "unpublishing is always allowed: {body}"
    );
    assert_eq!(body["published"], false);
}

#[sqlx::test]
async fn another_orgs_property_is_not_found(pool: PgPool) {
    let e = env(pool.clone()).await;
    let foreign_owner = insert_user(&pool, "web-other", "web-other@example.com", "Other").await;
    let foreign_org = insert_other_org(&pool, foreign_owner, "Coastline Stays").await;
    let foreign = insert_home(&pool, foreign_org, "Other Home").await;
    insert_listing(&pool, foreign_org, foreign, 50_000, "active").await;

    let (status, _) = get(&e, &e.owner, foreign).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = put(
        &e,
        &e.owner,
        foreign,
        website_body(Some("other-home"), true),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
