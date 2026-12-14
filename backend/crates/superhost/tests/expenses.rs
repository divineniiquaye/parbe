// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::auth::Actor;
use superhost::enums::MemberRole;
use superhost::features::expenses::service as expense_service;
use superhost_domain::dates::parse_date;
use time::Date;
use uuid::Uuid;

struct Env {
    pool: PgPool,
    app: axum::Router,
    org: Uuid,
    owner_user: Uuid,
    harbor: Uuid,
    lagoon: Uuid,
    ticket: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
}

fn d(raw: &str) -> Date {
    parse_date(raw).expect("test date")
}

async fn insert_property(pool: &PgPool, org: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id")
        .bind(org)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn env(pool: &PgPool) -> Env {
    let keys = TestKeys::new();
    let owner_user = insert_user(pool, "x-owner", "x-owner@example.com", "Owen Owner").await;
    let org = insert_org(pool, owner_user, "Ebaar Homes").await;
    for (sub, role) in [
        ("x-admin", "admin"),
        ("x-manager", "manager"),
        ("x-support", "support"),
        ("x-cleaner", "cleaner"),
        ("x-maintenance", "maintenance"),
    ] {
        let user = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
        add_member(pool, org, user, role).await;
    }
    let harbor = insert_property(pool, org, "Harbor Loft").await;
    let lagoon = insert_property(pool, org, "Lagoon Flat").await;
    let ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         VALUES ($1, $2, 'Dishwasher leaking', $3) RETURNING id",
    )
    .bind(org)
    .bind(harbor)
    .bind(owner_user)
    .fetch_one(pool)
    .await
    .unwrap();
    Env {
        pool: pool.clone(),
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        owner_user,
        harbor,
        lagoon,
        ticket,
        owner: token_for(&keys, "x-owner", "x-owner@example.com", "Owen Owner"),
        admin: token_for(&keys, "x-admin", "x-admin@example.com", "x-admin"),
        manager: token_for(&keys, "x-manager", "x-manager@example.com", "x-manager"),
        support: token_for(&keys, "x-support", "x-support@example.com", "x-support"),
        cleaner: token_for(&keys, "x-cleaner", "x-cleaner@example.com", "x-cleaner"),
        maintenance: token_for(
            &keys,
            "x-maintenance",
            "x-maintenance@example.com",
            "x-maintenance",
        ),
    }
}

fn bill(property: Uuid) -> Value {
    json!({
        "propertyId": property,
        "category": "electricity",
        "spentOn": "2026-10-05",
        "amountMinor": 18_500,
        "currency": "GHS",
        "payee": { "name": "Northside Power", "kind": "vendor" },
        "period": { "start": "2026-10-01", "end": "2026-10-31" },
    })
}

fn repair(property: Uuid) -> Value {
    json!({
        "propertyId": property,
        "category": "plumbing",
        "spentOn": "2026-10-12",
        "amountMinor": 42_000,
        "currency": "GHS",
        "payee": { "name": "Cedar Plumbing", "kind": "person" },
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
        "/expenses",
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

async fn patch(e: &Env, token: &str, id: &str, body: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::PATCH,
        &format!("/expenses/{id}"),
        Some(token),
        Some(e.org),
        Some(body),
    )
    .await
}

async fn get(e: &Env, token: &str, path: &str) -> (StatusCode, Value) {
    send(&e.app, Method::GET, path, Some(token), Some(e.org), None).await
}

async fn insert_expense(
    e: &Env,
    org: Uuid,
    property: Uuid,
    category: &str,
    spent_on: &str,
    amount_minor: i64,
    currency: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.expenses (org_id, property_id, category, spent_on, amount_minor, currency,
                                   payee_name, payee_kind, created_by)
         VALUES ($1, $2, $3, $4::date, $5, $6, 'Fixture Payee', 'vendor', $7)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(category)
    .bind(spent_on)
    .bind(amount_minor)
    .bind(currency)
    .bind(e.owner_user)
    .fetch_one(&e.pool)
    .await
    .unwrap()
}

async fn row_count(pool: &PgPool, org: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.expenses WHERE org_id = $1")
        .bind(org)
        .fetch_one(pool)
        .await
        .unwrap()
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

fn keys_of(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("JSON object")
        .keys()
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Negative cases first.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaner_and_maintenance_get_403_on_every_expense_route(pool: PgPool) {
    let e = env(&pool).await;
    let expense = create_ok(&e, bill(e.harbor)).await;
    let id = expense["id"].as_str().unwrap().to_owned();
    let rows_before = row_count(&pool, e.org).await;
    let audit_before = audits(&pool, e.org, "expense.create").await.len();

    let cases: Vec<(Method, String, Option<Value>)> = vec![
        (Method::GET, "/expenses".to_owned(), None),
        (Method::GET, "/expenses/summary".to_owned(), None),
        (Method::GET, format!("/expenses/{id}"), None),
        (Method::POST, "/expenses".to_owned(), Some(bill(e.harbor))),
        (
            Method::PATCH,
            format!("/expenses/{id}"),
            Some(json!({ "description": "x" })),
        ),
        (Method::DELETE, format!("/expenses/{id}"), None),
    ];
    for token in [&e.support, &e.cleaner, &e.maintenance] {
        for (method, path, body) in &cases {
            let (status, json) = send(
                &e.app,
                method.clone(),
                path,
                Some(token),
                Some(e.org),
                body.clone(),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {json}");
            assert_eq!(json["error"]["code"], "FORBIDDEN", "{method} {path}");
        }
    }
    assert_eq!(row_count(&pool, e.org).await, rows_before);
    assert_eq!(
        audits(&pool, e.org, "expense.create").await.len(),
        audit_before
    );
    assert_eq!(audits(&pool, e.org, "expense.update").await.len(), 0);
    assert_eq!(audits(&pool, e.org, "expense.delete").await.len(), 0);
}

#[sqlx::test]
async fn a_manager_cannot_delete_an_expense(pool: PgPool) {
    let e = env(&pool).await;
    let expense = create_ok(&e, bill(e.harbor)).await;
    let id = expense["id"].as_str().unwrap().to_owned();

    let (status, json) = send(
        &e.app,
        Method::DELETE,
        &format!("/expenses/{id}"),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(row_count(&pool, e.org).await, 1);

    let (status, _) = get(&e, &e.manager, &format!("/expenses/{id}")).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn a_foreign_org_expense_property_or_ticket_is_404(pool: PgPool) {
    let e = env(&pool).await;
    let other = insert_other_org(&pool, e.owner_user, "Other Co").await;
    let foreign_property = insert_property(&pool, other, "Foreign Villa").await;
    let foreign_ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         VALUES ($1, $2, 'Foreign leak', $3) RETURNING id",
    )
    .bind(other)
    .bind(foreign_property)
    .bind(e.owner_user)
    .fetch_one(&pool)
    .await
    .unwrap();
    let foreign_expense = insert_expense(
        &e,
        other,
        foreign_property,
        "plumbing",
        "2026-10-03",
        9_900,
        "GHS",
    )
    .await;
    let path = format!("/expenses/{foreign_expense}");

    let (status, json) = get(&e, &e.owner, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
    let (status, _) = patch(
        &e,
        &e.owner,
        &foreign_expense.to_string(),
        json!({ "description": "x" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &path,
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, json) = create(&e, bill(foreign_property)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
    let (status, json) = create(
        &e,
        with(
            repair(e.harbor),
            "maintenanceTicketId",
            json!(foreign_ticket),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{json}");

    // The foreign rows never reach the storefront list or summary.
    let (status, json) = get(&e, &e.owner, "/expenses").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"].as_array().unwrap().len(), 0, "{json}");
    assert_eq!(row_count(&pool, e.org).await, 0);
    assert_eq!(row_count(&pool, other).await, 1);
    assert_eq!(
        audits(&pool, other, "expense.delete").await.len(),
        0,
        "a refused DELETE writes nothing"
    );

    // The same ticket rule on a PATCH, and an id that is in no org at all: both `404` through the
    // maintenance service, and nothing is written.
    let own = create_ok(&e, repair(e.harbor)).await;
    let own_id = own["id"].as_str().unwrap().to_owned();
    for ticket in [foreign_ticket, Uuid::new_v4()] {
        let (status, json) = patch(
            &e,
            &e.owner,
            &own_id,
            json!({ "maintenanceTicketId": ticket }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
    }
    assert_eq!(audits(&pool, e.org, "expense.update").await.len(), 0);
}

#[sqlx::test]
async fn a_bill_without_a_period_is_422_billing_period_required(pool: PgPool) {
    let e = env(&pool).await;
    let body = without(bill(e.harbor), "period");
    let (status, json) = create(&e, body.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["code"], "BUSINESS_RULE");
    assert_eq!(json["error"]["details"]["rule"], "billing_period_required");

    let (status, json) = create(&e, with(bill(e.harbor), "period", Value::Null)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "billing_period_required");

    let expense = create_ok(&e, bill(e.harbor)).await;
    let id = expense["id"].as_str().unwrap().to_owned();
    let (status, json) = patch(&e, &e.owner, &id, json!({ "period": null })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "billing_period_required");

    assert_eq!(row_count(&pool, e.org).await, 1);
    assert_eq!(audits(&pool, e.org, "expense.create").await.len(), 1);
    assert_eq!(audits(&pool, e.org, "expense.update").await.len(), 0);
}

#[sqlx::test]
async fn bad_shapes_and_ranges_are_400(pool: PgPool) {
    let e = env(&pool).await;
    let h = e.harbor;
    let long_payee = "a".repeat(121);
    let long_description = "d".repeat(2001);
    let long_reference = "r".repeat(81);
    let cases: Vec<(&str, Value)> = vec![
        (
            "a period over 366 days",
            with(
                bill(h),
                "period",
                json!({ "start": "2026-01-01", "end": "2027-01-03" }),
            ),
        ),
        ("amount 0", with(bill(h), "amountMinor", json!(0))),
        ("negative amount", with(bill(h), "amountMinor", json!(-5))),
        ("null amount", with(bill(h), "amountMinor", Value::Null)),
        (
            "lowercase currency",
            with(bill(h), "currency", json!("ghs")),
        ),
        (
            "payee name of 121 characters",
            with(
                bill(h),
                "payee",
                json!({ "name": long_payee, "kind": "vendor" }),
            ),
        ),
        (
            "unknown category",
            with(bill(h), "category", json!("vacation")),
        ),
        (
            "unknown payee kind",
            with(
                bill(h),
                "payee",
                json!({ "name": "Northside Power", "kind": "company" }),
            ),
        ),
        (
            "period ends before it starts",
            with(
                bill(h),
                "period",
                json!({ "start": "2026-10-31", "end": "2026-10-01" }),
            ),
        ),
        (
            "a period on a repair",
            with(
                repair(h),
                "period",
                json!({ "start": "2026-10-01", "end": "2026-10-31" }),
            ),
        ),
        (
            "description over 2000 characters",
            with(bill(h), "description", json!(long_description)),
        ),
        (
            "reference over 80 characters",
            with(repair(h), "reference", json!(long_reference)),
        ),
        (
            "an impossible date",
            with(bill(h), "spentOn", json!("2026-02-30")),
        ),
        ("a missing payee", without(bill(h), "payee")),
        (
            "an unknown field",
            with(bill(h), "vendorSecret", json!("x")),
        ),
    ];
    for (label, body) in cases {
        let (status, json) = create(&e, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label}: {json}");
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR", "{label}");
    }
    assert_eq!(row_count(&pool, e.org).await, 0);
    assert_eq!(audits(&pool, e.org, "expense.create").await.len(), 0);

    // PATCH: the same rules on the fields it sends, and a null for a field that cannot be cleared.
    let expense = create_ok(&e, bill(h)).await;
    let id = expense["id"].as_str().unwrap().to_owned();
    for (label, body) in [
        ("amount 0", json!({ "amountMinor": 0 })),
        ("null payee", json!({ "payee": null })),
        ("null category", json!({ "category": null })),
        (
            "a period over 366 days",
            json!({ "period": { "start": "2026-10-01", "end": "2027-12-31" } }),
        ),
    ] {
        let (status, json) = patch(&e, &e.owner, &id, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "PATCH {label}: {json}");
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR", "PATCH {label}");
    }
    assert_eq!(audits(&pool, e.org, "expense.update").await.len(), 0);
}

#[sqlx::test]
async fn bad_query_parameters_are_400(pool: PgPool) {
    let e = env(&pool).await;
    for query in [
        "?from=2026-10-01",
        "?from=2026-10-01&to=2026-10-01",
        "?from=2026-01-01&to=2027-02-06",
        "?group=vacation",
        "?category=vacation",
        "?propertyId=not-a-uuid",
        "?cursor=%%%not-base64",
    ] {
        let (status, json) = get(&e, &e.owner, &format!("/expenses{query}")).await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "GET /expenses{query}: {json}"
        );
        assert_eq!(
            json["error"]["code"], "VALIDATION_ERROR",
            "GET /expenses{query}"
        );
    }
    let (status, json) = get(&e, &e.owner, "/expenses/summary?from=2026-10-01").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    let (status, json) = get(
        &e,
        &e.owner,
        "/expenses/summary?from=2026-01-01&to=2027-02-06",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
}

#[sqlx::test]
async fn a_ticket_on_another_property_is_422(pool: PgPool) {
    let e = env(&pool).await;
    let body = with(bill(e.lagoon), "maintenanceTicketId", json!(e.ticket));
    let (status, json) = create(&e, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "ticket_property_mismatch");

    let linked = create_ok(
        &e,
        with(repair(e.harbor), "maintenanceTicketId", json!(e.ticket)),
    )
    .await;
    let id = linked["id"].as_str().unwrap().to_owned();
    let (status, json) = patch(&e, &e.owner, &id, json!({ "propertyId": e.lagoon })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "ticket_property_mismatch");
    assert_eq!(audits(&pool, e.org, "expense.update").await.len(), 0);
}

#[sqlx::test]
async fn no_secret_or_other_user_field_appears_in_a_response(pool: PgPool) {
    let e = env(&pool).await;
    let created = create_ok(&e, bill(e.harbor)).await;
    let expected: BTreeSet<String> = [
        "id",
        "propertyId",
        "propertyName",
        "category",
        "group",
        "spentOn",
        "amountMinor",
        "currency",
        "payee",
        "description",
        "reference",
        "period",
        "maintenanceTicketId",
        "createdAt",
        "updatedAt",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(keys_of(&created), expected, "{created}");
    assert_eq!(
        keys_of(&created["payee"]),
        BTreeSet::from(["name".to_owned(), "kind".to_owned()])
    );
    let id = created["id"].as_str().unwrap().to_owned();

    let (_, one) = get(&e, &e.admin, &format!("/expenses/{id}")).await;
    assert_eq!(keys_of(&one), expected);
    let (_, list) = get(&e, &e.manager, "/expenses").await;
    assert_eq!(keys_of(&list["data"][0]), expected);
    assert_eq!(
        keys_of(&list),
        BTreeSet::from(["data".to_owned(), "nextCursor".to_owned()])
    );

    let text = format!("{created}{one}{list}");
    for banned in [
        "wifi",
        "doorCode",
        "door_code",
        "createdBy",
        "created_by",
        "userId",
        "email",
    ] {
        assert!(!text.contains(banned), "{banned} leaked: {text}");
    }
}

// ---------------------------------------------------------------------------------------------
// Positive cases.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn crud_round_trip_writes_one_audit_row_per_write(pool: PgPool) {
    let e = env(&pool).await;
    let created = create_ok(&e, bill(e.harbor)).await;
    assert_eq!(created["group"], "bill");
    assert_eq!(created["category"], "electricity");
    assert_eq!(created["spentOn"], "2026-10-05");
    assert_eq!(created["amountMinor"], 18_500);
    assert_eq!(created["currency"], "GHS");
    assert_eq!(created["propertyName"], "Harbor Loft");
    assert_eq!(created["payee"]["kind"], "vendor");
    assert_eq!(created["description"], "");
    assert_eq!(created["reference"], "");
    assert_eq!(created["period"]["start"], "2026-10-01");
    assert_eq!(created["period"]["end"], "2026-10-31");
    assert!(created["maintenanceTicketId"].is_null());
    let id = created["id"].as_str().unwrap().to_owned();

    let (status, json) = get(&e, &e.owner, &format!("/expenses/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["id"], created["id"]);

    // The manager may write; only the changed fields reach the audit row.
    let (status, json) = patch(
        &e,
        &e.manager,
        &id,
        json!({ "description": "Prepaid top-up", "reference": "RCPT-88" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["description"], "Prepaid top-up");

    // The admin clears the reference and nothing else.
    let (status, json) = patch(&e, &e.admin, &id, json!({ "reference": null })).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["reference"], "");

    let updates = audits(&pool, e.org, "expense.update").await;
    assert_eq!(updates.len(), 2, "one audit row per successful PATCH");
    let first_after = updates[0]["after"].as_object().unwrap();
    assert_eq!(
        first_after.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from(["description".to_owned(), "reference".to_owned()])
    );
    assert_eq!(updates[0]["before"]["description"], "");
    assert_eq!(updates[0]["after"]["description"], "Prepaid top-up");

    let creates = audits(&pool, e.org, "expense.create").await;
    assert_eq!(creates.len(), 1);
    assert_eq!(creates[0]["after"]["amountMinor"], 18_500);

    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &format!("/expenses/{id}"),
        Some(&e.admin),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = get(&e, &e.owner, &format!("/expenses/{id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let deletes = audits(&pool, e.org, "expense.delete").await;
    assert_eq!(deletes.len(), 1);
    assert_eq!(deletes[0]["before"]["amountMinor"], 18_500);
    assert_eq!(row_count(&pool, e.org).await, 0);
}

#[sqlx::test]
async fn patch_applies_the_rules_to_the_stored_result(pool: PgPool) {
    let e = env(&pool).await;
    let expense = create_ok(&e, repair(e.harbor)).await;
    let id = expense["id"].as_str().unwrap().to_owned();

    let (status, json) = patch(
        &e,
        &e.owner,
        &id,
        json!({ "category": "electrical_repair", "maintenanceTicketId": e.ticket }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["group"], "repair");
    assert_eq!(json["maintenanceTicketId"], json!(e.ticket));

    // A bill needs a period: the stored result is checked, so a category change alone is refused.
    let (status, json) = patch(&e, &e.owner, &id, json!({ "category": "electricity" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert_eq!(json["error"]["details"]["rule"], "billing_period_required");

    let (status, json) = patch(
        &e,
        &e.owner,
        &id,
        json!({ "category": "electricity", "period": { "start": "2026-10-01", "end": "2026-10-31" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["period"]["end"], "2026-10-31");

    let (status, json) = patch(&e, &e.owner, &id, json!({ "maintenanceTicketId": null })).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert!(json["maintenanceTicketId"].is_null());
}

#[sqlx::test]
async fn the_database_enforces_the_period_pair_and_keeps_expenses_on_ticket_delete(pool: PgPool) {
    let e = env(&pool).await;
    let half = sqlx::query(
        "INSERT INTO app.expenses (org_id, property_id, category, spent_on, amount_minor, currency,
                                   payee_name, payee_kind, period_start, created_by)
         VALUES ($1, $2, 'electricity', '2026-10-05', 100, 'GHS', 'Half', 'vendor', '2026-10-01', $3)",
    )
    .bind(e.org)
    .bind(e.harbor)
    .bind(e.owner_user)
    .execute(&pool)
    .await;
    assert!(half.is_err(), "a period needs both ends");

    let linked = create_ok(
        &e,
        with(repair(e.harbor), "maintenanceTicketId", json!(e.ticket)),
    )
    .await;
    sqlx::query("DELETE FROM app.maintenance_tickets WHERE id = $1")
        .bind(e.ticket)
        .execute(&pool)
        .await
        .unwrap();
    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/expenses/{}", linked["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert!(json["maintenanceTicketId"].is_null());
}

#[sqlx::test]
async fn the_list_pages_in_spent_on_order_and_filters(pool: PgPool) {
    let e = env(&pool).await;
    let mut ids = Vec::new();
    for (property, category, day, amount) in [
        (e.harbor, "plumbing", "2026-10-01", 1_000),
        (e.harbor, "linens", "2026-10-03", 2_000),
        (e.lagoon, "carpentry", "2026-10-03", 3_000),
        (e.harbor, "water_tank_cleaning", "2026-09-20", 4_000),
        (e.lagoon, "furniture", "2026-10-03", 5_000),
    ] {
        ids.push(insert_expense(&e, e.org, property, category, day, amount, "GHS").await);
    }
    let mut expected: Vec<(Date, Uuid)> = Vec::new();
    for (day, id) in [
        ("2026-10-01", ids[0]),
        ("2026-10-03", ids[1]),
        ("2026-10-03", ids[2]),
        ("2026-09-20", ids[3]),
        ("2026-10-03", ids[4]),
    ] {
        expected.push((d(day), id));
    }
    expected.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let expected_ids: Vec<String> = expected.iter().map(|(_, id)| id.to_string()).collect();

    // Pages of two, following nextCursor until it is null.
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let query = match &cursor {
            Some(c) => format!("/expenses?limit=2&cursor={c}"),
            None => "/expenses?limit=2".to_owned(),
        };
        let (status, json) = get(&e, &e.owner, &query).await;
        assert_eq!(status, StatusCode::OK, "{json}");
        for row in json["data"].as_array().unwrap() {
            seen.push(row["id"].as_str().unwrap().to_owned());
        }
        match json["nextCursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }
    assert_eq!(seen, expected_ids);

    let (_, json) = get(&e, &e.owner, &format!("/expenses?propertyId={}", e.lagoon)).await;
    assert_eq!(json["data"].as_array().unwrap().len(), 2);
    let (_, json) = get(&e, &e.owner, "/expenses?category=linens").await;
    assert_eq!(json["data"].as_array().unwrap().len(), 1);
    let (_, json) = get(&e, &e.owner, "/expenses?group=repair").await;
    let repairs: Vec<&str> = json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["category"].as_str().unwrap())
        .collect();
    assert_eq!(
        repairs.len(),
        3,
        "plumbing, carpentry and water tank cleaning: {repairs:?}"
    );
    // `to` is exclusive: the 3 October rows are out, the 1 September row is in.
    let (_, json) = get(&e, &e.owner, "/expenses?from=2026-09-01&to=2026-10-03").await;
    let days: Vec<&str> = json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["spentOn"].as_str().unwrap())
        .collect();
    assert_eq!(days, vec!["2026-10-01", "2026-09-20"]);
}

#[sqlx::test]
async fn the_summary_is_per_currency_and_exact(pool: PgPool) {
    let e = env(&pool).await;
    create_ok(&e, bill(e.harbor)).await; // GHS 18,500 bill
    create_ok(&e, repair(e.harbor)).await; // GHS 42,000 repair
    insert_expense(
        &e,
        e.org,
        e.lagoon,
        "furniture",
        "2026-10-15",
        90_000,
        "GHS",
    )
    .await;
    insert_expense(
        &e,
        e.org,
        e.harbor,
        "furniture",
        "2026-10-20",
        25_000,
        "USD",
    )
    .await;
    // On the exclusive end day: outside the range.
    insert_expense(
        &e,
        e.org,
        e.lagoon,
        "payment_fees",
        "2026-11-01",
        1_000,
        "GHS",
    )
    .await;
    let other = insert_other_org(&pool, e.owner_user, "Other Co").await;
    let foreign = insert_property(&pool, other, "Foreign Villa").await;
    insert_expense(&e, other, foreign, "plumbing", "2026-10-02", 777_777, "GHS").await;

    let (status, json) = get(
        &e,
        &e.owner,
        "/expenses/summary?from=2026-10-01&to=2026-11-01",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["from"], "2026-10-01");
    assert_eq!(json["to"], "2026-11-01");
    let by_currency = json["byCurrency"].as_array().unwrap();
    assert_eq!(by_currency.len(), 2, "one entry per currency: {json}");

    let ghs = by_currency.iter().find(|c| c["currency"] == "GHS").unwrap();
    assert_eq!(ghs["totalMinor"], 150_500);
    assert_eq!(
        ghs["byGroup"],
        json!({ "bill": 18_500, "repair": 42_000, "supply": 90_000, "other": 0 })
    );
    let category = |name: &str| {
        ghs["byCategory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["category"] == name)
            .map(|c| c["totalMinor"].clone())
    };
    assert_eq!(category("electricity"), Some(json!(18_500)));
    assert_eq!(category("plumbing"), Some(json!(42_000)));
    assert_eq!(category("furniture"), Some(json!(90_000)));
    assert_eq!(category("payment_fees"), None);
    let by_property = ghs["byProperty"].as_array().unwrap();
    assert_eq!(by_property.len(), 2);
    let property_total = |id: Uuid| {
        by_property
            .iter()
            .find(|p| p["propertyId"] == json!(id))
            .map(|p| p["totalMinor"].clone())
    };
    assert_eq!(property_total(e.harbor), Some(json!(60_500)));
    assert_eq!(property_total(e.lagoon), Some(json!(90_000)));

    let usd = by_currency.iter().find(|c| c["currency"] == "USD").unwrap();
    assert_eq!(usd["totalMinor"], 25_000);
    assert_eq!(
        usd["byGroup"],
        json!({ "bill": 0, "repair": 0, "supply": 25_000, "other": 0 })
    );
}

#[sqlx::test]
async fn the_summary_defaults_to_thirty_days(pool: PgPool) {
    let e = env(&pool).await;
    let (status, json) = get(&e, &e.owner, "/expenses/summary").await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let from = d(json["from"].as_str().unwrap());
    let to = d(json["to"].as_str().unwrap());
    assert_eq!((to - from).whole_days(), 30);
    assert_eq!(json["byCurrency"], json!([]));
}

#[sqlx::test]
async fn each_write_leaves_exactly_one_audit_row(pool: PgPool) {
    let e = env(&pool).await;
    let refused = create(&e, with(bill(e.harbor), "amountMinor", json!(0))).await;
    assert_eq!(refused.0, StatusCode::BAD_REQUEST);
    let refused = create(&e, without(bill(e.harbor), "period")).await;
    assert_eq!(refused.0, StatusCode::UNPROCESSABLE_ENTITY);
    let created = create_ok(&e, bill(e.harbor)).await;
    let id = created["id"].as_str().unwrap().to_owned();
    let (status, _) = patch(&e, &e.owner, &id, json!({ "description": "one" })).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &format!("/expenses/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT action, count(*)::bigint FROM app.audit_log
          WHERE org_id = $1 AND entity_type = 'expense'
          GROUP BY action ORDER BY action",
    )
    .bind(e.org)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            ("expense.create".to_owned(), 1),
            ("expense.delete".to_owned(), 1),
            ("expense.update".to_owned(), 1),
        ]
    );
}

#[sqlx::test]
async fn totals_are_per_currency_and_refuse_staff_outside_the_finance_roles(pool: PgPool) {
    let e = env(&pool).await;
    insert_expense(
        &e,
        e.org,
        e.harbor,
        "electricity",
        "2026-10-05",
        18_500,
        "GHS",
    )
    .await;
    insert_expense(
        &e,
        e.org,
        e.lagoon,
        "deep_cleaning",
        "2026-10-06",
        30_000,
        "GHS",
    )
    .await;
    insert_expense(&e, e.org, e.harbor, "linens", "2026-10-07", 7_000, "USD").await;

    let owner = Actor {
        user_id: e.owner_user,
        org_id: e.org,
        role: MemberRole::Owner,
    };
    let totals = expense_service::totals(&e.pool, &owner, d("2026-10-01"), d("2026-11-01"))
        .await
        .unwrap();
    assert_eq!(totals.by_currency.len(), 2);
    let ghs = totals
        .by_currency
        .iter()
        .find(|c| c.currency == "GHS")
        .unwrap();
    assert_eq!(ghs.total_minor, 48_500);
    assert_eq!(ghs.by_group.bill, 18_500);
    assert_eq!(ghs.by_group.repair, 30_000);
    assert_eq!(ghs.by_category.len(), 2);
    assert_eq!(ghs.by_property.len(), 2);
    let usd = totals
        .by_currency
        .iter()
        .find(|c| c.currency == "USD")
        .unwrap();
    assert_eq!(usd.total_minor, 7_000);
    assert_eq!(usd.by_group.supply, 7_000);

    for role in [
        MemberRole::Support,
        MemberRole::Cleaner,
        MemberRole::Maintenance,
    ] {
        let actor = Actor {
            user_id: e.owner_user,
            org_id: e.org,
            role,
        };
        let refused =
            expense_service::totals(&e.pool, &actor, d("2026-10-01"), d("2026-11-01")).await;
        assert!(refused.is_err(), "{role:?} must not read totals");
    }
}
