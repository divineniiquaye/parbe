// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Env {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner: String,
    support: String,
    support_user: Uuid,
    cleaner_member: Uuid,
    property: Uuid,
    listing: Uuid,
    block: Uuid,
    departing: Uuid,
    confirmed: Uuid,
    website_paid: Uuid,
    website_request: Uuid,
    website_decline: Uuid,
    cleaning_task: Uuid,
    contact: Uuid,
    own_ticket: Uuid,
    staff_ticket: Uuid,
    upload: Uuid,
    other_org: Uuid,
    other_property: Uuid,
    other_reservation: Uuid,
    other_ticket: Uuid,
    other_contact: Uuid,
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_stay(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    listing: Uuid,
    guest_name: &str,
    status: &str,
    source: &str,
    check_in: &str,
    check_out: &str,
    booking_ref: Option<&str>,
    hold: bool,
    payment: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, guest_name, status, check_in, check_out,
            source, booking_ref, hold_expires_at, payment_status)
         VALUES ($1, $2, $3, $4, $5::app.reservation_status, $6::date, $7::date,
                 $8::app.calendar_source, $9,
                 CASE WHEN $10 THEN now() + interval '1 hour' END,
                 $11::app.payment_status)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(guest_name)
    .bind(status)
    .bind(check_in)
    .bind(check_out)
    .bind(source)
    .bind(booking_ref)
    .bind(hold)
    .bind(payment)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn env(pool: PgPool) -> Env {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "s-owner", "owner@support.test", "Owen Owner").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    let manager = insert_user(&pool, "s-manager", "manager@support.test", "Mina Manager").await;
    add_member(&pool, org, manager, "manager").await;
    let support = insert_user(&pool, "s-support", "support@support.test", "Sara Support").await;
    add_member(&pool, org, support, "support").await;
    let cleaner = insert_user(&pool, "s-cleaner", "cleaner@support.test", "Kofi Cleaner").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let cleaner_member: Uuid =
        sqlx::query_scalar("SELECT id FROM app.members WHERE org_id = $1 AND user_id = $2")
            .bind(org)
            .bind(cleaner)
            .fetch_one(&pool)
            .await
            .unwrap();

    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, wifi_password, door_code)
         VALUES ($1, 'Osu Garden Flat', 'sandy-toes-42', '4821') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, ical_export_token, ical_import_url,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Osu on Ebaar', 'GHS', $3, 'https://ical.example/osu.ics', 45000)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("e".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();

    let block: Uuid = sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, '2026-12-20', '2026-12-22', 'Owner stay') RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .fetch_one(&pool)
    .await
    .unwrap();

    let departing = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Past Guest",
        "checked_in",
        "manual",
        "2026-11-28",
        "2026-12-01",
        None,
        false,
        "not_required",
    )
    .await;
    let confirmed = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Jordan Lee",
        "confirmed",
        "manual",
        "2026-12-01",
        "2026-12-04",
        None,
        false,
        "not_required",
    )
    .await;
    let website_paid = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Paid Guest",
        "confirmed",
        "website",
        "2026-12-05",
        "2026-12-07",
        Some("EB-AAAAAA"),
        false,
        "paid",
    )
    .await;
    let website_request = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Request Guest",
        "tentative",
        "website",
        "2026-12-10",
        "2026-12-12",
        Some("EB-BBBBBB"),
        true,
        "pending",
    )
    .await;
    let website_decline = insert_stay(
        &pool,
        org,
        property,
        listing,
        "Other Guest",
        "tentative",
        "website",
        "2026-12-15",
        "2026-12-17",
        Some("EB-CCCCCC"),
        true,
        "pending",
    )
    .await;

    let cleaning_task: Uuid = sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks
           (org_id, property_id, kind, status, scheduled_for, assignee_user_id)
         VALUES ($1, $2, 'adhoc', 'scheduled', '2026-12-01', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(cleaner)
    .fetch_one(&pool)
    .await
    .unwrap();

    let contact: Uuid = sqlx::query_scalar(
        "INSERT INTO app.contact_messages (org_id, name, email, subject, message)
         VALUES ($1, 'Ama Guest', 'ama@example.com', 'December stay', 'Is the flat free in December?')
         RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();

    let own_ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         VALUES ($1, $2, 'Door keypad beeps', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(support)
    .fetch_one(&pool)
    .await
    .unwrap();
    let staff_ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         VALUES ($1, $2, 'Pool filter is noisy', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(manager)
    .fetch_one(&pool)
    .await
    .unwrap();

    let upload: Uuid = sqlx::query_scalar(
        "INSERT INTO app.uploads
           (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes, uploaded_by)
         VALUES ($1, 'property', $2, 'image',
                 'https://store.public.blob.vercel-storage.com/org/osu/living.jpg',
                 $3, 'image/jpeg', 1024, $4)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(format!("org/{org}/property/{property}/living.jpg"))
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();

    // Another org's rows: never visible through the storefront header.
    let outsider = insert_user(&pool, "s-outsider", "outsider@elsewhere.test", "Esi").await;
    let other_org = insert_other_org(&pool, outsider, "Elsewhere").await;
    add_member(&pool, other_org, support, "support").await;
    let other_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Elsewhere Villa') RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Elsewhere on Ebaar', 'GHS', $3) RETURNING id",
    )
    .bind(other_org)
    .bind(other_property)
    .bind("f".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_reservation = insert_stay(
        &pool,
        other_org,
        other_property,
        other_listing,
        "Foreign Guest",
        "confirmed",
        "manual",
        "2026-12-01",
        "2026-12-03",
        None,
        false,
        "not_required",
    )
    .await;
    let other_ticket: Uuid = sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, reported_by)
         VALUES ($1, $2, 'Foreign ticket', $3) RETURNING id",
    )
    .bind(other_org)
    .bind(other_property)
    .bind(outsider)
    .fetch_one(&pool)
    .await
    .unwrap();
    let other_contact: Uuid = sqlx::query_scalar(
        "INSERT INTO app.contact_messages (org_id, name, email, subject, message)
         VALUES ($1, 'Esi', 'esi@elsewhere.test', 'Foreign', 'A message from another org entirely')
         RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&pool)
    .await
    .unwrap();

    Env {
        app: app(state_with_db(pool.clone(), &keys)),
        owner: token_for(&keys, "s-owner", "owner@support.test", "Owen Owner"),
        support: token_for(&keys, "s-support", "support@support.test", "Sara Support"),
        pool,
        org,
        support_user: support,
        cleaner_member,
        property,
        listing,
        block,
        departing,
        confirmed,
        website_paid,
        website_request,
        website_decline,
        cleaning_task,
        contact,
        own_ticket,
        staff_ticket,
        upload,
        other_org,
        other_property,
        other_reservation,
        other_ticket,
        other_contact,
    }
}

#[sqlx::test]
async fn support_is_forbidden_on_every_write_and_staff_only_route(pool: PgPool) {
    let f = env(pool).await;
    let item = Uuid::new_v4();
    let website = json!({
        "slug": "osu-garden-flat",
        "published": true,
        "title": "Osu Garden Flat",
        "summary": "A calm flat in Osu.",
        "description": "Two bedrooms, a garden and a kitchen.",
        "neighbourhood": "Osu",
        "minNights": 1,
        "maxNights": 30
    });
    let upload = json!({
        "entityType": "property",
        "entityId": f.property,
        "url": "https://store.public.blob.vercel-storage.com/org/osu/kitchen.jpg",
        "pathname": format!("org/{}/property/{}/kitchen.jpg", f.org, f.property),
        "contentType": "image/jpeg",
        "sizeBytes": 2048
    });

    let cases: Vec<(&str, Method, String, Option<Value>)> = vec![
        (
            "create a reservation",
            Method::POST,
            "/reservations".into(),
            Some(json!({
                "listingId": f.listing, "guestName": "Nope", "checkIn": "2027-01-01", "checkOut": "2027-01-03"
            })),
        ),
        (
            "edit a reservation",
            Method::PATCH,
            format!("/reservations/{}", f.confirmed),
            Some(json!({ "guestName": "Nope" })),
        ),
        (
            "cancel a reservation",
            Method::POST,
            format!("/reservations/{}/cancel", f.confirmed),
            None,
        ),
        (
            "create a block",
            Method::POST,
            "/blocks".into(),
            Some(json!({
                "listingId": f.listing, "startsOn": "2027-02-01", "endsOn": "2027-02-02", "reason": "Nope"
            })),
        ),
        (
            "delete a block",
            Method::DELETE,
            format!("/blocks/{}", f.block),
            None,
        ),
        (
            "list cleaning tasks",
            Method::GET,
            "/cleaning-tasks".into(),
            None,
        ),
        (
            "read a cleaning task",
            Method::GET,
            format!("/cleaning-tasks/{}", f.cleaning_task),
            None,
        ),
        (
            "create a cleaning task",
            Method::POST,
            "/cleaning-tasks".into(),
            Some(json!({
                "propertyId": f.property, "scheduledFor": "2027-03-01"
            })),
        ),
        (
            "edit a cleaning task",
            Method::PATCH,
            format!("/cleaning-tasks/{}", f.cleaning_task),
            Some(json!({ "notes": "Nope" })),
        ),
        (
            "set a cleaning status",
            Method::POST,
            format!("/cleaning-tasks/{}/status", f.cleaning_task),
            Some(json!({ "status": "in_progress" })),
        ),
        (
            "tick a cleaning item",
            Method::PATCH,
            format!("/cleaning-tasks/{}/items/{item}", f.cleaning_task),
            Some(json!({ "done": true })),
        ),
        (
            "create a property",
            Method::POST,
            "/properties".into(),
            Some(json!({ "name": "Nope" })),
        ),
        (
            "edit a property",
            Method::PATCH,
            format!("/properties/{}", f.property),
            Some(json!({ "name": "Nope" })),
        ),
        (
            "archive a property",
            Method::DELETE,
            format!("/properties/{}", f.property),
            None,
        ),
        (
            "replace a checklist",
            Method::PUT,
            format!("/properties/{}/checklist", f.property),
            Some(json!({ "items": [] })),
        ),
        (
            "write the website",
            Method::PUT,
            format!("/properties/{}/website", f.property),
            Some(website),
        ),
        (
            "create a listing",
            Method::POST,
            "/listings".into(),
            Some(json!({
                "propertyId": f.property, "channel": "direct", "title": "Nope", "nightlyPriceMinor": 1000
            })),
        ),
        (
            "edit a listing",
            Method::PATCH,
            format!("/listings/{}", f.listing),
            Some(json!({ "title": "Nope" })),
        ),
        (
            "delete a listing",
            Method::DELETE,
            format!("/listings/{}", f.listing),
            None,
        ),
        (
            "rotate a listing token",
            Method::POST,
            format!("/listings/{}/ical/rotate-token", f.listing),
            None,
        ),
        (
            "sync a listing iCal",
            Method::POST,
            format!("/listings/{}/ical/sync", f.listing),
            None,
        ),
        (
            "upload a file",
            Method::POST,
            "/uploads".into(),
            Some(upload),
        ),
        (
            "edit an upload",
            Method::PATCH,
            format!("/uploads/{}", f.upload),
            Some(json!({ "caption": "Nope" })),
        ),
        (
            "delete an upload",
            Method::DELETE,
            format!("/uploads/{}", f.upload),
            None,
        ),
        ("list members", Method::GET, "/org/members".into(), None),
        (
            "list invitations",
            Method::GET,
            "/org/invitations".into(),
            None,
        ),
        (
            "invite someone",
            Method::POST,
            "/org/invitations".into(),
            Some(json!({
                "email": "new@example.com", "role": "cleaner"
            })),
        ),
        (
            "change a role",
            Method::PATCH,
            format!("/org/members/{}", f.cleaner_member),
            Some(json!({ "role": "support" })),
        ),
        (
            "remove a member",
            Method::DELETE,
            format!("/org/members/{}", f.cleaner_member),
            None,
        ),
        (
            "edit the org",
            Method::PATCH,
            "/org".into(),
            Some(json!({ "name": "Nope" })),
        ),
        ("read the audit log", Method::GET, "/audit".into(), None),
        (
            "read integrations",
            Method::GET,
            "/integrations".into(),
            None,
        ),
        (
            "write an integration",
            Method::PUT,
            "/integrations/plunk".into(),
            Some(json!({})),
        ),
        (
            "disable an integration",
            Method::DELETE,
            "/integrations/plunk".into(),
            None,
        ),
        (
            "test an integration",
            Method::POST,
            "/integrations/plunk/test".into(),
            Some(json!({})),
        ),
        (
            "read the notification log",
            Method::GET,
            "/notifications/log".into(),
            None,
        ),
    ];

    for (what, method, path, body) in cases {
        let (status, body) = send(
            &f.app,
            method.clone(),
            &path,
            Some(&f.support),
            Some(f.org),
            body,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{what} ({method} {path}) must be 403, got {body}"
        );
        assert_eq!(body["error"]["code"], "FORBIDDEN", "{what}");
    }

    // The refusals wrote nothing: no cleaner became support, the org kept its name and no
    // membership or invitation was created.
    let roles: Vec<String> =
        sqlx::query_scalar("SELECT role::text FROM app.members WHERE org_id = $1 ORDER BY role")
            .bind(f.org)
            .fetch_all(&f.pool)
            .await
            .unwrap();
    assert_eq!(roles, vec!["cleaner", "manager", "owner", "support"]);
    let name: String = sqlx::query_scalar("SELECT name FROM app.organizations WHERE id = $1")
        .bind(f.org)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(name, "Ebaar Homes");
    let invitations: i64 = sqlx::query_scalar("SELECT count(*) FROM app.invitations")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(invitations, 0);
}

#[sqlx::test]
async fn support_reads_reservations_and_runs_a_stay(pool: PgPool) {
    let f = env(pool).await;

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/reservations",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let ids: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["id"].as_str())
        .collect();
    assert!(ids.contains(&f.confirmed.to_string().as_str()));

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/reservations/{}", f.confirmed),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["guestName"], "Jordan Lee");

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/confirm", f.website_request),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "confirmed");

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/decline", f.website_decline),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "reason": "The dates are already taken." })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "cancelled");
    assert_eq!(body["cancelReason"], "The dates are already taken.");

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/check-in", f.website_paid),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "checked_in");
    assert!(body["checkedInAt"].is_string());

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/reservations/{}/check-out", f.confirmed),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reservation"]["status"], "checked_out");
    assert_eq!(body["cleaningTask"]["scheduledFor"], "2026-12-04");

    // The support member's writes are audited like anyone's.
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM app.audit_log WHERE org_id = $1 AND action LIKE 'reservation.%'
          ORDER BY id",
    )
    .bind(f.org)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    for action in [
        "reservation.confirm",
        "reservation.decline",
        "reservation.check_in",
        "reservation.check_out",
    ] {
        assert!(actions.contains(&action.to_owned()), "{actions:?}");
    }
}

#[sqlx::test]
async fn support_reads_availability_timeline_and_blocks(pool: PgPool) {
    let f = env(pool).await;

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!(
            "/availability?propertyId={}&from=2026-12-01&to=2026-12-08",
            f.property
        ),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["propertyId"], f.property.to_string());
    assert_eq!(body["days"].as_array().unwrap().len(), 7);
    assert_eq!(
        body["days"][0]["state"], "booked",
        "the confirmed stay covers the first night"
    );
    assert_eq!(body["days"][0]["checkIn"], true);

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!(
            "/availability/timeline?from=2026-12-01&to=2026-12-08&propertyId={}",
            f.property
        ),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["properties"].as_array().unwrap().len(), 1);
    assert_eq!(body["properties"][0]["name"], "Osu Garden Flat");

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/blocks?propertyId={}", f.property),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let blocks = body["data"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["reason"], "Owner stay");
}

#[sqlx::test]
async fn support_reads_properties_and_listings_without_secrets(pool: PgPool) {
    let f = env(pool).await;

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/properties/{}", f.property),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["access"]["visible"], false);
    assert!(body["access"]["wifiPassword"].is_null(), "{body}");
    assert!(body["access"]["doorCode"].is_null(), "{body}");
    assert_eq!(body["name"], "Osu Garden Flat", "the rest is readable");

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/properties",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"][0]["access"]["visible"], false);

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/listings/{}", f.listing),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["icalImportUrl"].is_null(), "{body}");
    assert!(body["icalExportPath"].is_null(), "{body}");
    assert_eq!(body["title"], "Osu on Ebaar");

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/properties/{}/website", f.property),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/uploads?entityType=property&entityId={}", f.property),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["myRole"], "support", "the role serialises as support");
}

#[sqlx::test]
async fn support_triages_contact_messages(pool: PgPool) {
    let f = env(pool).await;

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/contact-messages",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["status"], "new");

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/contact-messages/{}", f.contact),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "status": "read" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "read");
    assert_eq!(body["handledBy"]["name"], "Sara Support");
}

#[sqlx::test]
async fn support_creates_tickets_and_comments_on_its_own_only(pool: PgPool) {
    let f = env(pool).await;

    let (status, created) = send(
        &f.app,
        Method::POST,
        "/maintenance-tickets",
        Some(&f.support),
        Some(f.org),
        Some(json!({
            "propertyId": f.property,
            "title": "Bathroom tap drips",
            "description": "The cold tap in the main bathroom drips all night."
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["reportedBy"]["name"], "Sara Support");
    assert_eq!(created["reportedBy"]["userId"], f.support_user.to_string());
    let id = created["id"].as_str().unwrap();

    let (status, body) = send(
        &f.app,
        Method::GET,
        &format!("/maintenance-tickets/{id}"),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["ticket"]["title"], "Bathroom tap drips");

    let (status, body) = send(
        &f.app,
        Method::POST,
        &format!("/maintenance-tickets/{id}/comments"),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "body": "The plumber comes tomorrow at 9." })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["author"]["name"], "Sara Support");

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/maintenance-tickets/{id}"),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "status": "in_progress" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    // A ticket a manager reported is invisible, and so is its comment thread.
    let (status, _) = send(
        &f.app,
        Method::GET,
        &format!("/maintenance-tickets/{}", f.staff_ticket),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(
        &f.app,
        Method::POST,
        &format!("/maintenance-tickets/{}/comments", f.staff_ticket),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "body": "Nope." })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Assignment is not a way in: support sees only what it reported (data-model.md §10.8).
    sqlx::query("UPDATE app.maintenance_tickets SET assignee_user_id = $2 WHERE id = $1")
        .bind(f.staff_ticket)
        .bind(f.support_user)
        .execute(&f.pool)
        .await
        .unwrap();
    let (status, _) = send(
        &f.app,
        Method::GET,
        &format!("/maintenance-tickets/{}", f.staff_ticket),
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "an assigned ticket someone else reported stays invisible"
    );

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/maintenance-tickets",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let titles: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["title"].as_str())
        .collect();
    assert!(titles.contains(&"Door keypad beeps"), "{titles:?}");
    assert!(titles.contains(&"Bathroom tap drips"), "{titles:?}");
    assert!(
        !titles.contains(&"Pool filter is noisy"),
        "a manager's ticket stays invisible: {titles:?}"
    );
    assert_eq!(titles.len(), 2, "{titles:?}");
}

#[sqlx::test]
async fn support_dashboard_is_limited(pool: PgPool) {
    let f = env(pool).await;

    // The owner sees the same fixture fully, so the support zeros are a restriction, not an empty org.
    let (status, owner) = send(
        &f.app,
        Method::GET,
        "/dashboard?date=2026-12-01",
        Some(&f.owner),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{owner}");
    assert!(owner["occupancy"].is_object(), "{owner}");
    assert_eq!(owner["cleaningsDue"]["count"], 1, "{owner}");
    assert_eq!(owner["openTickets"]["count"], 2, "{owner}");

    let (status, body) = send(
        &f.app,
        Method::GET,
        "/dashboard?date=2026-12-01",
        Some(&f.support),
        Some(f.org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["checkIns"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(
        body["checkIns"][0]["id"],
        f.confirmed.to_string(),
        "the arrival is shown"
    );
    assert_eq!(body["checkOuts"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(body["checkOuts"][0]["id"], f.departing.to_string());
    assert_eq!(body["pendingRequests"]["count"], 2, "{body}");
    assert_eq!(
        body["cleaningsDue"],
        json!({ "count": 0, "items": [] }),
        "{body}"
    );
    assert!(body["occupancy"].is_null(), "{body}");
    assert_eq!(body["openTickets"]["count"], 1, "{body}");
    assert_eq!(
        body["openTickets"]["items"][0]["id"],
        f.own_ticket.to_string(),
        "only the ticket support reported"
    );
}

#[sqlx::test]
async fn support_never_reads_another_org(pool: PgPool) {
    let f = env(pool).await;

    for path in [
        format!("/reservations/{}", f.other_reservation),
        format!("/properties/{}", f.other_property),
        format!("/maintenance-tickets/{}", f.other_ticket),
    ] {
        let (status, body) = send(
            &f.app,
            Method::GET,
            &path,
            Some(&f.support),
            Some(f.org),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path} {body}");
    }

    let (status, body) = send(
        &f.app,
        Method::PATCH,
        &format!("/contact-messages/{}", f.other_contact),
        Some(&f.support),
        Some(f.org),
        Some(json!({ "status": "read" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    // The support membership of the other (non-storefront) org grants nothing: the header is refused.
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/org",
        Some(&f.support),
        Some(f.other_org),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
}

#[sqlx::test]
async fn staff_booking_recipients_include_support(pool: PgPool) {
    let f = env(pool).await;
    for sub in ["s-owner", "s-manager", "s-support", "s-cleaner"] {
        let user: Uuid = sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = $1")
            .bind(sub)
            .fetch_one(&f.pool)
            .await
            .unwrap();
        verify_email(&f.pool, user).await;
    }

    // `booking_requested_staff` and the staff copy of `booking_cancelled` both read this list.
    let recipients = superhost::features::notifications::repo::staff_recipients(&f.pool, f.org)
        .await
        .unwrap();
    assert!(
        recipients.contains(&"support@support.test".to_owned()),
        "{recipients:?}"
    );
    assert!(recipients.contains(&"owner@support.test".to_owned()));
    assert!(recipients.contains(&"manager@support.test".to_owned()));
    assert!(
        !recipients.contains(&"cleaner@support.test".to_owned()),
        "cleaners are not staff recipients: {recipients:?}"
    );
    assert_eq!(recipients.len(), 3);
}
