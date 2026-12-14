// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::borrow::Cow;

use common::insert_user;
use sqlx::{PgPool, Row};
use uuid::Uuid;

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";

fn refused<T: std::fmt::Debug>(result: Result<T, sqlx::Error>, expected: &str) {
    match result {
        Ok(value) => panic!("expected SQLSTATE {expected}, but the statement succeeded: {value:?}"),
        Err(err) => {
            let code = err
                .as_database_error()
                .and_then(|e| e.code())
                .map(|c| c.into_owned());
            assert_eq!(code.as_deref(), Some(expected), "unexpected error: {err}");
        }
    }
}

async fn migrate_through(pool: &PgPool, last: i64) {
    let mut partial = sqlx::migrate!("./migrations");
    partial.migrations = Cow::Owned(
        partial
            .migrations
            .iter()
            .filter(|m| m.version <= last)
            .cloned()
            .collect::<Vec<_>>(),
    );
    partial.run(pool).await.unwrap();
}

struct Stay {
    org: Uuid,
    owner: Uuid,
    reservation: Uuid,
}

async fn stay(pool: &PgPool, sub: &str) -> Stay {
    let owner = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront, default_currency)
         VALUES ($1, $2, false, 'GHS') RETURNING id",
    )
    .bind(format!("{sub} stays"))
    .bind(owner)
    .fetch_one(pool)
    .await
    .unwrap();
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id",
    )
    .bind(org)
    .bind(format!("{sub} house"))
    .fetch_one(pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'airbnb', $3, 'GHS', $4) RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(format!("{sub} on Airbnb"))
    .bind(format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()))
    .fetch_one(pool)
    .await
    .unwrap();
    let reservation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out)
         VALUES ($1, $2, $3, 'Jordan', '2027-01-10', '2027-01-13') RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(listing)
    .fetch_one(pool)
    .await
    .unwrap();
    Stay {
        org,
        owner,
        reservation,
    }
}

async fn experience(
    pool: &PgPool,
    org: Uuid,
    title: &str,
    mode: &str,
    price: Option<i64>,
    currency: &str,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.experiences (org_id, title, summary, pricing_mode, price_minor, currency)
         VALUES ($1, $2, 'A short summary of the service.', $3, $4, $5) RETURNING id",
    )
    .bind(org)
    .bind(title)
    .bind(mode)
    .bind(price)
    .bind(currency)
    .fetch_one(pool)
    .await
}

struct AddOn<'a> {
    org: Uuid,
    reservation: Uuid,
    experience: Option<Uuid>,
    mode: &'a str,
    price: Option<i64>,
    status: &'a str,
    quoted_at: Option<&'a str>,
    note: Option<&'a str>,
    quoted_by: Option<Uuid>,
}

impl<'a> AddOn<'a> {
    fn fixed(s: &Stay, experience: Uuid) -> Self {
        Self {
            org: s.org,
            reservation: s.reservation,
            experience: Some(experience),
            mode: "fixed",
            price: Some(45_000),
            status: "fixed",
            quoted_at: None,
            note: Some("Meet us at Terminal 3."),
            quoted_by: None,
        }
    }

    fn pending(s: &Stay, experience: Uuid) -> Self {
        Self {
            org: s.org,
            reservation: s.reservation,
            experience: Some(experience),
            mode: "dynamic",
            price: None,
            status: "pending",
            quoted_at: None,
            note: None,
            quoted_by: None,
        }
    }
}

async fn add_on(pool: &PgPool, a: &AddOn<'_>) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.reservation_experiences
           (org_id, reservation_id, experience_id, title, pricing_mode, unit_price_minor, currency,
            note, quote_status, quoted_at, quoted_by)
         VALUES ($1, $2, $3, 'Airport pickup and drop-off', $4, $5, 'GHS', $6, $7, $8::timestamptz, $9)
         RETURNING id",
    )
    .bind(a.org)
    .bind(a.reservation)
    .bind(a.experience)
    .bind(a.mode)
    .bind(a.price)
    .bind(a.note)
    .bind(a.status)
    .bind(a.quoted_at)
    .bind(a.quoted_by)
    .fetch_one(pool)
    .await
}

#[sqlx::test]
async fn a_fixed_experience_needs_a_positive_price(pool: PgPool) {
    let s = stay(&pool, "ex-fixed").await;
    refused(
        experience(&pool, s.org, "No price", "fixed", None, "GHS").await,
        CHECK_VIOLATION,
    );
    refused(
        experience(&pool, s.org, "Zero price", "fixed", Some(0), "GHS").await,
        CHECK_VIOLATION,
    );
    let id = experience(&pool, s.org, "Airport pickup", "fixed", Some(25_000), "GHS")
        .await
        .expect("a fixed experience with a price is accepted");
    let price: i64 = sqlx::query_scalar("SELECT price_minor FROM app.experiences WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(price, 25_000);
}

#[sqlx::test]
async fn a_dynamic_experience_rejects_a_price(pool: PgPool) {
    let s = stay(&pool, "ex-dyn").await;
    refused(
        experience(&pool, s.org, "Priced dynamic", "dynamic", Some(500), "GHS").await,
        CHECK_VIOLATION,
    );
    experience(&pool, s.org, "Private chef", "dynamic", None, "GHS")
        .await
        .expect("a dynamic experience without a price is accepted");
}

#[sqlx::test]
async fn experience_titles_are_unique_per_org_ignoring_case(pool: PgPool) {
    let s = stay(&pool, "ex-title").await;
    experience(&pool, s.org, "Airport pickup", "dynamic", None, "GHS")
        .await
        .unwrap();
    refused(
        experience(&pool, s.org, "airport PICKUP", "dynamic", None, "GHS").await,
        UNIQUE_VIOLATION,
    );

    let other = stay(&pool, "ex-title-other").await;
    experience(&pool, other.org, "Airport pickup", "dynamic", None, "GHS")
        .await
        .expect("the same title in another org is a different experience");
}

#[sqlx::test]
async fn the_image_is_an_https_url_or_a_site_path(pool: PgPool) {
    let s = stay(&pool, "ex-image").await;
    let base = "INSERT INTO app.experiences
        (org_id, title, summary, pricing_mode, currency, image_url)
        VALUES ($1, $2, 'A short summary of the service.', 'dynamic', 'GHS', $3)";
    for (title, url) in [
        ("Bad image", "javascript:alert(1)"),
        ("Bad image 2", "http://example.com/a.jpg"),
        ("Bad image 3", "experiences/a.jpg"),
    ] {
        refused(
            sqlx::query(base)
                .bind(s.org)
                .bind(title)
                .bind(url)
                .execute(&pool)
                .await,
            CHECK_VIOLATION,
        );
    }
    for (title, url) in [
        ("Site image", "/experiences/airport.webp"),
        ("Https image", "https://images.example.com/a.jpg"),
    ] {
        sqlx::query(base)
            .bind(s.org)
            .bind(title)
            .bind(url)
            .execute(&pool)
            .await
            .expect("a valid image reference is accepted");
    }
}

#[sqlx::test]
async fn a_fixed_add_on_carries_its_price_and_mode(pool: PgPool) {
    let s = stay(&pool, "ex-add-fixed").await;
    let experience = experience(&pool, s.org, "Airport pickup", "fixed", Some(45_000), "GHS")
        .await
        .unwrap();
    let id = add_on(&pool, &AddOn::fixed(&s, experience))
        .await
        .expect("a fixed add-on is accepted");
    let (status, price) = sqlx::query_as::<_, (String, i64)>(
        "SELECT quote_status, unit_price_minor FROM app.reservation_experiences WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), price), ("fixed", 45_000));
}

#[sqlx::test]
async fn a_pending_add_on_has_no_price_and_no_quote_time(pool: PgPool) {
    let s = stay(&pool, "ex-add-pending").await;
    let experience = experience(&pool, s.org, "Private chef", "dynamic", None, "GHS")
        .await
        .unwrap();
    add_on(&pool, &AddOn::pending(&s, experience))
        .await
        .expect("a pending dynamic add-on is accepted");

    let mut priced = AddOn::pending(&s, experience);
    priced.price = Some(50_000);
    refused(add_on(&pool, &priced).await, CHECK_VIOLATION);

    let mut timed = AddOn::pending(&s, experience);
    timed.quoted_at = Some("2027-01-01 10:00:00+00");
    refused(add_on(&pool, &timed).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn a_quoted_add_on_needs_a_price_and_a_time(pool: PgPool) {
    let s = stay(&pool, "ex-add-quoted").await;
    let experience = experience(&pool, s.org, "Private chef", "dynamic", None, "GHS")
        .await
        .unwrap();

    let mut missing_price = AddOn::pending(&s, experience);
    missing_price.status = "quoted";
    missing_price.quoted_at = Some("2027-01-01 10:00:00+00");
    refused(add_on(&pool, &missing_price).await, CHECK_VIOLATION);

    let mut quoted = AddOn::pending(&s, experience);
    quoted.status = "quoted";
    quoted.price = Some(60_000);
    quoted.quoted_at = Some("2027-01-01 10:00:00+00");
    quoted.quoted_by = Some(s.owner);
    add_on(&pool, &quoted)
        .await
        .expect("a quoted dynamic add-on is accepted");
}

#[sqlx::test]
async fn a_declined_add_on_has_a_time_and_no_price(pool: PgPool) {
    let s = stay(&pool, "ex-add-declined").await;
    let experience = experience(&pool, s.org, "Private chef", "dynamic", None, "GHS")
        .await
        .unwrap();
    let mut declined = AddOn::pending(&s, experience);
    declined.status = "declined";
    declined.quoted_at = Some("2027-01-01 10:00:00+00");
    declined.quoted_by = Some(s.owner);
    add_on(&pool, &declined)
        .await
        .expect("a declined dynamic add-on is accepted");

    let mut priced = AddOn::pending(&s, experience);
    priced.status = "declined";
    priced.price = Some(1_000);
    priced.quoted_at = Some("2027-01-01 10:00:00+00");
    refused(add_on(&pool, &priced).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn a_fixed_mode_cannot_be_pending_and_a_dynamic_mode_cannot_be_fixed(pool: PgPool) {
    let s = stay(&pool, "ex-add-mode").await;
    let fixed = experience(&pool, s.org, "Airport pickup", "fixed", Some(45_000), "GHS")
        .await
        .unwrap();

    let mut pending_fixed = AddOn::fixed(&s, fixed);
    pending_fixed.status = "pending";
    pending_fixed.price = None;
    refused(add_on(&pool, &pending_fixed).await, CHECK_VIOLATION);

    let dynamic = experience(&pool, s.org, "Private chef", "dynamic", None, "GHS")
        .await
        .unwrap();
    let mut fixed_dynamic = AddOn::pending(&s, dynamic);
    fixed_dynamic.status = "fixed";
    fixed_dynamic.price = Some(1_000);
    refused(add_on(&pool, &fixed_dynamic).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn one_add_on_per_experience_and_reservation(pool: PgPool) {
    let s = stay(&pool, "ex-add-unique").await;
    let experience = experience(&pool, s.org, "Airport pickup", "fixed", Some(45_000), "GHS")
        .await
        .unwrap();
    add_on(&pool, &AddOn::fixed(&s, experience)).await.unwrap();
    refused(
        add_on(&pool, &AddOn::fixed(&s, experience)).await,
        UNIQUE_VIOLATION,
    );
}

#[sqlx::test]
async fn a_note_is_at_most_five_hundred_characters(pool: PgPool) {
    let s = stay(&pool, "ex-add-note").await;
    let experience = experience(&pool, s.org, "Airport pickup", "fixed", Some(45_000), "GHS")
        .await
        .unwrap();
    for (label, note) in [("501", "x".repeat(501)), ("500", "x".repeat(500))] {
        let mut row = AddOn::fixed(&s, experience);
        row.note = Some(note.as_str());
        let result = add_on(&pool, &row).await;
        if label == "501" {
            refused(result, CHECK_VIOLATION);
        } else {
            result.expect("500 characters is the allowed maximum");
        }
    }
}

#[sqlx::test]
async fn deleting_an_experience_keeps_the_add_on_snapshot(pool: PgPool) {
    let s = stay(&pool, "ex-add-delete").await;
    let experience = experience(&pool, s.org, "Airport pickup", "fixed", Some(45_000), "GHS")
        .await
        .unwrap();
    let id = add_on(&pool, &AddOn::fixed(&s, experience)).await.unwrap();
    sqlx::query("DELETE FROM app.experiences WHERE id = $1")
        .bind(experience)
        .execute(&pool)
        .await
        .unwrap();
    let row = sqlx::query(
        "SELECT experience_id, title, unit_price_minor, quote_status
           FROM app.reservation_experiences WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(row.get::<Option<Uuid>, _>("experience_id").is_none());
    assert_eq!(row.get::<String, _>("title"), "Airport pickup and drop-off");
    assert_eq!(row.get::<i64, _>("unit_price_minor"), 45_000);
    assert_eq!(row.get::<String, _>("quote_status"), "fixed");
}

#[sqlx::test]
async fn experiences_minor_is_never_negative(pool: PgPool) {
    let s = stay(&pool, "ex-minor").await;
    refused(
        sqlx::query("UPDATE app.reservations SET experiences_minor = -1 WHERE id = $1")
            .bind(s.reservation)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
}

#[sqlx::test(migrations = false)]
async fn a_storefront_gets_the_ten_experiences_once(pool: PgPool) {
    migrate_through(&pool, 19).await;
    let owner = insert_user(&pool, "ex-seed", "seed@example.com", "Seed").await;
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront, default_currency)
         VALUES ('Ebaar Homes', $1, true, 'GHS') RETURNING id",
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    // The active listing currency wins over the org default.
    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Seed house') RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token, status)
         VALUES ($1, $2, 'airbnb', 'Seed listing', 'USD', $3, 'active')",
    )
    .bind(org)
    .bind(property)
    .bind(format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()))
    .execute(&pool)
    .await
    .unwrap();

    superhost::db::migrate(&pool)
        .await
        .expect("0020 applies over a storefront org");
    let rows: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT pricing_mode, image_url FROM app.experiences ORDER BY position")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows.len(), 10);
    assert!(rows.iter().all(|(mode, _)| mode == "dynamic"));
    assert_eq!(rows.iter().filter(|(_, image)| image.is_some()).count(), 6);
    let currencies: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT currency FROM app.experiences")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        currencies,
        vec!["USD".to_owned()],
        "the active listing currency seeds"
    );
    let first: String =
        sqlx::query_scalar("SELECT title FROM app.experiences ORDER BY position LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(first, "Airport pickup and drop-off");

    let sql = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations/0020_experiences.sql"
    ))
    .unwrap();
    let start = sql.find("INSERT INTO app.experiences").unwrap();
    let end = sql[start..].find(";\n").unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql[start..start + end + 1].to_string()))
        .execute(&pool)
        .await
        .expect("the seed statement runs again");
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM app.experiences")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(after, 10, "re-running the seed adds none");
}

#[sqlx::test(migrations = false)]
async fn without_a_storefront_0020_seeds_no_experiences(pool: PgPool) {
    migrate_through(&pool, 19).await;
    let owner = insert_user(&pool, "ex-noseed", "noseed@example.com", "Seed").await;
    sqlx::query(
        "INSERT INTO app.organizations (name, created_by, is_storefront)
         VALUES ('Coastline Stays', $1, false)",
    )
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    superhost::db::migrate(&pool)
        .await
        .expect("0020 applies without a storefront");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app.experiences")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
