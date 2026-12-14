// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sqlx::PgPool;
use uuid::Uuid;

const OVERLAP: &str = "23P01"; // exclusion_violation
const FK_VIOLATION: &str = "23503";

struct Fixture {
    org: Uuid,
    property_a: Uuid,
    listing_a: Uuid,
    property_b: Uuid,
    listing_b: Uuid,
}

async fn fixture(pool: &PgPool) -> Fixture {
    let user: Uuid = sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name) VALUES ('auth-1', 'host@example.com', 'Host') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Coastline', $1) RETURNING id",
    )
    .bind(user)
    .fetch_one(pool)
    .await
    .unwrap();

    let mut props = Vec::new();
    for (name, token) in [
        ("Dune House", "a".repeat(64)),
        ("Harbor Loft", "b".repeat(64)),
    ] {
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
             VALUES ($1, $2, 'airbnb', $3, 'USD', $4) RETURNING id",
        )
        .bind(org)
        .bind(property)
        .bind(format!("{name} listing"))
        .bind(token)
        .fetch_one(pool)
        .await
        .unwrap();
        props.push((property, listing));
    }

    Fixture {
        org,
        property_a: props[0].0,
        listing_a: props[0].1,
        property_b: props[1].0,
        listing_b: props[1].1,
    }
}

async fn reserve(
    pool: &PgPool,
    f: &Fixture,
    property: Uuid,
    listing: Uuid,
    stay: (&str, &str),
    status: &str,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, check_in, check_out, status)
         VALUES ($1, $2, $3, $4::date, $5::date, $6::app.reservation_status) RETURNING id",
    )
    .bind(f.org)
    .bind(property)
    .bind(listing)
    .bind(stay.0)
    .bind(stay.1)
    .bind(status)
    .fetch_one(pool)
    .await
}

async fn block(
    pool: &PgPool,
    f: &Fixture,
    property: Uuid,
    listing: Uuid,
    span: (&str, &str),
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, starts_on, ends_on)
         VALUES ($1, $2, $3, $4::date, $5::date) RETURNING id",
    )
    .bind(f.org)
    .bind(property)
    .bind(listing)
    .bind(span.0)
    .bind(span.1)
    .fetch_one(pool)
    .await
}

fn sqlstate(err: &sqlx::Error) -> Option<String> {
    err.as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.into_owned())
}

#[sqlx::test]
async fn overlapping_reservations_are_rejected(pool: PgPool) {
    let f = fixture(&pool).await;
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap();
    let err = reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-02", "2026-12-05"),
        "confirmed",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(OVERLAP));
}

#[sqlx::test]
async fn same_dates_on_different_properties_are_allowed(pool: PgPool) {
    let f = fixture(&pool).await;
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap();
    reserve(
        &pool,
        &f,
        f.property_b,
        f.listing_b,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .expect("exclusion is per property, not per org");
}

#[sqlx::test]
async fn overlap_is_checked_across_listings_of_one_property(pool: PgPool) {
    let f = fixture(&pool).await;
    // Two listings share one physical calendar: a second listing row for property A.
    let second_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'vrbo', 'Vrbo', 'USD', $3) RETURNING id",
    )
    .bind(f.org)
    .bind(f.property_a)
    .bind("c".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap();
    let err = reserve(
        &pool,
        &f,
        f.property_a,
        second_listing,
        ("2026-12-03", "2026-12-06"),
        "tentative",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(OVERLAP));
}

#[sqlx::test]
async fn back_to_back_stays_are_allowed(pool: PgPool) {
    let f = fixture(&pool).await;
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap();
    // Checkout day equals the next check-in day: the half-open ranges do not touch.
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-04", "2026-12-06"),
        "confirmed",
    )
    .await
    .expect("check-in on the previous check-out day must succeed");
}

#[sqlx::test]
async fn cancelled_reservations_never_conflict(pool: PgPool) {
    let f = fixture(&pool).await;
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap();
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-02", "2026-12-03"),
        "cancelled",
    )
    .await
    .expect("a cancelled stay is outside the exclusion predicate");
}

#[sqlx::test]
async fn overlapping_blocks_are_rejected(pool: PgPool) {
    let f = fixture(&pool).await;
    block(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
    )
    .await
    .unwrap();
    let err = block(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-03", "2026-12-06"),
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(OVERLAP));
}

#[sqlx::test]
async fn block_and_reservation_overlap_is_not_enforced_by_constraints(pool: PgPool) {
    // Reservation-vs-block overlap is enforced by the service under a property lock
    // (data-model §5.3), not by the table constraints. This documents that split.
    let f = fixture(&pool).await;
    block(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-01", "2026-12-04"),
    )
    .await
    .unwrap();
    reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_a,
        ("2026-12-02", "2026-12-03"),
        "confirmed",
    )
    .await
    .expect("cross-table overlap is the calendar guard's job");
}

#[sqlx::test]
async fn reservation_must_reference_a_listing_of_its_property(pool: PgPool) {
    let f = fixture(&pool).await;
    // Property A with listing B (belongs to property B) violates the composite FK.
    let err = reserve(
        &pool,
        &f,
        f.property_a,
        f.listing_b,
        ("2026-12-01", "2026-12-04"),
        "confirmed",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some(FK_VIOLATION));
}

#[sqlx::test]
async fn migrations_are_idempotent(pool: PgPool) {
    superhost::db::migrate(&pool)
        .await
        .expect("second run is a no-op");
}
