// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use parbe::audit::{self, Change};
use parbe::error::AppError;
use parbe_domain::ApiError;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn api_error(err: AppError) -> ApiError {
    match err {
        AppError::Api(api) => api,
        AppError::Internal(detail) => panic!("expected an API error, got internal: {detail}"),
    }
}

async fn org_with_owner(pool: &PgPool) -> (Uuid, Uuid) {
    let user = insert_user(pool, "err-owner", "err-owner@example.com", "Owner").await;
    let org = insert_org(pool, user, "Errors Org").await;
    (org, user)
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
async fn foreign_key_violation_maps_to_400_validation(pool: PgPool) {
    let (org, _owner) = org_with_owner(&pool).await;
    // A member row that names a user who does not exist breaks the foreign key.
    let err = sqlx::query(
        "INSERT INTO app.members (org_id, user_id, role) VALUES ($1, gen_random_uuid(), 'member')",
    )
    .bind(org)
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
async fn audit_write_redacts_and_records_actor_and_system_rows(pool: PgPool) {
    let (org, actor) = org_with_owner(&pool).await;

    let mut tx = pool.begin().await.unwrap();
    audit::write(
        &mut tx,
        org,
        Some(actor),
        Change {
            action: "org.update",
            entity_type: "organization",
            entity_id: Some(org),
            before: Some(json!({ "password": "old", "name": "Errors Org" })),
            after: Some(json!({ "password": "new", "name": "Errors Org II" })),
        },
    )
    .await
    .unwrap();
    audit::write(
        &mut tx,
        org,
        None,
        Change {
            action: "member.sync",
            entity_type: "member",
            entity_id: None,
            before: None,
            after: Some(json!({ "added": 2 })),
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let (changes, actor_id): (serde_json::Value, Option<Uuid>) = sqlx::query_as(
        "SELECT changes, actor_user_id FROM app.audit_log WHERE action = 'org.update'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(actor_id, Some(actor));
    assert_eq!(changes["before"]["password"], "***");
    assert_eq!(changes["after"]["password"], "***");
    assert_eq!(changes["after"]["name"], "Errors Org II");

    let system: Option<Uuid> =
        sqlx::query_scalar("SELECT actor_user_id FROM app.audit_log WHERE action = 'member.sync'")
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
    use parbe::extract::{ApiJson, ApiQuery};
    use serde::Deserialize;
    use tower::ServiceExt;

    use super::common::json_body;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "camelCase")]
    #[allow(dead_code)] // fields exist to be deserialized, not read
    struct Input {
        contact_name: String,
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
                    .body(Body::from(r#"{"contactName":"Jo","contactEmail":"x"}"#))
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
                    .body(Body::from(r#"{"contactName":"Jo"}"#))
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
