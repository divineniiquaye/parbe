// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const FROM: &str = "2026-12-01";
const TO: &str = "2026-12-08";

struct Env {
    pool: PgPool,
    app: axum::Router,
    org: Uuid,
    owner_user: Uuid,
    osu: Uuid,
    labone: Uuid,
    osu_listing: Uuid,
    labone_listing: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
}

async fn insert_property(pool: &PgPool, org: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO app.properties (org_id, name) VALUES ($1, $2) RETURNING id")
        .bind(org)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn insert_listing(pool: &PgPool, org: Uuid, property: Uuid) -> Uuid {
    let token = Uuid::new_v4().simple().to_string();
    sqlx::query_scalar(
        "INSERT INTO app.listings
           (org_id, property_id, channel, title, currency, status, ical_export_token,
            nightly_price_minor)
         VALUES ($1, $2, 'direct', 'Direct', 'GHS', 'active', $3, 50000)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind(format!("{token}{token}"))
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn member(pool: &PgPool, keys: &TestKeys, org: Uuid, sub: &str, role: &str) -> String {
    let email = format!("{sub}@finance.test");
    let user = insert_user(pool, sub, &email, sub).await;
    add_member(pool, org, user, role).await;
    token_for(keys, sub, &email, sub)
}

async fn env(pool: &PgPool) -> Env {
    let keys = TestKeys::new();
    let owner_user = insert_user(pool, "fin-owner", "fin-owner@finance.test", "Owner").await;
    let org = insert_org(pool, owner_user, "Ebaar Homes").await;
    let owner = token_for(&keys, "fin-owner", "fin-owner@finance.test", "Owner");
    let admin = member(pool, &keys, org, "fin-admin", "admin").await;
    let manager = member(pool, &keys, org, "fin-manager", "manager").await;
    let support = member(pool, &keys, org, "fin-support", "support").await;
    let cleaner = member(pool, &keys, org, "fin-cleaner", "cleaner").await;
    let maintenance = member(pool, &keys, org, "fin-maintenance", "maintenance").await;
    let osu = insert_property(pool, org, "Osu").await;
    let labone = insert_property(pool, org, "Labone").await;
    let osu_listing = insert_listing(pool, org, osu).await;
    let labone_listing = insert_listing(pool, org, labone).await;
    Env {
        pool: pool.clone(),
        app: app(state_with_db(pool.clone(), &keys)),
        org,
        owner_user,
        osu,
        labone,
        osu_listing,
        labone_listing,
        owner,
        admin,
        manager,
        support,
        cleaner,
        maintenance,
    }
}

// ---------------------------------------------------------------------------------------------
// Fixture rows, written straight to the tables (test setup, not production code).
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Stay {
    property: Uuid,
    listing: Uuid,
    status: &'static str,
    check_in: &'static str,
    check_out: &'static str,
    total_minor: i64,
    currency: &'static str,
    created_at: &'static str,
    cancelled_at: Option<&'static str>,
    hold_expires_at: Option<&'static str>,
    payment_status: &'static str,
    paid: Option<(i64, &'static str)>,
}

fn stay_at(
    property: Uuid,
    listing: Uuid,
    check_in: &'static str,
    check_out: &'static str,
    created_at: &'static str,
) -> Stay {
    Stay {
        property,
        listing,
        status: "confirmed",
        check_in,
        check_out,
        total_minor: 100_000,
        currency: "GHS",
        created_at,
        cancelled_at: None,
        hold_expires_at: None,
        payment_status: "not_required",
        paid: None,
    }
}

fn booking_ref() -> String {
    let hex = Uuid::new_v4().simple().to_string().to_uppercase();
    format!("EB-{}", &hex[..6])
}

async fn stay(pool: &PgPool, org: Uuid, s: Stay) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations
           (org_id, property_id, listing_id, source, status, guest_name, check_in, check_out,
            booking_ref, total_minor, currency, created_at, cancelled_at, hold_expires_at,
            payment_status, payment_amount_minor, payment_currency, paid_at)
         VALUES ($1, $2, $3, 'website', $4::app.reservation_status, 'Guest', $5::date, $6::date,
                 $7, $8, $9, $10::timestamptz, $11::timestamptz, $12::timestamptz,
                 $13::app.payment_status, $14, $15, $16::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(s.property)
    .bind(s.listing)
    .bind(s.status)
    .bind(s.check_in)
    .bind(s.check_out)
    .bind(booking_ref())
    .bind(s.total_minor)
    .bind(s.currency)
    .bind(s.created_at)
    .bind(s.cancelled_at)
    .bind(s.hold_expires_at)
    .bind(s.payment_status)
    .bind(s.paid.map(|(amount, _)| amount))
    .bind(s.paid.map(|(_, currency)| currency))
    .bind(s.paid.map(|_| s.created_at))
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Attempt {
    reservation: Uuid,
    amount_minor: i64,
    currency: &'static str,
    status: &'static str,
    created_at: &'static str,
}

async fn attempt(pool: &PgPool, org: Uuid, a: Attempt) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_attempts
           (org_id, reservation_id, reference, amount_minor, currency, status, paid_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6,
                 CASE WHEN $6 = 'paid' THEN $7::timestamptz END, $7::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(a.reservation)
    .bind(format!("PAY-{}", Uuid::new_v4().simple()))
    .bind(a.amount_minor)
    .bind(a.currency)
    .bind(a.status)
    .bind(a.created_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Refund {
    reservation: Uuid,
    attempt: Uuid,
    provider_refund_id: i64,
    amount_minor: i64,
    currency: &'static str,
    status: &'static str,
    processed_at: Option<&'static str>,
}

async fn refund(pool: &PgPool, org: Uuid, r: Refund) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_refunds
           (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
            status, processed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8::timestamptz)
         RETURNING id",
    )
    .bind(org)
    .bind(r.reservation)
    .bind(r.attempt)
    .bind(r.provider_refund_id)
    .bind(r.amount_minor)
    .bind(r.currency)
    .bind(r.status)
    .bind(r.processed_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Spend {
    property: Uuid,
    category: &'static str,
    spent_on: &'static str,
    amount_minor: i64,
    currency: &'static str,
    period: Option<(&'static str, &'static str)>,
}

async fn expense(pool: &PgPool, org: Uuid, created_by: Uuid, s: Spend) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.expenses
           (org_id, property_id, category, spent_on, amount_minor, currency, payee_name,
            payee_kind, period_start, period_end, created_by)
         VALUES ($1, $2, $3, $4::date, $5, $6, 'Fixture Payee', 'vendor', $7::date, $8::date, $9)
         RETURNING id",
    )
    .bind(org)
    .bind(s.property)
    .bind(s.category)
    .bind(s.spent_on)
    .bind(s.amount_minor)
    .bind(s.currency)
    .bind(s.period.map(|(start, _)| start))
    .bind(s.period.map(|(_, end)| end))
    .bind(created_by)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn get(e: &Env, token: &str, path: &str) -> (StatusCode, Value) {
    send(&e.app, Method::GET, path, Some(token), Some(e.org), None).await
}

fn currency<'a>(json: &'a Value, code: &str) -> &'a Value {
    json["byCurrency"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["currency"] == code)
        .expect("currency listed")
}

async fn exact_fixture(e: &Env) {
    let pool = &e.pool;
    let org = e.org;

    let r1 = stay(
        pool,
        org,
        Stay {
            total_minor: 120_000,
            payment_status: "paid",
            paid: Some((120_000, "GHS")),
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-02",
                "2026-12-04",
                "2026-11-20T09:00:00Z",
            )
        },
    )
    .await;
    let a1 = attempt(
        pool,
        org,
        Attempt {
            reservation: r1,
            amount_minor: 120_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-11-20T09:30:00Z",
        },
    )
    .await;
    refund(
        pool,
        org,
        Refund {
            reservation: r1,
            attempt: a1,
            provider_refund_id: 1,
            amount_minor: 30_000,
            currency: "GHS",
            status: "processed",
            processed_at: Some("2026-12-03T10:00:00Z"),
        },
    )
    .await;

    let r2 = stay(
        pool,
        org,
        Stay {
            total_minor: 200_000,
            payment_status: "paid",
            paid: Some((200_000, "GHS")),
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-10",
                "2026-12-12",
                "2026-12-02T08:00:00Z",
            )
        },
    )
    .await;
    attempt(
        pool,
        org,
        Attempt {
            reservation: r2,
            amount_minor: 200_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-12-02T08:30:00Z",
        },
    )
    .await;

    let r3 = stay(
        pool,
        org,
        Stay {
            status: "cancelled",
            cancelled_at: Some("2026-12-05T12:00:00Z"),
            currency: "USD",
            total_minor: 50_000,
            payment_status: "paid",
            paid: Some((50_000, "USD")),
            ..stay_at(
                e.labone,
                e.labone_listing,
                "2026-12-20",
                "2026-12-22",
                "2026-12-01T10:00:00Z",
            )
        },
    )
    .await;
    let a4 = attempt(
        pool,
        org,
        Attempt {
            reservation: r3,
            amount_minor: 50_000,
            currency: "USD",
            status: "paid",
            created_at: "2026-12-04T10:00:00Z",
        },
    )
    .await;
    refund(
        pool,
        org,
        Refund {
            reservation: r3,
            attempt: a4,
            provider_refund_id: 2,
            amount_minor: 20_000,
            currency: "USD",
            status: "processed",
            processed_at: Some("2026-12-05T09:00:00Z"),
        },
    )
    .await;

    let r4 = stay(
        pool,
        org,
        Stay {
            status: "tentative",
            hold_expires_at: Some("2020-01-01T00:00:00Z"),
            total_minor: 80_000,
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-15",
                "2026-12-16",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        pool,
        org,
        Attempt {
            reservation: r4,
            amount_minor: 80_000,
            currency: "GHS",
            status: "failed",
            created_at: "2026-12-03T09:00:00Z",
        },
    )
    .await;

    let r5 = stay(
        pool,
        org,
        Stay {
            status: "cancelled",
            cancelled_at: Some("2026-12-06T08:00:00Z"),
            total_minor: 60_000,
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-25",
                "2026-12-27",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        pool,
        org,
        Attempt {
            reservation: r5,
            amount_minor: 60_000,
            currency: "GHS",
            status: "abandoned",
            created_at: "2026-12-06T07:00:00Z",
        },
    )
    .await;

    let r6 = stay(
        pool,
        org,
        Stay {
            currency: "USD",
            total_minor: 90_000,
            payment_status: "awaiting_payment",
            ..stay_at(
                e.labone,
                e.labone_listing,
                "2026-12-28",
                "2026-12-30",
                "2026-11-30T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        pool,
        org,
        Attempt {
            reservation: r6,
            amount_minor: 90_000,
            currency: "USD",
            status: "failed",
            created_at: "2026-12-04T11:00:00Z",
        },
    )
    .await;

    let r7 = stay(
        pool,
        org,
        Stay {
            status: "tentative",
            hold_expires_at: Some("2099-01-01T00:00:00Z"),
            total_minor: 40_000,
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-17",
                "2026-12-18",
                "2026-12-04T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        pool,
        org,
        Attempt {
            reservation: r7,
            amount_minor: 40_000,
            currency: "GHS",
            status: "initialized",
            created_at: "2026-12-05T09:00:00Z",
        },
    )
    .await;

    let creator = e.owner_user;
    let spend = |property, category, spent_on, amount_minor, currency, period| Spend {
        property,
        category,
        spent_on,
        amount_minor,
        currency,
        period,
    };
    expense(
        pool,
        org,
        creator,
        spend(
            e.osu,
            "electricity",
            "2026-12-03",
            18_500,
            "GHS",
            Some(("2026-12-01", "2026-12-31")),
        ),
    )
    .await;
    expense(
        pool,
        org,
        creator,
        spend(e.labone, "plumbing", "2026-12-05", 42_000, "GHS", None),
    )
    .await;
    expense(
        pool,
        org,
        creator,
        spend(e.osu, "linens", "2026-12-06", 7_000, "USD", None),
    )
    .await;
    expense(
        pool,
        org,
        creator,
        spend(e.labone, "payment_fees", "2026-12-08", 1_000, "GHS", None),
    )
    .await;
    expense(
        pool,
        org,
        creator,
        spend(
            e.osu,
            "electricity",
            "2026-11-30",
            9_999,
            "GHS",
            Some(("2026-11-01", "2026-11-30")),
        ),
    )
    .await;
}

// ---------------------------------------------------------------------------------------------
// Negative cases first
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaner_and_maintenance_get_403_on_the_finance_report(pool: PgPool) {
    let e = env(&pool).await;
    let ranged = format!("/analytics/finance?from={FROM}&to={TO}");
    for token in [&e.support, &e.cleaner, &e.maintenance] {
        for path in [ranged.as_str(), "/analytics/finance"] {
            let (status, json) = get(&e, token, path).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {json}");
            assert_eq!(json["error"]["code"], "FORBIDDEN");
        }
    }
    let (status, _) = get(
        &e,
        &e.support,
        "/analytics/finance?from=2026-12-01&to=2026-12-01",
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a refused role never reaches the range check"
    );

    for token in [&e.owner, &e.admin, &e.manager] {
        let (status, json) = get(&e, token, &ranged).await;
        assert_eq!(status, StatusCode::OK, "{json}");
    }
}

#[sqlx::test]
async fn a_range_of_zero_or_over_400_days_or_half_a_range_is_400(pool: PgPool) {
    let e = env(&pool).await;
    for query in [
        "?from=2026-12-01&to=2026-12-01",
        "?from=2026-12-08&to=2026-12-01",
        "?from=2025-01-01&to=2026-02-06",
        "?from=2026-12-01",
        "?to=2026-12-08",
        "?from=2026-13-01&to=2026-12-08",
    ] {
        let (status, json) = get(&e, &e.owner, &format!("/analytics/finance{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {json}");
    }
    let (status, json) = get(
        &e,
        &e.owner,
        "/analytics/finance?from=2025-01-01&to=2026-02-05",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["from"], "2025-01-01");
    assert_eq!(json["to"], "2026-02-05");
}

#[sqlx::test]
async fn another_orgs_payments_refunds_and_expenses_are_never_counted(pool: PgPool) {
    let e = env(&pool).await;
    exact_fixture(&e).await;
    let path = format!("/analytics/finance?from={FROM}&to={TO}");
    let (status, before) = get(&e, &e.owner, &path).await;
    assert_eq!(status, StatusCode::OK, "{before}");

    let other = insert_other_org(&pool, e.owner_user, "Other Co").await;
    let property = insert_property(&pool, other, "Foreign Villa").await;
    let listing = insert_listing(&pool, other, property).await;
    let reservation = stay(
        &pool,
        other,
        Stay {
            total_minor: 999_999,
            payment_status: "paid",
            paid: Some((999_999, "GHS")),
            ..stay_at(
                property,
                listing,
                "2026-12-02",
                "2026-12-04",
                "2026-12-02T09:00:00Z",
            )
        },
    )
    .await;
    let paid = attempt(
        &pool,
        other,
        Attempt {
            reservation,
            amount_minor: 999_999,
            currency: "GHS",
            status: "paid",
            created_at: "2026-12-02T09:30:00Z",
        },
    )
    .await;
    refund(
        &pool,
        other,
        Refund {
            reservation,
            attempt: paid,
            provider_refund_id: 900,
            amount_minor: 500_000,
            currency: "GHS",
            status: "processed",
            processed_at: Some("2026-12-03T09:00:00Z"),
        },
    )
    .await;
    stay(
        &pool,
        other,
        Stay {
            total_minor: 888_888,
            payment_status: "awaiting_payment",
            ..stay_at(
                property,
                listing,
                "2026-12-20",
                "2026-12-21",
                "2026-11-01T09:00:00Z",
            )
        },
    )
    .await;
    expense(
        &pool,
        other,
        e.owner_user,
        Spend {
            property,
            category: "plumbing",
            spent_on: "2026-12-04",
            amount_minor: 777_777,
            currency: "GHS",
            period: None,
        },
    )
    .await;

    let (status, after) = get(&e, &e.owner, &path).await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(
        after, before,
        "another org's rows changed the storefront report"
    );

    let (status, json) = send(
        &e.app,
        Method::GET,
        &path,
        Some(&e.owner),
        Some(other),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
}

#[sqlx::test]
async fn refunds_count_by_processed_at_and_only_when_processed(pool: PgPool) {
    let e = env(&pool).await;
    let r = stay(
        &e.pool,
        e.org,
        Stay {
            total_minor: 100_000,
            payment_status: "paid",
            paid: Some((100_000, "GHS")),
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-11-10",
                "2026-11-12",
                "2026-11-01T09:00:00Z",
            )
        },
    )
    .await;
    let a = attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: r,
            amount_minor: 100_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-11-02T09:00:00Z",
        },
    )
    .await;
    let refunds = [
        (1, 40_000, "processed", Some("2026-12-02T09:00:00Z")),
        (2, 10_000, "processed", Some("2026-11-30T23:59:00Z")),
        (3, 5_000, "processed", Some("2026-12-08T00:00:00Z")),
        (4, 20_000, "pending", None),
        (5, 15_000, "failed", None),
    ];
    for (provider_refund_id, amount_minor, status, processed_at) in refunds {
        refund(
            &e.pool,
            e.org,
            Refund {
                reservation: r,
                attempt: a,
                provider_refund_id,
                amount_minor,
                currency: "GHS",
                status,
                processed_at,
            },
        )
        .await;
    }

    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/analytics/finance?from={FROM}&to={TO}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let ghs = currency(&json, "GHS");
    assert_eq!(ghs["collectedMinor"], 0);
    assert_eq!(ghs["refundedMinor"], 40_000);
    assert_eq!(ghs["lossesMinor"], json!({ "refunds": 40_000 }));
    assert_eq!(ghs["netRevenueMinor"], -40_000);
    assert_eq!(
        ghs["cancelledAfterPayment"],
        json!({ "count": 0, "paidMinor": 0, "keptMinor": 0 })
    );
}

#[sqlx::test]
async fn cancelled_after_payment_is_informational_and_never_a_loss(pool: PgPool) {
    let e = env(&pool).await;
    // A: cancelled 12-04 after a paid 100,000; a 30,000 refund processed 12-06 lowers kept to 70,000.
    let a = stay(
        &e.pool,
        e.org,
        Stay {
            status: "cancelled",
            cancelled_at: Some("2026-12-04T10:00:00Z"),
            total_minor: 100_000,
            payment_status: "paid",
            paid: Some((100_000, "GHS")),
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-20",
                "2026-12-22",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    let pa = attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: a,
            amount_minor: 100_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-12-01T10:00:00Z",
        },
    )
    .await;
    refund(
        &e.pool,
        e.org,
        Refund {
            reservation: a,
            attempt: pa,
            provider_refund_id: 1,
            amount_minor: 30_000,
            currency: "GHS",
            status: "processed",
            processed_at: Some("2026-12-06T09:00:00Z"),
        },
    )
    .await;
    // B: cancelled 12-05 after a paid 40,000; its 10,000 refund is processed on the exclusive end
    // day, so it is not in range and does not lower kept (kept stays 40,000).
    let b = stay(
        &e.pool,
        e.org,
        Stay {
            status: "cancelled",
            cancelled_at: Some("2026-12-05T10:00:00Z"),
            total_minor: 40_000,
            payment_status: "paid",
            paid: Some((40_000, "GHS")),
            ..stay_at(
                e.labone,
                e.labone_listing,
                "2026-12-25",
                "2026-12-26",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    let pb = attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: b,
            amount_minor: 40_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-12-01T11:00:00Z",
        },
    )
    .await;
    refund(
        &e.pool,
        e.org,
        Refund {
            reservation: b,
            attempt: pb,
            provider_refund_id: 2,
            amount_minor: 10_000,
            currency: "GHS",
            status: "processed",
            processed_at: Some("2026-12-08T00:00:00Z"),
        },
    )
    .await;
    // C: cancelled before the range, so not counted at all.
    let c = stay(
        &e.pool,
        e.org,
        Stay {
            status: "cancelled",
            cancelled_at: Some("2026-11-20T10:00:00Z"),
            total_minor: 25_000,
            payment_status: "paid",
            paid: Some((25_000, "GHS")),
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-28",
                "2026-12-29",
                "2026-11-15T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: c,
            amount_minor: 25_000,
            currency: "GHS",
            status: "paid",
            created_at: "2026-11-15T10:00:00Z",
        },
    )
    .await;

    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/analytics/finance?from={FROM}&to={TO}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let ghs = currency(&json, "GHS");
    assert_eq!(
        ghs["cancelledAfterPayment"],
        json!({ "count": 2, "paidMinor": 140_000, "keptMinor": 110_000 })
    );
    assert_eq!(ghs["lossesMinor"], json!({ "refunds": 30_000 }));
    assert_eq!(ghs["refundedMinor"], 30_000);
    assert_eq!(ghs["collectedMinor"], 140_000);
    assert_eq!(ghs["netRevenueMinor"], 110_000);
}

#[sqlx::test]
async fn missed_and_outstanding_are_disjoint_and_follow_the_hold_rules(pool: PgPool) {
    let e = env(&pool).await;
    // A running hold: payable, so neither missed nor outstanding.
    let running = stay(
        &e.pool,
        e.org,
        Stay {
            status: "tentative",
            hold_expires_at: Some("2099-01-01T00:00:00Z"),
            total_minor: 30_000,
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-20",
                "2026-12-21",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: running,
            amount_minor: 30_000,
            currency: "GHS",
            status: "failed",
            created_at: "2026-12-02T09:00:00Z",
        },
    )
    .await;
    // An expired hold: missed.
    let expired = stay(
        &e.pool,
        e.org,
        Stay {
            status: "tentative",
            hold_expires_at: Some("2020-01-01T00:00:00Z"),
            total_minor: 50_000,
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-22",
                "2026-12-23",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: expired,
            amount_minor: 50_000,
            currency: "GHS",
            status: "failed",
            created_at: "2026-12-03T09:00:00Z",
        },
    )
    .await;
    // Confirmed and awaiting payment, booked before the range: outstanding. Its failed try in the
    // range is not missed, because the booking is still payable.
    let awaiting = stay(
        &e.pool,
        e.org,
        Stay {
            total_minor: 70_000,
            payment_status: "awaiting_payment",
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-24",
                "2026-12-25",
                "2026-11-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: awaiting,
            amount_minor: 70_000,
            currency: "GHS",
            status: "failed",
            created_at: "2026-12-03T10:00:00Z",
        },
    )
    .await;
    // A USD booking awaiting payment, booked before the range, with no attempt and no activity in
    // range: outstanding only. `api.md` §34 lists a currency only with in-range activity, so USD is
    // not listed at all.
    stay(
        &e.pool,
        e.org,
        Stay {
            currency: "USD",
            total_minor: 25_000,
            payment_status: "awaiting_payment",
            ..stay_at(
                e.labone,
                e.labone_listing,
                "2026-12-24",
                "2026-12-25",
                "2026-11-02T09:00:00Z",
            )
        },
    )
    .await;

    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/analytics/finance?from={FROM}&to={TO}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let ghs = currency(&json, "GHS");
    assert_eq!(ghs["missedMinor"], 50_000);
    assert_eq!(ghs["outstandingMinor"], 70_000);
    assert_eq!(
        ghs["payments"],
        json!({ "successful": 0, "failed": 3, "abandoned": 0, "pending": 0, "successRatePercent": 0.0 })
    );
    assert_eq!(ghs["averageBookingMinor"], Value::Null);
    let rows = json["byCurrency"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "only GHS has in-range activity: {json}");
    assert!(
        rows.iter().all(|row| row["currency"] != "USD"),
        "an outstanding-only currency must not be listed: {json}"
    );
}

#[sqlx::test]
async fn rates_are_null_when_there_is_nothing_to_divide(pool: PgPool) {
    let e = env(&pool).await;
    let r = stay(
        &e.pool,
        e.org,
        Stay {
            hold_expires_at: Some("2099-01-01T00:00:00Z"),
            status: "tentative",
            total_minor: 20_000,
            currency: "USD",
            ..stay_at(
                e.osu,
                e.osu_listing,
                "2026-12-20",
                "2026-12-21",
                "2026-12-01T09:00:00Z",
            )
        },
    )
    .await;
    attempt(
        &e.pool,
        e.org,
        Attempt {
            reservation: r,
            amount_minor: 20_000,
            currency: "USD",
            status: "initialized",
            created_at: "2026-12-02T09:00:00Z",
        },
    )
    .await;

    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/analytics/finance?from={FROM}&to={TO}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let usd = currency(&json, "USD");
    assert_eq!(
        usd["payments"],
        json!({ "successful": 0, "failed": 0, "abandoned": 0, "pending": 1, "successRatePercent": null })
    );
    assert_eq!(usd["averageBookingMinor"], Value::Null);
}

// ---------------------------------------------------------------------------------------------
// Positive cases: exact numbers
// ---------------------------------------------------------------------------------------------

fn expected(e: &Env) -> Value {
    json!({
        "from": "2026-12-01",
        "to": "2026-12-08",
        "timezone": "Africa/Accra",
        "byCurrency": [
            {
                "currency": "GHS",
                "collectedMinor": 200_000,
                "refundedMinor": 30_000,
                "netRevenueMinor": 170_000,
                "expensesMinor": 60_500,
                "expensesByGroup": { "bill": 18_500, "repair": 42_000, "supply": 0, "other": 0 },
                "netAfterCostsMinor": 109_500,
                "lossesMinor": { "refunds": 30_000 },
                "cancelledAfterPayment": { "count": 0, "paidMinor": 0, "keptMinor": 0 },
                "missedMinor": 140_000,
                "outstandingMinor": 0,
                "payments": {
                    "successful": 1,
                    "failed": 1,
                    "abandoned": 1,
                    "pending": 1,
                    "successRatePercent": 33.3
                },
                "averageBookingMinor": 200_000
            },
            {
                "currency": "USD",
                "collectedMinor": 50_000,
                "refundedMinor": 20_000,
                "netRevenueMinor": 30_000,
                "expensesMinor": 7_000,
                "expensesByGroup": { "bill": 0, "repair": 0, "supply": 7_000, "other": 0 },
                "netAfterCostsMinor": 23_000,
                "lossesMinor": { "refunds": 20_000 },
                "cancelledAfterPayment": { "count": 1, "paidMinor": 50_000, "keptMinor": 30_000 },
                "missedMinor": 0,
                "outstandingMinor": 90_000,
                "payments": {
                    "successful": 1,
                    "failed": 1,
                    "abandoned": 0,
                    "pending": 0,
                    "successRatePercent": 50.0
                },
                "averageBookingMinor": 50_000
            }
        ],
        "daily": [
            { "date": "2026-12-01", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-01", "currency": "USD", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-02", "currency": "GHS", "collectedMinor": 200_000, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-02", "currency": "USD", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-03", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 30_000, "expensesMinor": 18_500 },
            { "date": "2026-12-03", "currency": "USD", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-04", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-04", "currency": "USD", "collectedMinor": 50_000, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-05", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 42_000 },
            { "date": "2026-12-05", "currency": "USD", "collectedMinor": 0, "refundedMinor": 20_000, "expensesMinor": 0 },
            { "date": "2026-12-06", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-06", "currency": "USD", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 7_000 },
            { "date": "2026-12-07", "currency": "GHS", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 },
            { "date": "2026-12-07", "currency": "USD", "collectedMinor": 0, "refundedMinor": 0, "expensesMinor": 0 }
        ],
        "byProperty": [
            {
                "propertyId": e.labone,
                "propertyName": "Labone",
                "currency": "GHS",
                "collectedMinor": 0,
                "refundedMinor": 0,
                "expensesMinor": 42_000,
                "netAfterCostsMinor": -42_000
            },
            {
                "propertyId": e.labone,
                "propertyName": "Labone",
                "currency": "USD",
                "collectedMinor": 50_000,
                "refundedMinor": 20_000,
                "expensesMinor": 0,
                "netAfterCostsMinor": 30_000
            },
            {
                "propertyId": e.osu,
                "propertyName": "Osu",
                "currency": "GHS",
                "collectedMinor": 200_000,
                "refundedMinor": 30_000,
                "expensesMinor": 18_500,
                "netAfterCostsMinor": 151_500
            },
            {
                "propertyId": e.osu,
                "propertyName": "Osu",
                "currency": "USD",
                "collectedMinor": 0,
                "refundedMinor": 0,
                "expensesMinor": 7_000,
                "netAfterCostsMinor": -7_000
            }
        ],
        "byCategory": [
            { "category": "electricity", "group": "bill", "currency": "GHS", "expensesMinor": 18_500 },
            { "category": "plumbing", "group": "repair", "currency": "GHS", "expensesMinor": 42_000 },
            { "category": "linens", "group": "supply", "currency": "USD", "expensesMinor": 7_000 }
        ]
    })
}

#[sqlx::test]
async fn the_finance_report_matches_the_fixture_exactly(pool: PgPool) {
    let e = env(&pool).await;
    exact_fixture(&e).await;
    let (status, json) = get(
        &e,
        &e.owner,
        &format!("/analytics/finance?from={FROM}&to={TO}"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json, expected(&e));
}

#[sqlx::test]
async fn payment_counts_and_refunds_equal_the_payments_report(pool: PgPool) {
    let e = env(&pool).await;
    exact_fixture(&e).await;
    let query = format!("?from={FROM}&to={TO}");
    let (status, finance) = get(&e, &e.owner, &format!("/analytics/finance{query}")).await;
    assert_eq!(status, StatusCode::OK, "{finance}");
    let (status, payments) = get(&e, &e.owner, &format!("/analytics/payments{query}")).await;
    assert_eq!(status, StatusCode::OK, "{payments}");

    let rows = payments["byCurrency"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for row in finance["byCurrency"].as_array().unwrap() {
        let code = row["currency"].as_str().unwrap();
        let other = rows.iter().find(|r| r["currency"] == code).unwrap();
        assert_eq!(
            row["collectedMinor"], other["successful"]["amountMinor"],
            "{code}"
        );
        assert_eq!(
            row["refundedMinor"], other["refunded"]["amountMinor"],
            "{code}"
        );
        assert_eq!(row["netRevenueMinor"], other["netMinor"], "{code}");
        assert_eq!(
            row["payments"]["successful"], other["successful"]["count"],
            "{code}"
        );
        assert_eq!(
            row["payments"]["failed"], other["failed"]["count"],
            "{code}"
        );
        assert_eq!(
            row["payments"]["abandoned"], other["abandoned"]["count"],
            "{code}"
        );
        assert_eq!(
            row["payments"]["pending"], other["pending"]["count"],
            "{code}"
        );
    }
    let ghs = rows.iter().find(|r| r["currency"] == "GHS").unwrap();
    assert_eq!(
        ghs["successful"],
        json!({ "count": 1, "amountMinor": 200_000 })
    );
    assert_eq!(
        ghs["refunded"],
        json!({ "count": 1, "amountMinor": 30_000 })
    );
    assert_eq!(ghs["netMinor"], 170_000);
}
