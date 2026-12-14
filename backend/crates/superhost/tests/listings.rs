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
    keys: TestKeys,
    org: Uuid,
    owner: String,
    cleaner: String,
    maintenance: String,
    manager: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "l-owner", "l-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    for (sub, email, role) in [
        ("l-mgr", "l-mgr@example.com", "manager"),
        ("l-cln", "l-cln@example.com", "cleaner"),
        ("l-fix", "l-fix@example.com", "maintenance"),
    ] {
        let user = insert_user(&pool, sub, email, sub).await;
        add_member(&pool, org, user, role).await;
    }
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        owner: token_for(&keys, "l-owner", "l-owner@example.com", "Owen"),
        manager: token_for(&keys, "l-mgr", "l-mgr@example.com", "l-mgr"),
        cleaner: token_for(&keys, "l-cln", "l-cln@example.com", "l-cln"),
        maintenance: token_for(&keys, "l-fix", "l-fix@example.com", "l-fix"),
        keys,
    }
}

async fn property(pool: &PgPool, org: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id")
        .bind(org)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn create_listing(e: &Env, property_id: Uuid, extra: Value) -> Value {
    let mut body = json!({
        "propertyId": property_id,
        "channel": "airbnb",
        "title": "Oceanfront Dune House",
        "externalUrl": "https://airbnb.com/rooms/1",
        "nightlyPriceMinor": 32500,
        "icalImportUrl": "https://www.airbnb.com/calendar/ical/1.ics?s=secret"
    });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let (status, json) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.owner),
        Some(e.org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    json
}

#[sqlx::test]
async fn owner_creates_with_default_currency_draft_status_and_export_path(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let listing = create_listing(&e, dune, json!({})).await;
    assert_eq!(listing["currency"], "USD", "defaults to the org currency");
    assert_eq!(listing["status"], "draft");
    assert_eq!(listing["propertyName"], "Dune House");
    let path = listing["icalExportPath"].as_str().unwrap();
    assert!(path.starts_with("/v1/public/ical/") && path.ends_with(".ics"));
    let token = path
        .trim_start_matches("/v1/public/ical/")
        .trim_end_matches(".ics");
    assert_eq!(token.len(), 64);
    assert!(
        token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    assert_eq!(
        listing["icalImportUrl"],
        "https://www.airbnb.com/calendar/ical/1.ics?s=secret"
    );
}

#[sqlx::test]
async fn cleaner_and_maintenance_read_listings_without_ical_fields(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let listing = create_listing(&e, dune, json!({})).await;
    let id = listing["id"].as_str().unwrap();

    for token in [&e.cleaner, &e.maintenance] {
        let (status, body) = send(
            &e.app,
            Method::GET,
            &format!("/listings/{id}"),
            Some(token),
            Some(e.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["icalImportUrl"].is_null());
        assert!(body["icalExportPath"].is_null());
        assert_eq!(body["title"], "Oceanfront Dune House");
    }
    let (status, _) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.cleaner),
        Some(e.org),
        Some(
            json!({ "propertyId": dune, "channel": "vrbo", "title": "X", "nightlyPriceMinor": 1 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn list_filters_by_property(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let harbor = property(&pool, e.org, "Harbor Loft").await;
    create_listing(&e, dune, json!({})).await;
    create_listing(&e, dune, json!({ "channel": "vrbo", "title": "Vrbo copy" })).await;
    create_listing(
        &e,
        harbor,
        json!({ "channel": "direct", "title": "Direct" }),
    )
    .await;

    let (status, body) = send(
        &e.app,
        Method::GET,
        "/listings",
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 3);
    assert!(body["nextCursor"].is_null());

    let (_, body) = send(
        &e.app,
        Method::GET,
        &format!("/listings?propertyId={dune}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn https_only_urls_and_currency_are_validated(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let long = format!("https://example.com/{}", "a".repeat(2050));
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.owner),
        Some(e.org),
        Some(json!({
            "propertyId": dune, "channel": "airbnb", "title": "T", "nightlyPriceMinor": -5,
            "externalUrl": "http://insecure.example.com", "icalImportUrl": "ftp://x", "currency": "usd"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = &body["error"]["details"]["fields"];
    assert!(fields["externalUrl"].is_string());
    assert!(fields["icalImportUrl"].is_string());
    assert!(fields["currency"].is_string());
    assert!(fields["nightlyPriceMinor"].is_string());

    let (status, _) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "propertyId": dune, "channel": "airbnb", "title": "T", "nightlyPriceMinor": 1, "externalUrl": long })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "URLs are capped at 2048 characters"
    );
}

#[sqlx::test]
async fn archived_property_rejects_new_listings_and_other_orgs_see_404(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(dune)
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "propertyId": dune, "channel": "airbnb", "title": "T", "nightlyPriceMinor": 1 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "property_archived");

    let stranger = insert_user(&pool, "stranger-l", "s-l@example.com", "S").await;
    let other_org = insert_other_org(&pool, stranger, "Other").await;
    let other_property = property(&pool, other_org, "Their House").await;
    let body = json!({ "propertyId": other_property, "channel": "airbnb", "title": "T", "nightlyPriceMinor": 1 });
    let (status, _) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&e.owner),
        Some(e.org),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // The same request naming the other org in the header is 403, even for its own owner.
    let (status, json) = send(
        &e.app,
        Method::POST,
        "/listings",
        Some(&token_for(&e.keys, "stranger-l", "s-l@example.com", "S")),
        Some(other_org),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    let created: i64 = sqlx::query_scalar("SELECT count(*) FROM app.listings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(created, 0);
}

#[sqlx::test]
async fn patch_clears_nullable_urls_and_rejects_property_id(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let listing = create_listing(&e, dune, json!({})).await;
    let path = format!("/listings/{}", listing["id"].as_str().unwrap());

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "propertyId": dune })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a listing never moves between properties"
    );

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "icalImportUrl": null, "externalUrl": null, "status": "active", "nightlyPriceMinor": 40000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["icalImportUrl"].is_null(), "explicit null clears");
    assert!(body["externalUrl"].is_null());
    assert_eq!(body["status"], "active");
    assert_eq!(body["title"], "Oceanfront Dune House", "absent keeps");

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn delete_is_refused_while_a_live_reservation_exists(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let listing = create_listing(&e, dune, json!({})).await;
    let listing_id: Uuid = listing["id"].as_str().unwrap().parse().unwrap();
    let path = format!("/listings/{listing_id}");

    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, check_in, check_out, status)
         VALUES ($1, $2, $3, '2026-12-01', '2026-12-04', 'confirmed')",
    )
    .bind(e.org)
    .bind(dune)
    .bind(listing_id)
    .execute(&pool)
    .await
    .unwrap();
    let (status, body) = send(
        &e.app,
        Method::DELETE,
        &path,
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"]["rule"], "listing_has_reservations");

    sqlx::query("UPDATE app.reservations SET status = 'cancelled', cancelled_at = now() WHERE listing_id = $1")
        .bind(listing_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &path,
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "cancelled stays do not block deletion"
    );
}

#[sqlx::test]
async fn rotating_the_token_changes_the_feed_and_audit_redacts_both_tokens(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    let listing = create_listing(&e, dune, json!({})).await;
    let id = listing["id"].as_str().unwrap();
    let old_path = listing["icalExportPath"].as_str().unwrap().to_owned();

    let (status, body) = send(
        &e.app,
        Method::POST,
        &format!("/listings/{id}/ical/rotate-token"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_path = body["icalExportPath"].as_str().unwrap();
    assert_ne!(new_path, old_path);

    let changes: Value = sqlx::query_scalar(
        "SELECT changes FROM app.audit_log WHERE action = 'listing.rotate_token'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(changes["before"]["icalExportToken"], "***");
    assert_eq!(changes["after"]["icalExportToken"], "***");
    assert!(
        !changes.to_string().contains(
            new_path
                .trim_start_matches("/v1/public/ical/")
                .trim_end_matches(".ics")
        )
    );

    let (status, _) = send(
        &e.app,
        Method::POST,
        &format!("/listings/{id}/ical/rotate-token"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn audit_redacts_the_import_url_secret(pool: PgPool) {
    let e = env(pool.clone()).await;
    let dune = property(&pool, e.org, "Dune House").await;
    create_listing(&e, dune, json!({})).await;
    let changes: Value =
        sqlx::query_scalar("SELECT changes FROM app.audit_log WHERE action = 'listing.create'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(changes["after"]["icalImportUrl"], "***");
    assert!(!changes.to_string().contains("secret"));
}
