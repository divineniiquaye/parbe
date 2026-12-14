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
    support: String,
    cleaner: String,
    maintenance: String,
}

async fn env(pool: &PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(pool, "e-owner", "e-owner@example.com", "Owen Owner").await;
    let org = insert_org(pool, owner, "Ebaar Homes").await;
    sqlx::query("UPDATE app.organizations SET default_currency = 'GHS' WHERE id = $1")
        .bind(org)
        .execute(pool)
        .await
        .unwrap();
    for (sub, role) in [
        ("e-manager", "manager"),
        ("e-support", "support"),
        ("e-cleaner", "cleaner"),
        ("e-maintenance", "maintenance"),
    ] {
        let user = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
        add_member(pool, org, user, role).await;
    }
    Env {
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        owner: token_for(&keys, "e-owner", "e-owner@example.com", "Owen Owner"),
        manager: token_for(&keys, "e-manager", "e-manager@example.com", "e-manager"),
        support: token_for(&keys, "e-support", "e-support@example.com", "e-support"),
        cleaner: token_for(&keys, "e-cleaner", "e-cleaner@example.com", "e-cleaner"),
        maintenance: token_for(
            &keys,
            "e-maintenance",
            "e-maintenance@example.com",
            "e-maintenance",
        ),
    }
}

fn fixed(title: &str) -> Value {
    json!({
        "title": title,
        "summary": "A driver meets you on arrival or takes you to your flight.",
        "pricingMode": "fixed",
        "priceMinor": 25_000,
    })
}

fn dynamic(title: &str) -> Value {
    json!({
        "title": title,
        "summary": "A chef cooks in your apartment for the evening.",
        "pricingMode": "dynamic",
    })
}

fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

fn without(mut body: Value, key: &str) -> Value {
    body.as_object_mut().unwrap().remove(key);
    body
}

async fn create(e: &Env, body: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::POST,
        "/experiences",
        Some(&e.owner),
        Some(e.org),
        Some(body),
    )
    .await
}

async fn create_ok(e: &Env, body: Value) -> Value {
    let (status, json) = create(e, body).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    json
}

async fn patch(e: &Env, id: &str, body: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::PATCH,
        &format!("/experiences/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(body),
    )
    .await
}

async fn audits(pool: &PgPool, org: Uuid, action: &str) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT changes FROM app.audit_log WHERE org_id = $1 AND action = $2 ORDER BY id",
    )
    .bind(org)
    .bind(action)
    .fetch_all(pool)
    .await
    .unwrap()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaner_and_maintenance_are_forbidden_on_every_catalogue_route(pool: PgPool) {
    let e = env(&pool).await;
    let experience = create_ok(&e, fixed("Airport pickup")).await;
    let id = experience["id"].as_str().unwrap();

    for (who, token) in [
        ("support", &e.support),
        ("cleaner", &e.cleaner),
        ("maintenance", &e.maintenance),
    ] {
        let cases = [
            (Method::GET, "/experiences".to_owned(), None),
            (
                Method::POST,
                "/experiences".to_owned(),
                Some(fixed("Spa and wellness")),
            ),
            (
                Method::PATCH,
                format!("/experiences/{id}"),
                Some(json!({ "active": false })),
            ),
        ];
        for (method, path, body) in cases {
            let (status, json) = send(
                &e.app,
                method.clone(),
                &path,
                Some(token),
                Some(e.org),
                body,
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{who} {method} {path}: {json}"
            );
            assert_eq!(json["error"]["code"], "FORBIDDEN", "{who} {method} {path}");
        }
    }

    // The refusals wrote nothing.
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app.experiences WHERE org_id = $1")
        .bind(e.org)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "only the owner's row exists");

    // Support keeps the reservations it runs; only the catalogue is closed to it.
    let (status, json) = send(
        &e.app,
        Method::GET,
        "/reservations",
        Some(&e.support),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
}

#[sqlx::test]
async fn another_orgs_experience_is_404(pool: PgPool) {
    let e = env(&pool).await;
    let mine = create_ok(&e, fixed("Airport pickup")).await;
    let other_owner = insert_user(&pool, "e-other", "other@example.com", "Other Owner").await;
    let other = insert_other_org(&pool, other_owner, "Other Stays").await;
    // The same title in another org is its own row (uniqueness is per org).
    let foreign: Uuid = sqlx::query_scalar(
        "INSERT INTO app.experiences
           (org_id, title, summary, pricing_mode, price_minor, currency, position)
         VALUES ($1, 'Airport pickup', 'A driver meets you on arrival.', 'fixed', 25000, 'GHS', 0)
         RETURNING id",
    )
    .bind(other)
    .fetch_one(&pool)
    .await
    .unwrap();

    let (status, json) = send(
        &e.app,
        Method::GET,
        "/experiences",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let data = json["data"].as_array().unwrap();
    assert_eq!(data.len(), 1, "only the storefront org's row: {json}");
    assert_eq!(data[0]["id"], mine["id"]);

    let (status, json) = patch(&e, &foreign.to_string(), json!({ "active": false })).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
    assert_eq!(json["error"]["code"], "NOT_FOUND");

    let (status, json) = patch(&e, &Uuid::new_v4().to_string(), json!({ "active": false })).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    // The foreign row is untouched.
    let active: bool = sqlx::query_scalar("SELECT active FROM app.experiences WHERE id = $1")
        .bind(foreign)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(active);
}

#[sqlx::test]
async fn create_validation_answers_400(pool: PgPool) {
    let e = env(&pool).await;
    let base = fixed("Spa and wellness");
    let cases: Vec<(&str, Value)> = vec![
        ("title of 2", with(base.clone(), "title", json!("ab"))),
        (
            "title of 121",
            with(base.clone(), "title", json!("x".repeat(121))),
        ),
        (
            "title blank after trim",
            with(base.clone(), "title", json!("   ab   ")),
        ),
        ("summary of 2", with(base.clone(), "summary", json!("ab"))),
        (
            "summary of 301",
            with(base.clone(), "summary", json!("x".repeat(301))),
        ),
        ("missing title", without(base.clone(), "title")),
        ("missing summary", without(base.clone(), "summary")),
        ("missing mode", without(base.clone(), "pricingMode")),
        (
            "unknown mode",
            with(base.clone(), "pricingMode", json!("hourly")),
        ),
        ("fixed without price", without(base.clone(), "priceMinor")),
        (
            "fixed with null price",
            with(base.clone(), "priceMinor", Value::Null),
        ),
        (
            "fixed with price 0",
            with(base.clone(), "priceMinor", json!(0)),
        ),
        (
            "fixed with negative price",
            with(base.clone(), "priceMinor", json!(-5)),
        ),
        (
            "dynamic with price",
            with(dynamic("Private chef"), "priceMinor", json!(25_000)),
        ),
        (
            "currency lower case",
            with(base.clone(), "currency", json!("ghs")),
        ),
        ("currency of 2", with(base.clone(), "currency", json!("GH"))),
        (
            "currency with a digit",
            with(base.clone(), "currency", json!("GH1")),
        ),
        (
            "image is neither https nor a site path",
            with(base.clone(), "imageUrl", json!("experiences/airport.webp")),
        ),
        (
            "image is http",
            with(
                base.clone(),
                "imageUrl",
                json!("http://cdn.example.com/airport.webp"),
            ),
        ),
        (
            "image is protocol-relative",
            with(
                base.clone(),
                "imageUrl",
                json!("//cdn.example.com/airport.webp"),
            ),
        ),
        ("position of -1", with(base.clone(), "position", json!(-1))),
        (
            "position of 1000",
            with(base.clone(), "position", json!(1000)),
        ),
        ("unknown field", with(base.clone(), "colour", json!("clay"))),
    ];

    for (what, body) in cases {
        let (status, json) = create(&e, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {json}");
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR", "{what}: {json}");
    }

    // A missing fixed price and a dynamic price name their field.
    let (_, json) = create(&e, without(fixed("Guided tours"), "priceMinor")).await;
    assert_eq!(
        json["error"]["details"]["fields"]["priceMinor"],
        "is required when pricingMode is fixed"
    );
    let (_, json) = create(&e, with(dynamic("Guided tours"), "priceMinor", json!(1))).await;
    assert_eq!(
        json["error"]["details"]["fields"]["priceMinor"],
        "must be omitted or null when pricingMode is dynamic"
    );

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app.experiences WHERE org_id = $1")
        .bind(e.org)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "no invalid body created a row");
}

#[sqlx::test]
async fn duplicate_titles_differing_only_in_case_are_409(pool: PgPool) {
    let e = env(&pool).await;
    create_ok(&e, fixed("Spa and wellness")).await;

    let (status, json) = create(&e, fixed("SPA AND WELLNESS")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["error"]["code"], "experience_exists");

    let other = create_ok(&e, fixed("Private chef")).await;
    let other_id = other["id"].as_str().unwrap();
    let (status, json) = patch(&e, other_id, json!({ "title": " spa AND wellness " })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["error"]["code"], "experience_exists");

    // Renaming a row to its own title with another case is not a duplicate.
    let (status, json) = patch(&e, other_id, json!({ "title": "private CHEF" })).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["title"], "private CHEF");
}

#[sqlx::test]
async fn patch_mode_switch_requires_the_matching_price(pool: PgPool) {
    let e = env(&pool).await;
    let quoted = create_ok(&e, dynamic("Private chef")).await;
    let id = quoted["id"].as_str().unwrap();

    let (status, json) = patch(&e, id, json!({ "pricingMode": "fixed" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert_eq!(
        json["error"]["details"]["fields"]["priceMinor"],
        "is required when pricingMode is fixed"
    );

    let (status, json) = patch(
        &e,
        id,
        json!({ "pricingMode": "fixed", "priceMinor": 45_000 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["pricingMode"], "fixed");
    assert_eq!(json["priceMinor"], 45_000);

    // Back to dynamic: the stored price must be cleared explicitly.
    let (status, json) = patch(&e, id, json!({ "pricingMode": "dynamic" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert_eq!(
        json["error"]["details"]["fields"]["priceMinor"],
        "must be omitted or null when pricingMode is dynamic"
    );

    let (status, json) = patch(
        &e,
        id,
        json!({ "pricingMode": "dynamic", "priceMinor": Value::Null }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["pricingMode"], "dynamic");
    assert_eq!(json["priceMinor"], Value::Null);

    // Clearing the price while staying fixed is refused too.
    let fixed_row = create_ok(&e, fixed("Airport pickup")).await;
    let (status, json) = patch(
        &e,
        fixed_row["id"].as_str().unwrap(),
        json!({ "priceMinor": Value::Null }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
}

// ---------------------------------------------------------------------------------------------
// Positive twins.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn create_fixed_and_dynamic_with_the_org_currency_default(pool: PgPool) {
    let e = env(&pool).await;

    let experience = create_ok(&e, fixed("Airport pickup")).await;
    assert_eq!(experience["title"], "Airport pickup");
    assert_eq!(experience["pricingMode"], "fixed");
    assert_eq!(experience["priceMinor"], 25_000);
    assert_eq!(experience["currency"], "GHS", "the org default");
    assert_eq!(experience["imageUrl"], Value::Null);
    assert_eq!(experience["position"], 0);
    assert_eq!(experience["active"], true);
    assert!(experience["createdAt"].is_string(), "{experience}");
    assert!(experience["updatedAt"].is_string(), "{experience}");

    let experience = create_ok(&e, dynamic("Private chef")).await;
    assert_eq!(experience["pricingMode"], "dynamic");
    assert_eq!(experience["priceMinor"], Value::Null);

    // An explicit currency and an image are kept; the title and summary are trimmed.
    let experience = create_ok(
        &e,
        json!({
            "title": "  Spa and wellness  ",
            "summary": "  Massage and wellness treatments.  ",
            "pricingMode": "fixed",
            "priceMinor": 30_000,
            "currency": "USD",
            "imageUrl": "https://cdn.example.com/spa.webp",
            "position": 4,
            "active": false,
        }),
    )
    .await;
    assert_eq!(experience["title"], "Spa and wellness");
    assert_eq!(experience["summary"], "Massage and wellness treatments.");
    assert_eq!(experience["currency"], "USD");
    assert_eq!(experience["imageUrl"], "https://cdn.example.com/spa.webp");
    assert_eq!(experience["position"], 4);
    assert_eq!(experience["active"], false);
}

#[sqlx::test]
async fn patch_each_field_and_toggle_active(pool: PgPool) {
    let e = env(&pool).await;
    let experience = create_ok(
        &e,
        with(
            fixed("Airport pickup"),
            "imageUrl",
            json!("/experiences/airport.webp"),
        ),
    )
    .await;
    let id = experience["id"].as_str().unwrap();

    for (field, value, expected) in [
        (
            "title",
            json!("Airport transfer"),
            json!("Airport transfer"),
        ),
        (
            "summary",
            json!("A driver for the airport."),
            json!("A driver for the airport."),
        ),
        ("currency", json!("USD"), json!("USD")),
        ("position", json!(7), json!(7)),
        ("active", json!(false), json!(false)),
        ("active", json!(true), json!(true)),
        ("priceMinor", json!(30_000), json!(30_000)),
        (
            "imageUrl",
            json!("https://cdn.example.com/airport.webp"),
            json!("https://cdn.example.com/airport.webp"),
        ),
        ("imageUrl", Value::Null, Value::Null),
    ] {
        let (status, json) = patch(&e, id, json!({ field: value })).await;
        assert_eq!(status, StatusCode::OK, "{field}: {json}");
        assert_eq!(json[field], expected, "{field}: {json}");
    }

    // The staff list shows the last state.
    let (status, json) = send(
        &e.app,
        Method::GET,
        "/experiences",
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let row = &json["data"][0];
    assert_eq!(row["title"], "Airport transfer");
    assert_eq!(row["position"], 7);
    assert_eq!(row["priceMinor"], 30_000);
    assert_eq!(row["imageUrl"], Value::Null);
}

#[sqlx::test]
async fn staff_list_includes_inactive_rows_in_position_title_order(pool: PgPool) {
    let e = env(&pool).await;
    let spa = create_ok(&e, with(fixed("Spa and wellness"), "position", json!(2))).await;
    let airport = create_ok(&e, with(fixed("Airport pickup"), "position", json!(1))).await;
    let chef = create_ok(&e, with(dynamic("Private chef"), "position", json!(1))).await;
    let (status, _) = patch(&e, spa["id"].as_str().unwrap(), json!({ "active": false })).await;
    assert_eq!(status, StatusCode::OK);

    let (status, json) = send(
        &e.app,
        Method::GET,
        "/experiences",
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let data = json["data"].as_array().unwrap();
    let ids: Vec<&str> = data.iter().map(|row| row["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            airport["id"].as_str().unwrap(),
            chef["id"].as_str().unwrap(),
            spa["id"].as_str().unwrap()
        ]
    );
    assert_eq!(data[2]["active"], false, "the inactive row stays visible");

    // The row carries the catalogue fields and neither the org nor the acting users.
    for hidden in ["orgId", "createdBy", "updatedBy"] {
        assert!(data[0].get(hidden).is_none(), "{hidden}: {json}");
    }
    for field in [
        "id",
        "title",
        "summary",
        "pricingMode",
        "priceMinor",
        "currency",
        "imageUrl",
        "position",
        "active",
        "createdAt",
        "updatedAt",
    ] {
        assert!(data[0].get(field).is_some(), "{field}: {json}");
    }
}

#[sqlx::test]
async fn audit_records_the_create_and_only_the_changed_fields(pool: PgPool) {
    let e = env(&pool).await;
    let experience = create_ok(&e, fixed("Airport pickup")).await;
    let id = experience["id"].as_str().unwrap();

    let created = audits(&pool, e.org, "experience.create").await;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["before"], Value::Null);
    assert_eq!(created[0]["after"]["title"], "Airport pickup");
    assert_eq!(created[0]["after"]["pricingMode"], "fixed");
    assert_eq!(created[0]["after"]["priceMinor"], 25_000);
    assert_eq!(created[0]["after"]["currency"], "GHS");

    let (status, _) = patch(&e, id, json!({ "active": false })).await;
    assert_eq!(status, StatusCode::OK);
    let updated = audits(&pool, e.org, "experience.update").await;
    assert_eq!(updated.len(), 1);
    let after_keys: Vec<&str> = updated[0]["after"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        after_keys,
        ["active"],
        "only the changed field: {updated:?}"
    );
    assert_eq!(updated[0]["before"]["active"], true);
    assert_eq!(updated[0]["after"]["active"], false);
    assert!(
        updated[0]["after"].get("imageUrl").is_none(),
        "an unchanged image is not an audit field: {updated:?}"
    );

    let (status, _) = patch(
        &e,
        id,
        json!({ "title": "Airport transfer", "priceMinor": 30_000 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = audits(&pool, e.org, "experience.update").await;
    let mut after_keys: Vec<&str> = updated[1]["after"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    after_keys.sort_unstable();
    assert_eq!(after_keys, ["priceMinor", "title"], "{updated:?}");
    assert_eq!(updated[1]["before"]["priceMinor"], 25_000);
    assert_eq!(updated[1]["after"]["priceMinor"], 30_000);
}

// ---------------------------------------------------------------------------------------------
// The public list.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn public_list_needs_no_token_and_carries_only_the_contract_fields(pool: PgPool) {
    let e = env(&pool).await;
    let airport = create_ok(
        &e,
        with(
            with(fixed("Airport pickup"), "position", json!(1)),
            "imageUrl",
            json!("/experiences/airport.webp"),
        ),
    )
    .await;
    let chef = create_ok(&e, with(dynamic("Private chef"), "position", json!(1))).await;
    let tours = create_ok(&e, with(fixed("Guided tours"), "position", json!(2))).await;
    let (status, _) = patch(
        &e,
        tours["id"].as_str().unwrap(),
        json!({ "active": false }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, json) = send(&e.app, Method::GET, "/public/experiences", None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let data = json["data"].as_array().unwrap();
    assert_eq!(data.len(), 2, "inactive rows are hidden: {json}");
    assert_eq!(data[0]["id"], airport["id"]);
    assert_eq!(data[1]["id"], chef["id"], "position 1, then title order");

    let keys: Vec<&str> = data[0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "currency",
            "id",
            "imageUrl",
            "priceMinor",
            "pricingMode",
            "summary",
            "title"
        ]
    );
    for hidden in [
        "orgId",
        "createdBy",
        "updatedBy",
        "createdAt",
        "updatedAt",
        "active",
        "position",
    ] {
        assert!(data[0].get(hidden).is_none(), "{hidden}: {json}");
    }
    assert_eq!(data[0]["title"], "Airport pickup");
    assert_eq!(
        data[0]["summary"],
        "A driver meets you on arrival or takes you to your flight."
    );
    assert_eq!(data[0]["pricingMode"], "fixed");
    assert_eq!(data[0]["priceMinor"], 25_000);
    assert_eq!(data[0]["currency"], "GHS");
    assert_eq!(data[0]["imageUrl"], "/experiences/airport.webp");
    assert_eq!(data[1]["pricingMode"], "dynamic");
    assert_eq!(data[1]["priceMinor"], Value::Null);
    assert_eq!(data[1]["imageUrl"], Value::Null);
}

#[sqlx::test]
async fn public_list_is_empty_without_a_storefront(pool: PgPool) {
    let keys = TestKeys::new();
    let app = app(state_with_db(pool, &keys));
    let (status, json) = send(&app, Method::GET, "/public/experiences", None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json, json!({ "data": [] }));
}

#[sqlx::test]
async fn public_list_never_shows_another_orgs_rows(pool: PgPool) {
    let e = env(&pool).await;
    create_ok(&e, fixed("Airport pickup")).await;
    let other_owner = insert_user(&pool, "e-other", "other@example.com", "Other Owner").await;
    let other = insert_other_org(&pool, other_owner, "Other Stays").await;
    sqlx::query(
        "INSERT INTO app.experiences
           (org_id, title, summary, pricing_mode, price_minor, currency, position, active)
         VALUES ($1, 'Private chef', 'Another org''s row.', 'fixed', 9900, 'GHS', 0, true)",
    )
    .bind(other)
    .execute(&pool)
    .await
    .unwrap();

    let (status, json) = send(&e.app, Method::GET, "/public/experiences", None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let data = json["data"].as_array().unwrap();
    assert_eq!(data.len(), 1, "{json}");
    assert_eq!(data[0]["title"], "Airport pickup");
}
