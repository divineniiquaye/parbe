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
    property: Uuid,
    owner: String,
    manager: String,
    cleaner: String,
    other_cleaner: String,
    maintenance: String,
    task: Uuid,
    ticket: Uuid,
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "u-owner", "u-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Coastline Stays").await;
    let manager = insert_user(&pool, "u-mgr", "u-mgr@example.com", "Mo").await;
    let cleaner_user = insert_user(&pool, "u-cln", "u-cln@example.com", "Casey").await;
    let other = insert_user(&pool, "u-cln2", "u-cln2@example.com", "Riley").await;
    let fixit = insert_user(&pool, "u-fix", "u-fix@example.com", "Frank").await;
    add_member(&pool, org, manager, "manager").await;
    add_member(&pool, org, cleaner_user, "cleaner").await;
    add_member(&pool, org, other, "cleaner").await;
    add_member(&pool, org, fixit, "maintenance").await;
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let task: Uuid = sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, scheduled_for, assignee_user_id)
         VALUES ($1, $2, 'adhoc', '2026-12-05', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(cleaner_user)
    .fetch_one(&pool)
    .await
    .unwrap();
    let ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         SELECT $1, $2, 'Leak', id FROM app.users WHERE auth_user_id = 'u-fix' RETURNING id",
    )
    .bind(org)
    .bind(property)
    .fetch_one(&pool)
    .await
    .unwrap();
    Env {
        app: app(state_with_db(pool, &keys)),
        org,
        property,
        owner: token_for(&keys, "u-owner", "u-owner@example.com", "Owen"),
        manager: token_for(&keys, "u-mgr", "u-mgr@example.com", "Mo"),
        cleaner: token_for(&keys, "u-cln", "u-cln@example.com", "Casey"),
        other_cleaner: token_for(&keys, "u-cln2", "u-cln2@example.com", "Riley"),
        maintenance: token_for(&keys, "u-fix", "u-fix@example.com", "Frank"),
        task,
        ticket,
        keys,
    }
}

fn blob(org: Uuid, entity: &str, id: Uuid, name: &str) -> (String, String) {
    let pathname = format!("org/{org}/{entity}/{id}/{name}");
    (
        format!("https://abc123xyz.public.blob.vercel-storage.com/{pathname}"),
        pathname,
    )
}

fn payload_for(
    org: Uuid,
    entity: &str,
    id: Uuid,
    name: &str,
    content_type: &str,
    size: i64,
) -> Value {
    let (url, pathname) = blob(org, entity, id, name);
    json!({
        "entityType": entity,
        "entityId": id,
        "url": url,
        "pathname": pathname,
        "contentType": content_type,
        "sizeBytes": size,
        "originalName": name,
    })
}

async fn upload(e: &Env, token: &str, payload: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::POST,
        "/uploads",
        Some(token),
        Some(e.org),
        Some(payload),
    )
    .await
}

#[sqlx::test]
async fn owner_attaches_a_photo_to_a_property_and_it_becomes_the_cover(pool: PgPool) {
    let e = env(pool).await;
    let (_, before) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{}", e.property),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert!(before["coverPhotoUrl"].is_null());

    let (status, created) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "IMG_2231.jpg",
            "image/jpeg",
            5_000_000,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["kind"], "image");
    assert_eq!(created["uploadedBy"]["name"], "Owen");

    let (status, pdf) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "wifi-card.pdf",
            "application/pdf",
            120_000,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(pdf["kind"], "document");

    let (_, after) = send(
        &e.app,
        Method::GET,
        &format!("/properties/{}", e.property),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(
        after["coverPhotoUrl"], created["url"],
        "documents never become the cover"
    );

    let (_, list) = send(
        &e.app,
        Method::GET,
        &format!("/uploads?entityType=property&entityId={}", e.property),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(list["data"].as_array().unwrap().len(), 2);
    assert_eq!(
        list["data"][0]["contentType"], "application/pdf",
        "newest first"
    );
}

#[sqlx::test]
async fn blob_host_scheme_and_pathname_are_enforced(pool: PgPool) {
    let e = env(pool).await;
    let mut payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
    payload["url"] = json!("https://evil.example.com/a.jpg");
    let (status, body) = upload(&e, &e.owner, payload).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["details"]["fields"]["url"].is_string());

    let mut payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
    payload["url"] = json!(
        payload["url"]
            .as_str()
            .unwrap()
            .replace("https://", "http://")
    );
    assert_eq!(
        upload(&e, &e.owner, payload).await.0,
        StatusCode::BAD_REQUEST,
        "https only"
    );

    let mut payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
    payload["url"] = json!("https://Abc.public.blob.vercel-storage.com.evil.test/x.jpg");
    assert_eq!(
        upload(&e, &e.owner, payload).await.0,
        StatusCode::BAD_REQUEST
    );

    let mut payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
    payload["pathname"] = json!(format!(
        "org/{}/property/{}/a.jpg",
        Uuid::new_v4(),
        e.property
    ));
    let (status, body) = upload(&e, &e.owner, payload).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["error"]["details"]["fields"]["pathname"].is_string(),
        "pathname must carry this org"
    );
}

#[sqlx::test]
async fn content_type_and_size_limits_follow_the_contract(pool: PgPool) {
    let e = env(pool).await;
    let (status, _) = upload(
        &e,
        &e.owner,
        payload_for(e.org, "property", e.property, "a.gif", "image/gif", 100),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "gif is not allowed");

    let fifteen_mib = 15 * 1024 * 1024;
    let (status, _) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "a.jpg",
            "image/jpeg",
            fifteen_mib,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "15 MiB image is the maximum");
    let (status, _) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "b.jpg",
            "image/jpeg",
            fifteen_mib + 1,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "c.pdf",
            "application/pdf",
            25 * 1024 * 1024,
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "25 MiB document is the maximum"
    );
    let (status, _) = upload(
        &e,
        &e.owner,
        payload_for(e.org, "property", e.property, "d.pdf", "application/pdf", 0),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "empty files are refused");
}

#[sqlx::test]
async fn duplicate_urls_conflict(pool: PgPool) {
    let e = env(pool).await;
    let payload = payload_for(e.org, "property", e.property, "dup.jpg", "image/jpeg", 10);
    assert_eq!(
        upload(&e, &e.owner, payload.clone()).await.0,
        StatusCode::CREATED
    );
    let (status, body) = upload(&e, &e.owner, payload).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "CONFLICT");
}

#[sqlx::test]
async fn cleaners_attach_to_their_own_task_only_and_cannot_touch_properties(pool: PgPool) {
    let e = env(pool).await;
    let (status, _) = upload(
        &e,
        &e.cleaner,
        payload_for(e.org, "cleaning_task", e.task, "done.jpg", "image/jpeg", 10),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "the assignee may upload to their task"
    );

    let (status, _) = upload(
        &e,
        &e.other_cleaner,
        payload_for(e.org, "cleaning_task", e.task, "nope.jpg", "image/jpeg", 10),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a task that is not theirs is invisible"
    );

    let (status, _) = upload(
        &e,
        &e.cleaner,
        payload_for(e.org, "property", e.property, "nope.jpg", "image/jpeg", 10),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (_, list) = send(
        &e.app,
        Method::GET,
        &format!("/uploads?entityType=cleaning_task&entityId={}", e.task),
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    let (status, _) = send(
        &e.app,
        Method::GET,
        &format!("/uploads?entityType=cleaning_task&entityId={}", e.task),
        Some(&e.other_cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn maintenance_uploads_follow_ticket_visibility(pool: PgPool) {
    let e = env(pool).await;
    let (status, _) = upload(
        &e,
        &e.maintenance,
        payload_for(
            e.org,
            "maintenance_ticket",
            e.ticket,
            "leak.jpg",
            "image/jpeg",
            10,
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "the reporter may attach photos"
    );
    let (status, _) = upload(
        &e,
        &e.other_cleaner,
        payload_for(
            e.org,
            "maintenance_ticket",
            e.ticket,
            "x.jpg",
            "image/jpeg",
            10,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, detail) = send(
        &e.app,
        Method::GET,
        &format!("/maintenance-tickets/{}", e.ticket),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(detail["ticket"]["photoCount"], 1);
}

#[sqlx::test]
async fn cleaning_task_photo_count_reflects_uploads(pool: PgPool) {
    let e = env(pool).await;
    upload(
        &e,
        &e.cleaner,
        payload_for(e.org, "cleaning_task", e.task, "1.jpg", "image/jpeg", 10),
    )
    .await;
    upload(
        &e,
        &e.cleaner,
        payload_for(e.org, "cleaning_task", e.task, "2.jpg", "image/jpeg", 10),
    )
    .await;
    let (_, task) = send(
        &e.app,
        Method::GET,
        &format!("/cleaning-tasks/{}", e.task),
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(task["photoCount"], 2);
}

#[sqlx::test]
async fn listing_needs_both_parameters(pool: PgPool) {
    let e = env(pool).await;
    let (status, _) = send(
        &e.app,
        Method::GET,
        "/uploads",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &e.app,
        Method::GET,
        "/uploads?entityType=property",
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn other_orgs_entities_are_404(pool: PgPool) {
    let e = env(pool.clone()).await;
    let stranger = insert_user(&pool, "u-out", "u-out@example.com", "Out").await;
    let other_org = insert_other_org(&pool, stranger, "Elsewhere").await;
    let foreign_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Theirs') RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (url, pathname) = blob(other_org, "property", foreign_property, "theirs.jpg");
    let foreign_upload: Uuid = sqlx::query_scalar(
        "INSERT INTO app.uploads (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes, uploaded_by)
         VALUES ($1, 'property', $2, 'image', $3, $4, 'image/jpeg', 10, $5) RETURNING id",
    )
    .bind(other_org)
    .bind(foreign_property)
    .bind(url)
    .bind(pathname)
    .bind(stranger)
    .fetch_one(&pool)
    .await
    .unwrap();
    let payload = payload_for(
        e.org,
        "property",
        foreign_property,
        "x.jpg",
        "image/jpeg",
        10,
    );

    // The storefront owner, through the storefront header: every verb is 404.
    let (status, _) = upload(&e, &e.owner, payload.clone()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let list = format!("/uploads?entityType=property&entityId={foreign_property}");
    let row = format!("/uploads/{foreign_upload}");
    for (method, path, body) in [
        (Method::GET, &list, None),
        (Method::PATCH, &row, Some(json!({ "caption": "Mine" }))),
        (Method::DELETE, &row, None),
    ] {
        let what = format!("{method} {path}");
        let (status, body) = send(&e.app, method, path, Some(&e.owner), Some(e.org), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{what} {body}");
    }

    // The same upload naming the other org in the header is 403, even for its own owner.
    let (status, body) = send(
        &e.app,
        Method::POST,
        "/uploads",
        Some(&token_for(&e.keys, "u-out", "u-out@example.com", "Out")),
        Some(other_org),
        Some(payload),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.uploads WHERE id = $1 AND caption = ''")
            .bind(foreign_upload)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(rows, 1, "the foreign upload is unchanged");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM app.uploads")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 1, "nothing was recorded");
}

#[sqlx::test]
async fn caption_edits_are_for_the_uploader_or_writers_and_deletes_return_the_url(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, created) = upload(
        &e,
        &e.cleaner,
        payload_for(e.org, "cleaning_task", e.task, "room.jpg", "image/jpeg", 10),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let url = created["url"].as_str().unwrap().to_owned();

    let (status, updated) = send(
        &e.app,
        Method::PATCH,
        &format!("/uploads/{id}"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "caption": "Bedroom 2 done" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["caption"], "Bedroom 2 done");

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/uploads/{id}"),
        Some(&e.manager),
        Some(e.org),
        Some(json!({ "caption": "Checked" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "managers edit any upload");

    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/uploads/{id}"),
        Some(&e.other_cleaner),
        Some(e.org),
        Some(json!({ "caption": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, deleted) = send(
        &e.app,
        Method::DELETE,
        &format!("/uploads/{id}"),
        Some(&e.cleaner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deleted, json!({ "id": id, "url": url }));
    let (_, list) = send(
        &e.app,
        Method::GET,
        &format!("/uploads?entityType=cleaning_task&entityId={}", e.task),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    assert_eq!(list["data"], json!([]));

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM app.audit_log WHERE entity_type = 'upload' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        vec![
            "upload.create",
            "upload.update",
            "upload.update",
            "upload.delete"
        ]
    );
}

#[sqlx::test]
async fn cleaners_cannot_edit_someone_elses_upload_on_their_own_task(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, created) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "cleaning_task",
            e.task,
            "owner.jpg",
            "image/jpeg",
            10,
        ),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let (status, _) = send(
        &e.app,
        Method::PATCH,
        &format!("/uploads/{id}"),
        Some(&e.cleaner),
        Some(e.org),
        Some(json!({ "caption": "mine now" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "visible, but not theirs to change"
    );
}

#[sqlx::test]
async fn the_url_must_be_the_blob_the_pathname_names(pool: PgPool) {
    let e = env(pool).await;
    let base = "https://abc123xyz.public.blob.vercel-storage.com";
    let other_org = Uuid::new_v4();
    let own_path = format!("org/{}/property/{}/a.jpg", e.org, e.property);

    let cases = [
        (
            "another org's blob under this pathname",
            format!("{base}/org/{other_org}/property/{}/cover.jpg", e.property),
        ),
        (
            "same org, different file name",
            format!("{base}/org/{}/property/{}/b.jpg", e.org, e.property),
        ),
        ("a query string", format!("{base}/{own_path}?download=1")),
        ("a fragment", format!("{base}/{own_path}#x")),
    ];
    for (what, url) in cases {
        let mut payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
        payload["url"] = json!(url);
        let (status, body) = upload(&e, &e.owner, payload).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {body}");
        assert!(
            body["error"]["details"]["fields"]["url"].is_string(),
            "{what}: the url field is named"
        );
    }

    // The exact URL the store returned for this pathname is accepted.
    let payload = payload_for(e.org, "property", e.property, "a.jpg", "image/jpeg", 100);
    let (status, body) = upload(&e, &e.owner, payload).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

async fn patch_upload(e: &Env, token: &str, id: &str, patch: Value) -> (StatusCode, Value) {
    send(
        &e.app,
        Method::PATCH,
        &format!("/uploads/{id}"),
        Some(token),
        Some(e.org),
        Some(patch),
    )
    .await
}

#[sqlx::test]
async fn public_visibility_and_order_belong_to_property_photos_only(pool: PgPool) {
    let e = env(pool.clone()).await;
    let (_, photo) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "garden.jpg",
            "image/jpeg",
            120_000,
        ),
    )
    .await;
    let photo_id = photo["id"].as_str().unwrap().to_owned();
    assert_eq!(photo["isPublic"], false, "new uploads start private");
    assert_eq!(photo["position"], 0);

    let (status, patched) = patch_upload(
        &e,
        &e.owner,
        &photo_id,
        json!({ "isPublic": true, "position": 2 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["isPublic"], true);
    assert_eq!(patched["position"], 2);

    let audits: Vec<(String, Value)> = sqlx::query_as(
        "SELECT action, changes FROM app.audit_log WHERE entity_id = $1 AND action = 'upload.update'",
    )
    .bind(photo_id.parse::<Uuid>().unwrap())
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 1, "one audited write");
    assert_eq!(audits[0].1["after"]["isPublic"], true);
    assert_eq!(audits[0].1["before"]["isPublic"], false);
    assert_eq!(audits[0].1["after"]["position"], 2);

    let (_, pdf) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "wifi-card.pdf",
            "application/pdf",
            120_000,
        ),
    )
    .await;
    let (status, body) = patch_upload(
        &e,
        &e.owner,
        pdf["id"].as_str().unwrap(),
        json!({ "isPublic": true }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "not_public_eligible");

    let (_, task_photo) = upload(
        &e,
        &e.cleaner,
        payload_for(
            e.org,
            "cleaning_task",
            e.task,
            "after.jpg",
            "image/jpeg",
            120_000,
        ),
    )
    .await;
    let (status, body) = patch_upload(
        &e,
        &e.cleaner,
        task_photo["id"].as_str().unwrap(),
        json!({ "isPublic": true }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "not_public_eligible");
}

#[sqlx::test]
async fn property_uploads_list_public_photos_first_in_position_order(pool: PgPool) {
    let e = env(pool).await;
    let mut ids = Vec::new();
    for (name, position) in [("first.jpg", 2), ("second.jpg", 0), ("third.jpg", 1)] {
        let (_, created) = upload(
            &e,
            &e.owner,
            payload_for(e.org, "property", e.property, name, "image/jpeg", 120_000),
        )
        .await;
        let id = created["id"].as_str().unwrap().to_owned();
        let (status, _) = patch_upload(
            &e,
            &e.owner,
            &id,
            json!({ "isPublic": true, "position": position }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        ids.push(id);
    }
    // A private photo stays in the gallery but after the public ones.
    let (_, private) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "private.jpg",
            "image/jpeg",
            120_000,
        ),
    )
    .await;

    let (_, list) = send(
        &e.app,
        Method::GET,
        &format!("/uploads?entityType=property&entityId={}", e.property),
        Some(&e.owner),
        Some(e.org),
        None,
    )
    .await;
    let data = list["data"].as_array().unwrap();
    assert_eq!(data.len(), 4);
    assert_eq!(data[0]["id"], ids[1], "position 0");
    assert_eq!(data[1]["id"], ids[2], "position 1");
    assert_eq!(data[2]["id"], ids[0], "position 2");
    assert_eq!(data[3]["id"], private["id"], "private last");
    assert_eq!(data[0]["isPublic"], true);
    assert_eq!(data[3]["isPublic"], false);
}

#[sqlx::test]
async fn photo_order_is_bounded_and_caption_edits_still_work(pool: PgPool) {
    let e = env(pool).await;
    let (_, photo) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "garden.jpg",
            "image/jpeg",
            120_000,
        ),
    )
    .await;
    let id = photo["id"].as_str().unwrap().to_owned();

    let (status, body) = patch_upload(&e, &e.owner, &id, json!({ "position": 1000 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["error"]["details"]["fields"]["position"].is_string());

    let (status, patched) =
        patch_upload(&e, &e.owner, &id, json!({ "caption": "  The garden  " })).await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["caption"], "The garden");
    assert_eq!(patched["isPublic"], false, "omitted keys are unchanged");
}

#[sqlx::test]
async fn a_property_takes_at_most_ten_photos(pool: PgPool) {
    let e = env(pool).await;
    for index in 0..10 {
        let (status, body) = upload(
            &e,
            &e.owner,
            payload_for(
                e.org,
                "property",
                e.property,
                &format!("photo-{index}.jpg"),
                "image/jpeg",
                100,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }

    let (status, body) = upload(
        &e,
        &e.owner,
        payload_for(
            e.org,
            "property",
            e.property,
            "one-too-many.jpg",
            "image/jpeg",
            100,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "photo_limit");
}
