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
    manager: String,
    cleaner: String,
    cleaner_user: Uuid,
    maintenance: String,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "p-owner", "p-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let manager = insert_user(&pool, "p-mgr", "p-mgr@example.com", "Mo").await;
    let cleaner_user = insert_user(&pool, "p-cln", "p-cln@example.com", "Casey").await;
    let fixit = insert_user(&pool, "p-fix", "p-fix@example.com", "Frank").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, cleaner_user, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;
    Env {
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        owner: token_for(&keys, "p-owner", "p-owner@example.com", "Owen"),
        manager: token_for(&keys, "p-mgr", "p-mgr@example.com", "Mo"),
        cleaner: token_for(&keys, "p-cln", "p-cln@example.com", "Casey"),
        cleaner_user,
        maintenance: token_for(&keys, "p-fix", "p-fix@example.com", "Frank"),
        keys,
    }
}

async fn create_dune(e: &Env) -> String {
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({
            "name": "Dune House",
            "address": { "line1": "12 Dune Rd", "city": "Montauk", "region": "NY", "postalCode": "11954", "countryCode": "US" },
            "timezone": "America/New_York",
            "bedrooms": 3, "bathrooms": 2, "maxGuests": 6,
            "checkInTime": "15:00", "checkOutTime": "11:00",
            "wifiName": "DuneHouse", "wifiPassword": "sandy-toes-42", "doorCode": "4821",
            "amenities": ["Hot_Tub", "wifi", "WIFI", " parking "]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

async fn open_task_at(pool: &PgPool, org: Uuid, property: &str, assignee: Uuid, status: &str) {
    let property: Uuid = property.parse().unwrap();
    sqlx::query(
        "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, status, scheduled_for, assignee_user_id, completed_at)
         VALUES ($1, $2, 'adhoc', $3::app.cleaning_status, '2026-12-05', $4,
                 CASE WHEN $3 = 'done' THEN now() END)",
    )
    .bind(org)
    .bind(property)
    .bind(status)
    .bind(assignee)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn owner_creates_with_defaults_normalized_amenities_and_vault(pool: PgPool) {
    let e = env(pool).await;
    let id = create_dune(&e).await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Dune House");
    assert_eq!(body["kind"], "apartment", "kind defaults to apartment");
    assert!(body["spaceType"].is_null(), "apartments have no space type");
    assert_eq!(body["address"]["countryCode"], "US");
    assert_eq!(body["checkInTime"], "15:00");
    assert_eq!(body["halfBathrooms"], 0, "default applied");
    assert_eq!(
        body["amenities"],
        json!(["hot_tub", "wifi", "parking"]),
        "lowercased, trimmed, deduped"
    );
    assert_eq!(body["access"]["visible"], true);
    assert_eq!(body["access"]["wifiPassword"], "sandy-toes-42");
    assert_eq!(body["access"]["doorCode"], "4821");
    assert_eq!(body["listingCount"], 0);
    assert!(body["coverPhotoUrl"].is_null());
}

#[sqlx::test]
async fn create_validates_and_reports_every_bad_field(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "timezone": "Not/A zone", "checkInTime": "25:00", "bedrooms": 500, "address": { "countryCode": "USA" } })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = &body["error"]["details"]["fields"];
    assert!(fields["name"].is_string(), "name is required on create");
    assert!(fields["timezone"].is_string());
    assert!(fields["checkInTime"].is_string());
    assert!(fields["bedrooms"].is_string());
    assert!(fields["address.countryCode"].is_string());
}

#[sqlx::test]
async fn unknown_fields_are_rejected(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "name": "X", "owner": "me" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
}

#[sqlx::test]
async fn amenities_accept_200_and_refuse_201(pool: PgPool) {
    let e = env(pool).await;
    let tags = |n: usize| -> Vec<String> { (0..n).map(|i| format!("amenity_{i}")).collect() };

    let (status, created) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "name": "Full Catalogue", "amenities": tags(200) })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["amenities"].as_array().unwrap().len(), 200);
    let id = created["id"].as_str().unwrap().to_owned();

    let (status, body) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "name": "Too Many", "amenities": tags(201) })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert!(body["error"]["details"]["fields"]["amenities"].is_string());

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "amenities": tags(201) })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["error"]["details"]["fields"]["amenities"].is_string());

    let (status, kept) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        kept["amenities"].as_array().unwrap().len(),
        200,
        "a refused PATCH writes nothing"
    );
}

#[sqlx::test]
async fn cleaner_sees_vault_only_while_assigned_to_an_open_task(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let path = format!("/properties/{id}");

    let (status, body) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "property basics are visible");
    assert_eq!(
        body["access"],
        json!({ "visible": false, "wifiPassword": null, "doorCode": null })
    );

    open_task_at(&pool, e.org, &id, e.cleaner_user, "scheduled").await;
    let (_, body) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        body["access"]["visible"], true,
        "open task grants the vault"
    );
    assert_eq!(body["access"]["doorCode"], "4821");

    sqlx::query(
        "UPDATE app.cleaning_tasks SET status = 'done', completed_at = now() WHERE org_id = $1",
    )
    .bind(e.org)
    .execute(&pool)
    .await
    .unwrap();
    let (_, body) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        body["access"]["visible"], false,
        "a done task revokes the vault"
    );
    assert!(body["access"]["doorCode"].is_null());
}

#[sqlx::test]
async fn assigned_cleaner_cannot_clear_vault_secrets(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let path = format!("/properties/{id}");
    open_task_at(&pool, e.org, &id, e.cleaner_user, "scheduled").await;

    for patch in [json!({ "wifiPassword": null }), json!({ "doorCode": null })] {
        let (status, body) = send(
            &e.app,
            Method::PATCH,
            &path,
            Some(&e.cleaner),
            Some(e.org),
            Some(patch),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["error"]["code"], "FORBIDDEN");
    }

    let (status, body) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["access"]["wifiPassword"], "sandy-toes-42", "unchanged");
    assert_eq!(body["access"]["doorCode"], "4821", "unchanged");
}

#[sqlx::test]
async fn maintenance_never_sees_the_vault(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let fixit_user: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'p-fix'")
            .fetch_one(&pool)
            .await
            .unwrap();
    open_task_at(&pool, e.org, &id, fixit_user, "scheduled").await;
    let (status, body) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.maintenance),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["access"]["visible"], false);
    assert!(body["access"]["wifiPassword"].is_null());
}

#[sqlx::test]
async fn manager_sees_the_vault_and_lists_never_do(pool: PgPool) {
    let e = env(pool).await;
    let id = create_dune(&e).await;
    let (_, body) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(body["access"]["visible"], true);

    let (status, body) = send(
        &e.app,
        Method::GET,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let row = &body["data"][0];
    assert_eq!(
        row["access"],
        json!({ "visible": false, "wifiPassword": null, "doorCode": null })
    );
    assert!(body["nextCursor"].is_null());
}

#[sqlx::test]
async fn cleaners_may_read_properties_but_not_write_them(pool: PgPool) {
    let e = env(pool).await;
    let id = create_dune(&e).await;
    let (status, _) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "name": "Nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.maintenance),
        Some(e.org),
        Some(json!({ "notes": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &format!("/properties/{id}"),
        Some(&e.manager),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "managers may archive");
}

#[sqlx::test]
async fn patch_keeps_untouched_fields_and_replaces_address_wholesale(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "address": { "line1": "1 New St" }, "amenities": ["Pool"], "doorCode": "9999" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["address"]["line1"], "1 New St");
    assert_eq!(
        body["address"]["city"], "",
        "a provided address replaces every address field"
    );
    assert!(body["address"]["countryCode"].is_null());
    assert_eq!(body["name"], "Dune House", "omitted fields are unchanged");
    assert_eq!(body["bedrooms"], 3);
    assert_eq!(body["amenities"], json!(["pool"]));
    assert_eq!(body["access"]["doorCode"], "9999");
}

#[sqlx::test]
async fn patch_null_clears_a_vault_secret_and_omitted_keeps_it(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let path = format!("/properties/{id}");

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "notes": "omits both secrets" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["access"]["wifiPassword"], "sandy-toes-42",
        "omitted keeps"
    );
    assert_eq!(body["access"]["doorCode"], "4821", "omitted keeps");

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "wifiPassword": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["access"]["wifiPassword"], "",
        "null clears the wifi password"
    );
    assert_eq!(
        body["access"]["doorCode"], "4821",
        "the other secret is untouched"
    );

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &path,
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "doorCode": null, "wifiName": "Guest" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["access"]["doorCode"], "", "null clears the door code");
    assert_eq!(
        body["wifiName"], "Guest",
        "other fields in the same PATCH still apply"
    );

    let stored: (String, String) = sqlx::query_as(
        "SELECT wifi_password, door_code FROM app.properties WHERE org_id = $1 AND id = $2",
    )
    .bind(e.org)
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        stored,
        (String::new(), String::new()),
        "both cleared in the database"
    );
}

#[sqlx::test]
async fn create_refuses_null_and_patch_refuses_wrong_types(pool: PgPool) {
    let e = env(pool).await;
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "name": "Dune House", "doorCode": null })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert!(body["error"]["details"]["fields"]["doorCode"].is_string());

    let id = create_dune(&e).await;
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "wifiPassword": 1234 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");

    let (status, body) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["access"]["wifiPassword"], "sandy-toes-42",
        "a refused PATCH changes nothing"
    );
}

#[sqlx::test]
async fn null_clear_is_audited_with_secrets_redacted(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "wifiPassword": null, "doorCode": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let changes: Value =
        sqlx::query_scalar("SELECT changes FROM app.audit_log WHERE action = 'property.update'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(changes["before"]["wifiPassword"], "***");
    assert_eq!(changes["before"]["doorCode"], "***");
    assert_eq!(changes["after"]["wifiPassword"], "***");
    assert_eq!(changes["after"]["doorCode"], "***");
    let raw = changes.to_string();
    assert!(
        !raw.contains("sandy-toes-42") && !raw.contains("4821"),
        "no secret reaches the audit log"
    );
}

#[sqlx::test]
async fn archive_hides_by_default_and_repeats_safely(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let path = format!("/properties/{id}");
    let (status, _) = send(
        &e.app,
        Method::DELETE,
        &path,
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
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
        "archiving twice is harmless"
    );

    let (_, body) = send(
        &e.app,
        Method::GET,
        "/properties",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(body["data"].as_array().unwrap().len(), 0);
    let (_, body) = send(
        &e.app,
        Method::GET,
        "/properties?includeArchived=true",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert!(body["data"][0]["archivedAt"].is_string());

    let archives: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.audit_log WHERE action = 'property.archive'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(archives, 1, "the second call writes no second audit row");
}

#[sqlx::test]
async fn other_org_property_is_404_for_every_verb(pool: PgPool) {
    let e = env(pool.clone()).await;
    let outsider = insert_user(&pool, "p-out", "p-out@example.com", "Out").await;
    let outsider_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    let outsider_token = token_for(&e.keys, "p-out", "p-out@example.com", "Out");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Their House') RETURNING id",
    )
    .bind(outsider_org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let path = format!("/properties/{id}");
    let checklist = format!("{path}/checklist");

    // The storefront owner, through the storefront header: the foreign property does not exist.
    for (method, path, body) in [
        (Method::GET, &path, None),
        (Method::PATCH, &path, Some(json!({ "notes": "x" }))),
        (Method::DELETE, &path, None),
        (Method::GET, &checklist, None),
        (Method::PUT, &checklist, Some(json!({ "items": [] }))),
    ] {
        let (status, json) = send(&e.app, method, path, Some(&e.owner), Some(e.org), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
        assert_eq!(json["error"]["code"], "NOT_FOUND");
    }

    // Naming the other org in the header is 403, even for its own owner; so is the storefront header
    // without a storefront membership. Both are refused before the property is looked at.
    for header in [outsider_org, e.org] {
        let (status, json) = send(
            &e.app,
            Method::GET,
            &path,
            Some(&outsider_token),
            Some(header),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    }

    let untouched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.properties WHERE id = $1 AND notes = '' AND archived_at IS NULL",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(untouched, 1, "the foreign property is unchanged");
}

#[sqlx::test]
async fn checklist_replace_is_ordered_audited_and_role_gated(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let path = format!("/properties/{id}/checklist");

    let (status, _) = send(
        &e.app,
        Method::PUT,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "items": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(
        &e.app,
        Method::PUT,
        &path,
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "items": [{ "label": "Strip beds" }, { "label": "  Restock towels " }, { "label": "Lock doors" }] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = body["data"].as_array().unwrap();
    assert_eq!(
        items
            .iter()
            .map(|i| i["position"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert_eq!(items[1]["label"], "Restock towels");

    let (status, body) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["data"].as_array().unwrap().len(),
        3,
        "any member can read the checklist"
    );

    let (status, _) = send(
        &e.app,
        Method::PUT,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "items": [{ "label": "" }] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let too_many: Vec<Value> = (0..51)
        .map(|i| json!({ "label": format!("item {i}") }))
        .collect();
    let (status, _) = send(
        &e.app,
        Method::PUT,
        &path,
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "items": too_many })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "at most 50 items");

    let changes: Value =
        sqlx::query_scalar("SELECT changes FROM app.audit_log WHERE action = 'checklist.replace'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        changes["after"]["items"],
        json!(["Strip beds", "Restock towels", "Lock doors"])
    );
}

#[sqlx::test]
async fn audit_records_property_changes_with_secrets_redacted(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        Some(json!({ "wifiPassword": "new-pass", "notes": "updated" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let changes: Value =
        sqlx::query_scalar("SELECT changes FROM app.audit_log WHERE action = 'property.update'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(changes["before"]["wifiPassword"], "***");
    assert_eq!(changes["after"]["wifiPassword"], "***");
    assert_eq!(changes["after"]["notes"], "updated");
    let raw = changes.to_string();
    assert!(
        !raw.contains("sandy-toes-42") && !raw.contains("new-pass"),
        "no secret reaches the audit log"
    );
}

#[sqlx::test]
async fn ensure_active_reports_missing_and_archived(pool: PgPool) {
    let e = env(pool.clone()).await;
    let id = create_dune(&e).await;
    let property: Uuid = id.parse().unwrap();
    let mut conn = pool.acquire().await.unwrap();
    superhost::features::properties::service::ensure_active(&mut conn, e.org, property)
        .await
        .expect("active");
    let missing =
        superhost::features::properties::service::ensure_active(&mut conn, e.org, Uuid::new_v4())
            .await
            .unwrap_err();
    assert!(matches!(missing, superhost::error::AppError::Api(ref a) if a.status == 404));
    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(property)
        .execute(&pool)
        .await
        .unwrap();
    let archived =
        superhost::features::properties::service::ensure_active(&mut conn, e.org, property)
            .await
            .unwrap_err();
    match archived {
        superhost::error::AppError::Api(api) => {
            assert_eq!(api.status, 422);
            assert_eq!(api.details.unwrap()["rule"], "property_archived");
        }
        other => panic!("expected 422, got {other:?}"),
    }
}

#[sqlx::test]
async fn a_property_can_be_changed_into_a_bookable_space(pool: PgPool) {
    let e = env(pool).await;
    let id = create_dune(&e).await;

    let (status, body) = send(
        &e.app,
        Method::PATCH,
        &format!("/properties/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({
            "kind": "space",
            "spaceType": "pool",
            "checkInTime": "08:00",
            "checkOutTime": "20:00",
            "bedrooms": 0,
            "bathrooms": 0,
            "halfBathrooms": 0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["kind"], "space");
    assert_eq!(body["spaceType"], "pool");

    let (status, body) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{id}"),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["kind"], "space", "the kind persists");
    assert_eq!(body["spaceType"], "pool", "the space type persists");
}
