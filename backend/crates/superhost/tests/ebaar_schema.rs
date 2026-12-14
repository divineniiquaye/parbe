// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::borrow::Cow;

use common::insert_user;
use serde_json::json;
use sqlx::PgPool;
use superhost::enums::{
    CalendarSource, CancelActor, NotificationChannel, NotificationStatus, PaymentStatus, Provider,
    ProviderStatus,
};
use superhost::error::AppError;
use uuid::Uuid;

const UNIQUE_VIOLATION: &str = "23505";
const CHECK_VIOLATION: &str = "23514";
const INVALID_TEXT: &str = "22P02"; // invalid_text_representation: a label the enum does not have

fn mapped(err: sqlx::Error) -> (&'static str, u16) {
    match AppError::from(err) {
        AppError::Api(api) => (api.code, api.status),
        AppError::Internal(detail) => panic!("expected a mapped API error, got internal: {detail}"),
    }
}

fn sqlstate(err: &sqlx::Error) -> Option<String> {
    err.as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.into_owned())
}

struct Org {
    id: Uuid,
    owner: Uuid,
}

async fn org(pool: &PgPool, sub: &str, name: &str, storefront: bool) -> Org {
    let owner = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(name)
    .bind(owner)
    .bind(storefront)
    .fetch_one(pool)
    .await
    .unwrap();
    Org { id, owner }
}

async fn property_with_direct_listing(pool: &PgPool, org: Uuid, name: &str) -> (Uuid, Uuid) {
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id",
    )
    .bind(org)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', $3, 'GHS', $4) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(format!("{name} direct"))
    .bind(Uuid::new_v4().simple().to_string().repeat(2))
    .fetch_one(pool)
    .await
    .unwrap();
    (property, listing)
}

async fn upload(
    pool: &PgPool,
    org: Uuid,
    by: Uuid,
    entity_type: &str,
    entity_id: Uuid,
    kind: &str,
    is_public: bool,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.uploads (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes, uploaded_by, is_public)
         VALUES ($1, $2::app.upload_entity, $3, $4::app.upload_kind, $5, $6, 'image/jpeg', 1024, $7, $8)
         RETURNING id",
    )
    .bind(org)
    .bind(entity_type)
    .bind(entity_id)
    .bind(kind)
    .bind(format!("https://store.public.blob.vercel-storage.com/{}.jpg", Uuid::new_v4()))
    .bind(format!("org/{org}/{entity_type}/{entity_id}/photo.jpg"))
    .bind(by)
    .bind(is_public)
    .fetch_one(pool)
    .await
}

// ---- 0008: storefront -----------------------------------------------------------

#[sqlx::test]
async fn second_storefront_org_is_refused_and_maps_to_conflict(pool: PgPool) {
    org(&pool, "sf-owner-1", "Ebaar Homes", true).await;
    let other_owner = insert_user(&pool, "sf-owner-2", "sf-owner-2@example.com", "Other").await;
    let err = sqlx::query(
        "INSERT INTO app.organizations (name, created_by, is_storefront) VALUES ('Second', $1, true)",
    )
    .bind(other_owner)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
    assert_eq!(mapped(err), ("CONFLICT", 409));
}

#[sqlx::test]
async fn non_storefront_orgs_are_unlimited_and_default_to_false(pool: PgPool) {
    for n in 0..3 {
        let owner = insert_user(
            &pool,
            &format!("plain-{n}"),
            &format!("plain{n}@example.com"),
            "P",
        )
        .await;
        let flag: bool = sqlx::query_scalar(
            "INSERT INTO app.organizations (name, created_by) VALUES ($1, $2) RETURNING is_storefront",
        )
        .bind(format!("Plain {n}"))
        .bind(owner)
        .fetch_one(&pool)
        .await
        .expect("only one storefront is allowed, not one org");
        assert!(!flag, "is_storefront defaults to false");
    }
    org(&pool, "sf-solo", "Ebaar Homes", true).await;
}

#[sqlx::test]
async fn user_mirror_columns_default_to_unverified_and_no_phone(pool: PgPool) {
    insert_user(&pool, "mirror-default", "md@example.com", "MD").await;
    let row: (bool, Option<String>, bool) = sqlx::query_as(
        "SELECT email_verified, phone, phone_verified FROM app.users WHERE auth_user_id = 'mirror-default'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row, (false, None, false));
}

#[sqlx::test]
async fn publish_without_slug_is_refused_and_maps_to_validation(pool: PgPool) {
    let o = org(&pool, "pub-owner", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Dune House").await;
    let err = sqlx::query("UPDATE app.properties SET published_at = now() WHERE id = $1")
        .bind(property)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
    assert_eq!(mapped(err), ("VALIDATION_ERROR", 400));
}

#[sqlx::test]
async fn publish_with_a_slug_is_allowed(pool: PgPool) {
    let o = org(&pool, "pub-ok", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Dune House").await;
    sqlx::query(
        "UPDATE app.properties SET slug = 'dune-house', published_at = now() WHERE id = $1",
    )
    .bind(property)
    .execute(&pool)
    .await
    .expect("a published property with a slug is valid");
}

#[sqlx::test]
async fn property_slug_format_and_length_are_enforced(pool: PgPool) {
    let o = org(&pool, "slug-owner", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Slugs").await;
    for bad in ["Dune House", "ab", "-dune", "dune--house", "dune_house"] {
        let err = sqlx::query("UPDATE app.properties SET slug = $2 WHERE id = $1")
            .bind(property)
            .bind(bad)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(
            sqlstate(&err).as_deref(),
            Some(CHECK_VIOLATION),
            "slug {bad:?}"
        );
    }
}

#[sqlx::test]
async fn slug_is_unique_within_an_org_only(pool: PgPool) {
    let a = org(&pool, "slug-a", "Ebaar Homes", true).await;
    let (first, _) = property_with_direct_listing(&pool, a.id, "First").await;
    let (second, _) = property_with_direct_listing(&pool, a.id, "Second").await;
    sqlx::query("UPDATE app.properties SET slug = 'harbor-loft' WHERE id = $1")
        .bind(first)
        .execute(&pool)
        .await
        .unwrap();
    let err = sqlx::query("UPDATE app.properties SET slug = 'harbor-loft' WHERE id = $1")
        .bind(second)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
    assert_eq!(mapped(err), ("CONFLICT", 409));

    let b = org(&pool, "slug-b", "Other Org", false).await;
    let (elsewhere, _) = property_with_direct_listing(&pool, b.id, "Elsewhere").await;
    sqlx::query("UPDATE app.properties SET slug = 'harbor-loft' WHERE id = $1")
        .bind(elsewhere)
        .execute(&pool)
        .await
        .expect("the slug index is (org_id, slug)");
}

#[sqlx::test]
async fn min_nights_must_not_exceed_max_nights(pool: PgPool) {
    let o = org(&pool, "nights-owner", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Nights").await;
    let err = sqlx::query("UPDATE app.properties SET min_nights = 5, max_nights = 3 WHERE id = $1")
        .bind(property)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
}

#[sqlx::test]
async fn public_document_upload_is_refused_and_maps_to_validation(pool: PgPool) {
    let o = org(&pool, "up-doc", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Docs").await;
    let err = upload(&pool, o.id, o.owner, "property", property, "document", true)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
    assert_eq!(mapped(err), ("VALIDATION_ERROR", 400));
}

#[sqlx::test]
async fn public_photo_of_a_listing_is_refused(pool: PgPool) {
    let o = org(&pool, "up-listing", "Ebaar Homes", true).await;
    let (_, listing) = property_with_direct_listing(&pool, o.id, "Listing photo").await;
    let err = upload(&pool, o.id, o.owner, "listing", listing, "image", true)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
}

#[sqlx::test]
async fn public_property_image_and_private_document_are_allowed(pool: PgPool) {
    let o = org(&pool, "up-ok", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Photos").await;
    upload(&pool, o.id, o.owner, "property", property, "image", true)
        .await
        .expect("a public property photo is valid");
    upload(
        &pool, o.id, o.owner, "property", property, "document", false,
    )
    .await
    .expect("a private document is valid");
}

#[sqlx::test]
async fn upload_position_is_non_negative_and_defaults_to_zero(pool: PgPool) {
    let o = org(&pool, "up-pos", "Ebaar Homes", true).await;
    let (property, _) = property_with_direct_listing(&pool, o.id, "Order").await;
    let id = upload(&pool, o.id, o.owner, "property", property, "image", true)
        .await
        .unwrap();
    let position: i32 = sqlx::query_scalar("SELECT position FROM app.uploads WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(position, 0);
    let err = sqlx::query("UPDATE app.uploads SET position = -1 WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
}

// ---- 0008: website bookings on reservations -------------------------------------

const STAY_START: &str = "2027-01-10";
const STAY_END: &str = "2027-01-13";

async fn website_row(
    pool: &PgPool,
    org: Uuid,
    (property, listing): (Uuid, Uuid),
    stay: (&str, &str),
    booking_ref: Option<&str>,
    status: &str,
    hold_expires_at: Option<&str>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, check_in, check_out, booking_ref, hold_expires_at)
         VALUES ($1, $2, $3, 'website', $4::app.reservation_status, 'Ama Mensah', $5::date, $6::date, $7,
                 $8::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .bind(status)
    .bind(stay.0)
    .bind(stay.1)
    .bind(booking_ref)
    .bind(hold_expires_at)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn website_booking_without_a_booking_ref_is_refused(pool: PgPool) {
    let o = org(&pool, "wb-noref", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Booked").await;
    let err = website_row(
        &pool,
        o.id,
        (property, listing),
        (STAY_START, STAY_END),
        None,
        "confirmed",
        None,
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
}

#[sqlx::test]
async fn booking_ref_must_be_crockford_base32_with_the_eb_prefix(pool: PgPool) {
    let o = org(&pool, "wb-ref", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Refs").await;
    // Crockford base32 drops I, L, O and U; lower case and wrong lengths are refused too.
    for bad in [
        "EB-IO0000",
        "EB-0L0000",
        "EB-0U0000",
        "eb-7kq2mn",
        "EB-7KQ2M",
        "XX-7KQ2MN",
    ] {
        let err = website_row(
            &pool,
            o.id,
            (property, listing),
            (STAY_START, STAY_END),
            Some(bad),
            "confirmed",
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(
            sqlstate(&err).as_deref(),
            Some(CHECK_VIOLATION),
            "ref {bad:?}"
        );
    }
}

#[sqlx::test]
async fn valid_website_booking_is_stored_with_defaults(pool: PgPool) {
    let o = org(&pool, "wb-ok", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Good").await;
    let id = website_row(
        &pool,
        o.id,
        (property, listing),
        (STAY_START, STAY_END),
        Some("EB-7KQ2MN"),
        "confirmed",
        None,
    )
    .await
    .expect("a website booking with a valid ref");
    let (payment, cancel_reason, cancelled_by): (String, String, Option<String>) = sqlx::query_as(
        "SELECT payment_status::text, cancel_reason, cancelled_by::text FROM app.reservations WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(payment, "not_required");
    assert_eq!(cancel_reason, "");
    assert_eq!(cancelled_by, None);
}

#[sqlx::test]
async fn booking_ref_is_globally_unique(pool: PgPool) {
    let o = org(&pool, "wb-dupe", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Dupes").await;
    website_row(
        &pool,
        o.id,
        (property, listing),
        (STAY_START, STAY_END),
        Some("EB-7KQ2MN"),
        "confirmed",
        None,
    )
    .await
    .unwrap();
    let err = website_row(
        &pool,
        o.id,
        (property, listing),
        ("2027-02-01", "2027-02-03"),
        Some("EB-7KQ2MN"),
        "confirmed",
        None,
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
    assert_eq!(mapped(err), ("CONFLICT", 409));
}

#[sqlx::test]
async fn hold_expiry_is_only_allowed_on_tentative_or_cancelled_rows(pool: PgPool) {
    let o = org(&pool, "wb-hold", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Holds").await;
    let err = website_row(
        &pool,
        o.id,
        (property, listing),
        (STAY_START, STAY_END),
        Some("EB-7KQ2MN"),
        "confirmed",
        Some("2027-01-01T10:00:00Z"),
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));

    website_row(
        &pool,
        o.id,
        (property, listing),
        ("2027-03-01", "2027-03-03"),
        Some("EB-7KQ2MP"),
        "tentative",
        Some("2027-01-01T10:00:00Z"),
    )
    .await
    .expect("a tentative hold may carry an expiry");
}

#[sqlx::test]
async fn idempotency_key_is_unique_per_guest_not_per_org(pool: PgPool) {
    let o = org(&pool, "wb-idem", "Ebaar Homes", true).await;
    let (property, listing) = property_with_direct_listing(&pool, o.id, "Idem").await;
    let guest_a = insert_user(&pool, "guest-a", "guest-a@example.com", "Guest A").await;
    let guest_b = insert_user(&pool, "guest-b", "guest-b@example.com", "Guest B").await;
    let key = Uuid::new_v4();
    let insert = |guest: Uuid,
                  check_in: &'static str,
                  check_out: &'static str,
                  booking: &'static str| {
        sqlx::query(
            "INSERT INTO app.reservations
               (org_id, property_id, listing_id, source, guest_name, check_in, check_out, booking_ref, guest_user_id, idempotency_key)
             VALUES ($1, $2, $3, 'website', 'G', $4::date, $5::date, $6, $7, $8)",
        )
        .bind(o.id)
        .bind(property)
        .bind(listing)
        .bind(check_in)
        .bind(check_out)
        .bind(booking)
        .bind(guest)
        .bind(key)
        .execute(&pool)
    };
    insert(guest_a, "2027-04-01", "2027-04-02", "EB-7KQ2N2")
        .await
        .unwrap();
    let err = insert(guest_a, "2027-05-01", "2027-05-02", "EB-7KQ2N3")
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
    insert(guest_b, "2027-06-01", "2027-06-02", "EB-7KQ2N4")
        .await
        .expect("the same key from another guest is a different request");
}

// ---- 0009: notifications --------------------------------------------------------

#[sqlx::test]
async fn provider_settings_are_unique_per_org_and_provider(pool: PgPool) {
    let o = org(&pool, "ps-owner", "Ebaar Homes", true).await;
    sqlx::query("INSERT INTO app.provider_settings (org_id, provider) VALUES ($1, 'plunk')")
        .bind(o.id)
        .execute(&pool)
        .await
        .unwrap();
    let err =
        sqlx::query("INSERT INTO app.provider_settings (org_id, provider) VALUES ($1, 'plunk')")
            .bind(o.id)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
    sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider) VALUES ($1, 'appstract_sms')",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .expect("one row per provider per org");
}

#[sqlx::test]
async fn active_provider_needs_a_stored_secret(pool: PgPool) {
    let o = org(&pool, "ps-active", "Ebaar Homes", true).await;
    let err = sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider, status) VALUES ($1, 'plunk', 'active')",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(CHECK_VIOLATION));
    assert_eq!(mapped(err), ("VALIDATION_ERROR", 400));
}

#[sqlx::test]
async fn secret_nonce_must_be_twelve_bytes_and_paired_with_ciphertext(pool: PgPool) {
    let o = org(&pool, "ps-nonce", "Ebaar Homes", true).await;
    let short = sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider, secret_ciphertext, secret_nonce)
         VALUES ($1, 'plunk', '\\x01'::bytea, '\\x0102'::bytea)",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&short).as_deref(), Some(CHECK_VIOLATION));

    let unpaired = sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider, secret_nonce)
         VALUES ($1, 'appstract_sms', '\\x000000000000000000000000'::bytea)",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&unpaired).as_deref(), Some(CHECK_VIOLATION));

    sqlx::query(
        "INSERT INTO app.provider_settings (org_id, provider, status, secret_ciphertext, secret_nonce, secret_last4)
         VALUES ($1, 'plunk', 'active', '\\x0102'::bytea, '\\x000000000000000000000000'::bytea, '{\"apiKey\":\"9f2c\"}')",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .expect("an active provider with a 12-byte nonce and ciphertext is valid");
}

#[sqlx::test]
async fn notification_log_refuses_unknown_providers_and_stores_the_masked_recipient(pool: PgPool) {
    let o = org(&pool, "nl-owner", "Ebaar Homes", true).await;
    let bad = sqlx::query(
        "INSERT INTO app.notification_log (org_id, channel, provider, template, recipient_masked, recipient_hash, status)
         VALUES ($1, 'email', 'sendgrid', 'booking_confirmed', 'a***@example.com', 'h', 'sent')",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&bad).as_deref(), Some(CHECK_VIOLATION));

    sqlx::query(
        "INSERT INTO app.notification_log (org_id, channel, provider, template, recipient_masked, recipient_hash, status, test)
         VALUES ($1, 'sms', 'appstract_sms', 'otp', '+233*****456', 'h2', 'logged', true)",
    )
    .bind(o.id)
    .execute(&pool)
    .await
    .expect("a logged SMS for a test send is valid");
}

// ---- 0007: enums ----------------------------------------------------------------

#[sqlx::test]
async fn enum_labels_match_the_contract(pool: PgPool) {
    // Literal SQL per type (sqlx 0.9 takes static query strings), labels in enum order.
    let cases: [(&str, &str); 7] = [
        (
            "SELECT enum_range(NULL::app.calendar_source)::text",
            "{manual,ical,website}",
        ),
        (
            "SELECT enum_range(NULL::app.payment_status)::text",
            "{not_required,pending,paid,refunded,awaiting_payment}",
        ),
        (
            "SELECT enum_range(NULL::app.cancel_actor)::text",
            "{guest,staff,system}",
        ),
        (
            "SELECT enum_range(NULL::app.provider)::text",
            "{plunk,appstract_sms,paystack,onesignal}",
        ),
        (
            "SELECT enum_range(NULL::app.provider_status)::text",
            "{active,disabled,error}",
        ),
        (
            "SELECT enum_range(NULL::app.notification_channel)::text",
            "{email,sms,push}",
        ),
        (
            "SELECT enum_range(NULL::app.notification_status)::text",
            "{queued,sent,failed,logged,skipped,delivered,undelivered,expired,bounced,suppressed}",
        ),
    ];
    for (sql, expected) in cases {
        let labels: String = sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap();
        assert_eq!(labels, expected, "{sql}");
    }
}

#[sqlx::test]
async fn unknown_enum_label_is_refused_by_postgres(pool: PgPool) {
    let err = sqlx::query("SELECT 'bogus'::app.provider")
        .fetch_one(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(INVALID_TEXT));
}

#[sqlx::test]
async fn ebaar_rust_enums_round_trip_through_postgres(pool: PgPool) {
    for v in [
        CalendarSource::Manual,
        CalendarSource::Ical,
        CalendarSource::Website,
    ] {
        let back: CalendarSource = sqlx::query_scalar("SELECT $1::app.calendar_source")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [
        PaymentStatus::NotRequired,
        PaymentStatus::AwaitingPayment,
        PaymentStatus::Pending,
        PaymentStatus::Paid,
        PaymentStatus::Refunded,
    ] {
        let back: PaymentStatus = sqlx::query_scalar("SELECT $1::app.payment_status")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [CancelActor::Guest, CancelActor::Staff, CancelActor::System] {
        let back: CancelActor = sqlx::query_scalar("SELECT $1::app.cancel_actor")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [Provider::Plunk, Provider::AppstractSms, Provider::Paystack] {
        let back: Provider = sqlx::query_scalar("SELECT $1::app.provider")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [
        ProviderStatus::Active,
        ProviderStatus::Disabled,
        ProviderStatus::Error,
    ] {
        let back: ProviderStatus = sqlx::query_scalar("SELECT $1::app.provider_status")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [NotificationChannel::Email, NotificationChannel::Sms] {
        let back: NotificationChannel = sqlx::query_scalar("SELECT $1::app.notification_channel")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
    for v in [
        NotificationStatus::Queued,
        NotificationStatus::Sent,
        NotificationStatus::Failed,
        NotificationStatus::Logged,
        NotificationStatus::Skipped,
    ] {
        let back: NotificationStatus = sqlx::query_scalar("SELECT $1::app.notification_status")
            .bind(v)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(back, v);
    }
}

#[test]
fn ebaar_enums_use_the_contract_wire_strings() {
    assert_eq!(
        serde_json::to_value(CalendarSource::Website).unwrap(),
        json!("website")
    );
    assert_eq!(
        serde_json::to_value(Provider::AppstractSms).unwrap(),
        json!("appstract_sms")
    );
    assert_eq!(
        serde_json::to_value(PaymentStatus::NotRequired).unwrap(),
        json!("not_required")
    );
    assert_eq!(
        serde_json::to_value(CancelActor::System).unwrap(),
        json!("system")
    );
    assert_eq!(
        serde_json::to_value(ProviderStatus::Disabled).unwrap(),
        json!("disabled")
    );
    assert_eq!(
        serde_json::to_value(NotificationChannel::Sms).unwrap(),
        json!("sms")
    );
    assert_eq!(
        serde_json::to_value(NotificationStatus::Logged).unwrap(),
        json!("logged")
    );
    assert!(serde_json::from_value::<Provider>(json!("sendgrid")).is_err());
    assert!(serde_json::from_value::<CalendarSource>(json!("Website")).is_err());
}

// ---- migration runner ----------------------------------------------------------

#[sqlx::test]
async fn fresh_database_applies_all_migrations(pool: PgPool) {
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("sql"))
        .count();
    let applied: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&pool)
            .await
            .unwrap();
    let versions: Vec<i64> = applied.iter().map(|(v, _)| *v).collect();
    let expected: Vec<i64> = (1..=i64::try_from(files).unwrap()).collect();
    assert_eq!(versions, expected);
    assert!(
        applied.iter().all(|(_, ok)| *ok),
        "every migration succeeded"
    );
}

#[sqlx::test(migrations = false)]
async fn v1_database_with_existing_rows_upgrades_to_head(pool: PgPool) {
    // Apply only the v1 files, through sqlx, so `_sqlx_migrations` records them as the first run would.
    let mut v1 = sqlx::migrate!("./migrations");
    v1.migrations = Cow::Owned(
        v1.migrations
            .iter()
            .filter(|m| m.version <= 6)
            .cloned()
            .collect::<Vec<_>>(),
    );
    v1.run(&pool).await.unwrap();

    // Existing data, shaped like the live database before the pivot.
    let owner = insert_user(&pool, "v1-owner", "v1@example.com", "Owen").await;
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Coastline Stays', $1) RETURNING id",
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Dune House') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', 'Dune on Airbnb', 'USD', $3) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("9".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let reservation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'Jordan', '2026-12-01', '2026-12-04') RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .fetch_one(&pool)
    .await
    .unwrap();
    // A v1 upload row: `is_public` and `position` do not exist yet, so this is a v1-shaped insert.
    sqlx::query(
        "INSERT INTO app.uploads (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes, uploaded_by)
         VALUES ($1, 'property', $2, 'image', 'https://store.public.blob.vercel-storage.com/v1.jpg',
                 'org/v1/property/photo.jpg', 'image/jpeg', 2048, $3)",
    )
    .bind(org)
    .bind(property)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    let v1_rows_before: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.reservations), (SELECT count(*) FROM app.uploads)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    // The upgrade: the same embedded migrator the API and `migrate` bin run.
    superhost::db::migrate(&pool)
        .await
        .expect("the later migrations apply on top of populated v1 tables");

    let v1_rows_after: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.reservations), (SELECT count(*) FROM app.uploads)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(v1_rows_before, v1_rows_after, "no rows lost or duplicated");

    let kind: String = sqlx::query_scalar("SELECT kind::text FROM app.properties WHERE id = $1")
        .bind(property)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kind, "apartment", "existing properties stay apartments");

    let (source, payment, booking_ref): (String, String, Option<String>) = sqlx::query_as(
        "SELECT source::text, payment_status::text, booking_ref FROM app.reservations WHERE id = $1",
    )
    .bind(reservation)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (source.as_str(), payment.as_str(), booking_ref),
        ("manual", "not_required", None)
    );

    let (is_public, position): (bool, i32) =
        sqlx::query_as("SELECT is_public, position FROM app.uploads WHERE org_id = $1")
            .bind(org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((is_public, position), (false, 0));

    let (unpublished, public_title, min, max): (bool, String, i16, i16) = sqlx::query_as(
        "SELECT published_at IS NULL, public_title, min_nights, max_nights FROM app.properties WHERE id = $1",
    )
    .bind(property)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (unpublished, public_title.as_str(), min, max),
        (true, "", 1, 30)
    );

    let storefront: bool =
        sqlx::query_scalar("SELECT is_storefront FROM app.organizations WHERE id = $1")
            .bind(org)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!storefront, "the migration names no storefront; EB-16 does");

    // The upgraded schema accepts the new shapes on the old tables.
    website_row(
        &pool,
        org,
        (property, listing),
        ("2027-01-10", "2027-01-13"),
        Some("EB-7KQ2MN"),
        "confirmed",
        None,
    )
    .await
    .expect("website bookings insert after the upgrade");
    sqlx::query("INSERT INTO app.provider_settings (org_id, provider) VALUES ($1, 'plunk')")
        .bind(org)
        .execute(&pool)
        .await
        .expect("provider_settings exists after the upgrade");
    let (labels,): (String,) = sqlx::query_as("SELECT enum_range(NULL::app.calendar_source)::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(labels, "{manual,ical,website}");
}

#[sqlx::test]
async fn an_invitation_has_exactly_one_contact(pool: PgPool) {
    let o = org(&pool, "inv-contact", "Ebaar Homes", true).await;
    for (email, phone) in [
        (Some("one@example.com"), None),
        (None, Some("+233241234567")),
    ] {
        sqlx::query(
            "INSERT INTO app.invitations (org_id, email, phone, role, invited_by)
             VALUES ($1, $2, $3, 'cleaner', $4)",
        )
        .bind(o.id)
        .bind(email)
        .bind(phone)
        .bind(o.owner)
        .execute(&pool)
        .await
        .unwrap();
    }

    for (email, phone) in [
        (Some("both@example.com"), Some("+233241234567")),
        (None, None),
        (Some("Upper@example.com"), None),
        (None, Some("0241234567")),
    ] {
        let err = sqlx::query(
            "INSERT INTO app.invitations (org_id, email, phone, role, invited_by)
             VALUES ($1, $2, $3, 'cleaner', $4)",
        )
        .bind(o.id)
        .bind(email)
        .bind(phone)
        .bind(o.owner)
        .execute(&pool)
        .await
        .unwrap_err();
        assert_eq!(
            sqlstate(&err).as_deref(),
            Some(CHECK_VIOLATION),
            "contact {email:?} / {phone:?}"
        );
    }
}

#[sqlx::test]
async fn a_pending_phone_invitation_is_unique_per_org(pool: PgPool) {
    let o = org(&pool, "inv-unique", "Ebaar Homes", true).await;
    for _ in 0..1 {
        sqlx::query(
            "INSERT INTO app.invitations (org_id, phone, role, invited_by)
             VALUES ($1, '+233241234567', 'cleaner', $2)",
        )
        .bind(o.id)
        .bind(o.owner)
        .execute(&pool)
        .await
        .unwrap();
    }
    let err = sqlx::query(
        "INSERT INTO app.invitations (org_id, phone, role, invited_by)
         VALUES ($1, '+233241234567', 'cleaner', $2)",
    )
    .bind(o.id)
    .bind(o.owner)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(UNIQUE_VIOLATION));
}
