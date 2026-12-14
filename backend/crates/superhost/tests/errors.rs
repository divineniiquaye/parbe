// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::json;
use sqlx::PgPool;
use superhost::audit::{self, Change};
use superhost::calendar_guard::{self, Span};
use superhost::error::AppError;
use superhost_domain::ApiError;
use time::macros::date;
use uuid::Uuid;

fn api_error(err: AppError) -> ApiError {
    match err {
        AppError::Api(api) => api,
        AppError::Internal(detail) => panic!("expected an API error, got internal: {detail}"),
    }
}

async fn property_with_listing(pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    let user = insert_user(pool, "err-owner", "err-owner@example.com", "Owner").await;
    let org = insert_org(pool, user, "Errors Org").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune House') RETURNING id",
    )
    .bind(org)
    .fetch_one(pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', 'Dune', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("e".repeat(64))
    .fetch_one(pool)
    .await
    .unwrap();
    (org, property, listing)
}

#[sqlx::test]
async fn unique_violation_maps_to_409_conflict(pool: PgPool) {
    insert_user(&pool, "dup", "dup@example.com", "One").await;
    let err = sqlx::query(
        "INSERT INTO app.users (auth_user_id, email) VALUES ('dup-2', 'dup@example.com')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    let api = api_error(AppError::from(err));
    assert_eq!(api.status, 409);
    assert_eq!(api.code, "CONFLICT");
}

#[sqlx::test]
async fn exclusion_violation_maps_to_409_calendar_conflict(pool: PgPool) {
    let (org, property, listing) = property_with_listing(&pool).await;
    sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, check_in, check_out)
         VALUES ($1, $2, $3, '2026-12-01', '2026-12-04')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();
    let err = sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, check_in, check_out)
         VALUES ($1, $2, $3, '2026-12-02', '2026-12-03')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap_err();
    let api = api_error(AppError::from(err));
    assert_eq!(api.status, 409);
    assert_eq!(api.code, "CALENDAR_CONFLICT");
}

#[sqlx::test]
async fn foreign_key_violation_maps_to_400_validation(pool: PgPool) {
    let (org, property, _listing) = property_with_listing(&pool).await;
    let err = sqlx::query(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, check_in, check_out)
         VALUES ($1, $2, gen_random_uuid(), '2026-12-01', '2026-12-04')",
    )
    .bind(org)
    .bind(property)
    .execute(&pool)
    .await
    .unwrap_err();
    let api = api_error(AppError::from(err));
    assert_eq!(api.status, 400);
    assert_eq!(api.code, "VALIDATION_ERROR");
}

#[sqlx::test]
async fn row_not_found_maps_to_404(pool: PgPool) {
    let err = sqlx::query("SELECT id FROM app.users WHERE id = gen_random_uuid()")
        .fetch_one(&pool)
        .await
        .unwrap_err();
    let api = api_error(AppError::from(err));
    assert_eq!(api.status, 404);
    assert_eq!(api.code, "NOT_FOUND");
}

#[sqlx::test]
async fn other_database_errors_are_internal_and_generic(pool: PgPool) {
    let err = sqlx::query("SELECT * FROM app.table_that_does_not_exist")
        .fetch_one(&pool)
        .await
        .unwrap_err();
    assert!(matches!(AppError::from(err), AppError::Internal(_)));
}

#[sqlx::test]
async fn lock_reports_missing_and_archived_properties(pool: PgPool) {
    let (org, property, _listing) = property_with_listing(&pool).await;
    let mut tx = pool.begin().await.unwrap();

    let missing = calendar_guard::lock_active_property(&mut tx, org, Uuid::new_v4())
        .await
        .unwrap_err();
    assert_eq!(api_error(missing).status, 404);

    let other_org = Uuid::new_v4();
    let foreign = calendar_guard::lock_active_property(&mut tx, other_org, property)
        .await
        .unwrap_err();
    assert_eq!(
        api_error(foreign).status,
        404,
        "another org's row is 404, never 403"
    );

    calendar_guard::lock_active_property(&mut tx, org, property)
        .await
        .expect("active property locks");
    tx.rollback().await.unwrap();

    sqlx::query("UPDATE app.properties SET archived_at = now() WHERE id = $1")
        .bind(property)
        .execute(&pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let archived = calendar_guard::lock_active_property(&mut tx, org, property)
        .await
        .unwrap_err();
    let api = api_error(archived);
    assert_eq!(api.status, 422);
    assert_eq!(api.details.unwrap()["rule"], "property_archived");
}

#[sqlx::test]
async fn ensure_free_reports_conflicts_with_details(pool: PgPool) {
    let (org, property, listing) = property_with_listing(&pool).await;
    sqlx::query(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, '2026-12-10', '2026-12-12', 'Owner stay')",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .execute(&pool)
    .await
    .unwrap();

    let mut tx = pool.begin().await.unwrap();
    let span = Span {
        start: date!(2026 - 12 - 11),
        end: date!(2026 - 12 - 13),
    };
    let err = calendar_guard::ensure_free(&mut tx, org, property, span, None)
        .await
        .unwrap_err();
    let api = api_error(err);
    assert_eq!(api.code, "CALENDAR_CONFLICT");
    let conflicts = &api.details.unwrap()["conflicts"];
    assert_eq!(conflicts[0]["type"], "block");
    assert_eq!(conflicts[0]["start"], "2026-12-10");
    assert_eq!(conflicts[0]["end"], "2026-12-12");

    // Back-to-back with the block is free.
    let adjacent = Span {
        start: date!(2026 - 12 - 12),
        end: date!(2026 - 12 - 14),
    };
    calendar_guard::ensure_free(&mut tx, org, property, adjacent, None)
        .await
        .expect("checkout day equal to block end does not overlap");
}

#[sqlx::test]
async fn audit_write_redacts_and_records_actor_and_system_rows(pool: PgPool) {
    let (org, property, _listing) = property_with_listing(&pool).await;
    let actor: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = 'err-owner'")
            .fetch_one(&pool)
            .await
            .unwrap();

    let mut tx = pool.begin().await.unwrap();
    audit::write(
        &mut tx,
        org,
        Some(actor),
        Change {
            action: "property.update",
            entity_type: "property",
            entity_id: Some(property),
            before: Some(json!({ "wifi_password": "old", "name": "Dune" })),
            after: Some(json!({ "wifiPassword": "new", "name": "Dune II" })),
        },
    )
    .await
    .unwrap();
    audit::write(
        &mut tx,
        org,
        None,
        Change {
            action: "ical.sync",
            entity_type: "listing",
            entity_id: None,
            before: None,
            after: Some(json!({ "reservationsCreated": 2 })),
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let (changes, actor_id): (serde_json::Value, Option<Uuid>) = sqlx::query_as(
        "SELECT changes, actor_user_id FROM app.audit_log WHERE action = 'property.update'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(actor_id, Some(actor));
    assert_eq!(changes["before"]["wifi_password"], "***");
    assert_eq!(changes["after"]["wifiPassword"], "***");
    assert_eq!(changes["after"]["name"], "Dune II");

    let system: Option<Uuid> =
        sqlx::query_scalar("SELECT actor_user_id FROM app.audit_log WHERE action = 'ical.sync'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(system.is_none(), "system writes have a null actor");
}

mod extractors {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::post;
    use serde::Deserialize;
    use superhost::extract::{ApiJson, ApiQuery};
    use tower::ServiceExt;

    use super::common::json_body;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "camelCase")]
    #[allow(dead_code)] // fields exist to be deserialized, not read
    struct Input {
        guest_name: String,
    }

    #[derive(Deserialize)]
    #[allow(dead_code)] // fields exist to be deserialized, not read
    struct Params {
        limit: Option<i64>,
    }

    fn app() -> Router {
        Router::new()
            .route(
                "/body",
                post(|ApiJson(_input): ApiJson<Input>| async { StatusCode::NO_CONTENT }),
            )
            .route(
                "/query",
                axum::routing::get(|ApiQuery(_p): ApiQuery<Params>| async { StatusCode::OK }),
            )
    }

    #[tokio::test]
    async fn unknown_body_field_is_400_envelope() {
        let response = app()
            .oneshot(
                Request::post("/body")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"guestName":"Jo","guestEmail":"x"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let json = json_body(response).await;
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
        assert!(json["error"]["details"]["fields"]["body"].is_string());
    }

    #[tokio::test]
    async fn valid_body_passes() {
        let response = app()
            .oneshot(
                Request::post("/body")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"guestName":"Jo"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn bad_query_type_is_400_envelope() {
        let response = app()
            .oneshot(
                Request::get("/query?limit=lots")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let json = json_body(response).await;
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
        assert!(json["error"]["details"]["fields"]["query"].is_string());
    }
}
