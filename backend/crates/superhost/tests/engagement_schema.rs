// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::borrow::Cow;

use common::insert_user;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const NOT_NULL_VIOLATION: &str = "23502";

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

fn digest() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn hex32() -> String {
    Uuid::new_v4().simple().to_string()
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
    property: Uuid,
    reservation: Uuid,
}

async fn stay(pool: &PgPool, sub: &str, storefront: bool) -> Stay {
    let owner = insert_user(pool, sub, &format!("{sub}@example.com"), sub).await;
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by, is_storefront) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(format!("{sub} stays"))
    .bind(owner)
    .bind(storefront)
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
    .bind(digest())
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
        property,
        reservation,
    }
}

struct Restriction<'a> {
    org: Uuid,
    by: Uuid,
    key: &'a str,
    user: Option<Uuid>,
    email: Option<&'a str>,
    phone: Option<&'a str>,
    kind: &'a str,
    until_on: Option<&'a str>,
}

impl<'a> Restriction<'a> {
    fn banned(s: &Stay, key: &'a str, user: Uuid) -> Self {
        Self {
            org: s.org,
            by: s.owner,
            key,
            user: Some(user),
            email: None,
            phone: None,
            kind: "banned",
            until_on: None,
        }
    }
}

async fn restrict(pool: &PgPool, r: &Restriction<'_>) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.guest_restrictions
           (org_id, guest_key, user_id, email_norm, phone_norm, kind, until_on, reason, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7::date, 'Two no-shows in one month', $8)
         RETURNING id",
    )
    .bind(r.org)
    .bind(r.key)
    .bind(r.user)
    .bind(r.email)
    .bind(r.phone)
    .bind(r.kind)
    .bind(r.until_on)
    .bind(r.by)
    .fetch_one(pool)
    .await
}

async fn review_request(
    pool: &PgPool,
    s: &Stay,
    kind: &str,
    by: Option<Uuid>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.review_requests (org_id, reservation_id, kind, token_hash, requested_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + interval '14 days') RETURNING id",
    )
    .bind(s.org)
    .bind(s.reservation)
    .bind(kind)
    .bind(digest())
    .bind(by)
    .fetch_one(pool)
    .await
}

async fn review(
    pool: &PgPool,
    s: &Stay,
    request: Uuid,
    overall: i16,
    stay_month: &str,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.reviews
           (org_id, reservation_id, property_id, request_id, display_name,
            overall, cleanliness, accuracy, communication, location, value, stay_month)
         VALUES ($1, $2, $3, $4, 'Jordan M.', $5, 5, 5, 5, 4, 5, $6::date)
         RETURNING id",
    )
    .bind(s.org)
    .bind(s.reservation)
    .bind(s.property)
    .bind(request)
    .bind(overall)
    .bind(stay_month)
    .fetch_one(pool)
    .await
}

async fn visitor(pool: &PgPool, org: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash) VALUES ($1, $2) RETURNING id",
    )
    .bind(org)
    .bind(digest())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn conversation(
    pool: &PgPool,
    org: Uuid,
    visitor: Uuid,
    guest: Option<Uuid>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, guest_user_id)
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(guest)
    .fetch_one(pool)
    .await
}

async fn message(
    pool: &PgPool,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    author_kind: &str,
    author: Option<Uuid>,
    client_id: Option<Uuid>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO app.chat_messages
           (org_id, conversation_id, seq, author_kind, author_user_id, body, client_id)
         VALUES ($1, $2, $3, $4, $5, 'Is the flat near the beach?', $6)
         RETURNING id",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(author_kind)
    .bind(author)
    .bind(client_id)
    .fetch_one(pool)
    .await
}

async fn ticket(
    pool: &PgPool,
    org: Uuid,
    kind: &str,
    visitor: Option<Uuid>,
    user: Option<Uuid>,
    guest: Option<Uuid>,
) -> Result<String, sqlx::Error> {
    let token = digest();
    sqlx::query(
        "INSERT INTO app.chat_tickets (token_hash, org_id, kind, visitor_id, user_id, guest_user_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + interval '60 seconds')",
    )
    .bind(&token)
    .bind(org)
    .bind(kind)
    .bind(visitor)
    .bind(user)
    .bind(guest)
    .execute(pool)
    .await?;
    Ok(token)
}

async fn paid_attempt(pool: &PgPool, s: &Stay) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.payment_attempts (org_id, reservation_id, reference, amount_minor, currency, status)
         VALUES ($1, $2, $3, 150000, 'GHS', 'paid') RETURNING id",
    )
    .bind(s.org)
    .bind(s.reservation)
    .bind(format!("ref_{}", hex32()))
    .fetch_one(pool)
    .await
    .unwrap()
}

// ---- negative cases: migration 0019, guest restrictions (§10.3) ------------------------------

#[sqlx::test]
async fn restriction_needs_a_user_an_email_or_a_phone(pool: PgPool) {
    let s = stay(&pool, "rs-nocontact", false).await;
    let key = format!("e_{}", hex32());
    let r = Restriction {
        org: s.org,
        by: s.owner,
        key: &key,
        user: None,
        email: None,
        phone: None,
        kind: "banned",
        until_on: None,
    };
    refused(restrict(&pool, &r).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn restriction_email_is_stored_normalised_and_never_a_placeholder(pool: PgPool) {
    let s = stay(&pool, "rs-email", false).await;
    let key = format!("e_{}", hex32());
    for email in [" Ama@X.com", "x@phone.ebaar.invalid"] {
        let r = Restriction {
            email: Some(email),
            user: None,
            ..restriction_base(&s, &key)
        };
        refused(restrict(&pool, &r).await, CHECK_VIOLATION);
    }
    let good = Restriction {
        email: Some("ama@x.com"),
        user: None,
        ..restriction_base(&s, &key)
    };
    restrict(&pool, &good)
        .await
        .expect("a normalised email is accepted");
}

#[sqlx::test]
async fn restriction_phone_is_e164(pool: PgPool) {
    let s = stay(&pool, "rs-phone", false).await;
    let key = format!("p_{}", hex32());
    let r = Restriction {
        phone: Some("024 123 4567"),
        user: None,
        ..restriction_base(&s, &key)
    };
    refused(restrict(&pool, &r).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn suspension_needs_until_on(pool: PgPool) {
    let s = stay(&pool, "rs-suspend", false).await;
    let guest = insert_user(&pool, "rs-suspend-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    let r = Restriction {
        kind: "suspended",
        until_on: None,
        ..Restriction::banned(&s, &key, guest)
    };
    refused(restrict(&pool, &r).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn a_ban_never_carries_until_on(pool: PgPool) {
    let s = stay(&pool, "rs-ban", false).await;
    let guest = insert_user(&pool, "rs-ban-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    let r = Restriction {
        until_on: Some("2027-02-01"),
        ..Restriction::banned(&s, &key, guest)
    };
    refused(restrict(&pool, &r).await, CHECK_VIOLATION);
}

#[sqlx::test]
async fn only_one_open_restriction_per_guest_key(pool: PgPool) {
    let s = stay(&pool, "rs-twice", false).await;
    let guest = insert_user(&pool, "rs-twice-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    restrict(&pool, &Restriction::banned(&s, &key, guest))
        .await
        .expect("the first open restriction is accepted");
    refused(
        restrict(&pool, &Restriction::banned(&s, &key, guest)).await,
        UNIQUE_VIOLATION,
    );
}

#[sqlx::test]
async fn lifting_needs_both_a_time_and_a_reason(pool: PgPool) {
    let s = stay(&pool, "rs-lift", false).await;
    let guest = insert_user(&pool, "rs-lift-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    let id = restrict(&pool, &Restriction::banned(&s, &key, guest))
        .await
        .unwrap();
    refused(
        sqlx::query("UPDATE app.guest_restrictions SET lifted_at = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    refused(
        sqlx::query(
            "UPDATE app.guest_restrictions SET lift_reason = 'Resolved with the guest' WHERE id = $1",
        )
        .bind(id)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
}

#[sqlx::test]
async fn guest_key_needs_a_known_prefix(pool: PgPool) {
    let s = stay(&pool, "rs-key", false).await;
    let key = "x_0123456789abcdef0123456789abcdef";
    let guest = insert_user(&pool, "rs-key-guest", "guest@example.com", "Guest").await;
    refused(
        restrict(&pool, &Restriction::banned(&s, key, guest)).await,
        CHECK_VIOLATION,
    );
}

fn restriction_base<'a>(s: &Stay, key: &'a str) -> Restriction<'a> {
    Restriction {
        org: s.org,
        by: s.owner,
        key,
        user: None,
        email: None,
        phone: None,
        kind: "banned",
        until_on: None,
    }
}

// ---- negative cases: reviews (§10.4) ---------------------------------------------------------

#[sqlx::test]
async fn review_ratings_are_one_to_five(pool: PgPool) {
    let s = stay(&pool, "rv-range", false).await;
    let request = review_request(&pool, &s, "auto", None).await.unwrap();
    refused(
        review(&pool, &s, request, 0, "2027-01-01").await,
        CHECK_VIOLATION,
    );
    refused(
        review(&pool, &s, request, 6, "2027-01-01").await,
        CHECK_VIOLATION,
    );
    review(&pool, &s, request, 5, "2027-01-01")
        .await
        .expect("a five-star review is accepted");
}

#[sqlx::test]
async fn stay_month_is_the_first_day_of_a_month(pool: PgPool) {
    let s = stay(&pool, "rv-month", false).await;
    let request = review_request(&pool, &s, "auto", None).await.unwrap();
    refused(
        review(&pool, &s, request, 5, "2027-01-15").await,
        CHECK_VIOLATION,
    );
}

#[sqlx::test]
async fn hidden_review_needs_a_reason_and_a_time(pool: PgPool) {
    let s = stay(&pool, "rv-hidden", false).await;
    let request = review_request(&pool, &s, "auto", None).await.unwrap();
    let id = review(&pool, &s, request, 4, "2027-01-01").await.unwrap();
    refused(
        sqlx::query("UPDATE app.reviews SET status = 'hidden', hidden_at = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    refused(
        sqlx::query("UPDATE app.reviews SET status = 'hidden', hidden_reason = 'Abusive wording' WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    refused(
        sqlx::query("UPDATE app.reviews SET hidden_reason = 'Abusive wording' WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    sqlx::query(
        "UPDATE app.reviews
         SET status = 'hidden', hidden_reason = 'Abusive wording', hidden_at = now(), hidden_by = $2
         WHERE id = $1",
    )
    .bind(id)
    .bind(s.owner)
    .execute(&pool)
    .await
    .expect("a hidden review with a reason and a time is accepted");
}

#[sqlx::test]
async fn one_review_per_reservation(pool: PgPool) {
    let s = stay(&pool, "rv-once", false).await;
    let request = review_request(&pool, &s, "auto", None).await.unwrap();
    review(&pool, &s, request, 4, "2027-01-01").await.unwrap();
    refused(
        review(&pool, &s, request, 5, "2027-01-01").await,
        UNIQUE_VIOLATION,
    );
}

#[sqlx::test]
async fn second_auto_review_request_for_a_reservation_is_refused(pool: PgPool) {
    let s = stay(&pool, "rv-auto", false).await;
    review_request(&pool, &s, "auto", None)
        .await
        .expect("the first automatic request is claimed");
    refused(
        review_request(&pool, &s, "auto", None).await,
        UNIQUE_VIOLATION,
    );
    review_request(&pool, &s, "manual", Some(s.owner))
        .await
        .expect("staff can still send a manual request");
    review_request(&pool, &s, "manual", Some(s.owner))
        .await
        .expect("manual requests are not limited to one");
}

// ---- negative cases: chat (§10.5) -------------------------------------------------------------

#[sqlx::test]
async fn visitor_messages_never_name_a_user(pool: PgPool) {
    let s = stay(&pool, "ch-author", false).await;
    let v = visitor(&pool, s.org).await;
    let c = conversation(&pool, s.org, v, None).await.unwrap();
    refused(
        message(&pool, s.org, c, 1, "visitor", Some(s.owner), None).await,
        CHECK_VIOLATION,
    );
    message(&pool, s.org, c, 1, "visitor", None, None)
        .await
        .expect("a visitor message without an author is accepted");
    message(&pool, s.org, c, 2, "staff", Some(s.owner), None)
        .await
        .expect("a staff message names its author");
}

#[sqlx::test]
async fn message_seq_is_unique_per_conversation(pool: PgPool) {
    let s = stay(&pool, "ch-seq", false).await;
    let v = visitor(&pool, s.org).await;
    let c = conversation(&pool, s.org, v, None).await.unwrap();
    message(&pool, s.org, c, 1, "visitor", None, None)
        .await
        .unwrap();
    refused(
        message(&pool, s.org, c, 1, "bot", None, None).await,
        UNIQUE_VIOLATION,
    );
}

#[sqlx::test]
async fn client_id_is_unique_per_conversation(pool: PgPool) {
    let s = stay(&pool, "ch-client", false).await;
    let v = visitor(&pool, s.org).await;
    let first = conversation(&pool, s.org, v, None).await.unwrap();
    let second = conversation(&pool, s.org, v, Some(s.owner)).await.unwrap();
    let client = Uuid::new_v4();
    message(&pool, s.org, first, 1, "visitor", None, Some(client))
        .await
        .unwrap();
    refused(
        message(&pool, s.org, first, 2, "visitor", None, Some(client)).await,
        UNIQUE_VIOLATION,
    );
    message(&pool, s.org, second, 1, "visitor", None, Some(client))
        .await
        .expect("the same client id in another conversation is accepted");
}

#[sqlx::test]
async fn a_browser_has_one_open_anonymous_conversation(pool: PgPool) {
    let s = stay(&pool, "ch-anon", false).await;
    let v = visitor(&pool, s.org).await;
    conversation(&pool, s.org, v, None).await.unwrap();
    refused(conversation(&pool, s.org, v, None).await, UNIQUE_VIOLATION);
}

#[sqlx::test]
async fn a_browser_has_one_open_conversation_per_guest(pool: PgPool) {
    let s = stay(&pool, "ch-guest", false).await;
    let guest = insert_user(&pool, "ch-guest-user", "guest@example.com", "Guest").await;
    let v = visitor(&pool, s.org).await;
    conversation(&pool, s.org, v, Some(guest)).await.unwrap();
    refused(
        conversation(&pool, s.org, v, Some(guest)).await,
        UNIQUE_VIOLATION,
    );
}

#[sqlx::test]
async fn an_anonymous_and_a_guest_conversation_can_be_open_on_one_browser(pool: PgPool) {
    let s = stay(&pool, "ch-both", false).await;
    let guest = insert_user(&pool, "ch-both-user", "guest@example.com", "Guest").await;
    let v = visitor(&pool, s.org).await;
    conversation(&pool, s.org, v, None)
        .await
        .expect("the anonymous conversation is open");
    conversation(&pool, s.org, v, Some(guest))
        .await
        .expect("the guest-linked conversation is open beside it");
}

#[sqlx::test]
async fn chat_tickets_match_their_kind(pool: PgPool) {
    let s = stay(&pool, "ch-ticket", false).await;
    let guest = insert_user(&pool, "ch-ticket-guest", "guest@example.com", "Guest").await;
    let v = visitor(&pool, s.org).await;
    refused(
        ticket(&pool, s.org, "visitor", None, None, None).await,
        CHECK_VIOLATION,
    );
    refused(
        ticket(&pool, s.org, "visitor", Some(v), Some(s.owner), None).await,
        CHECK_VIOLATION,
    );
    refused(
        ticket(&pool, s.org, "staff", Some(v), Some(s.owner), None).await,
        CHECK_VIOLATION,
    );
    refused(
        ticket(&pool, s.org, "staff", None, Some(s.owner), Some(guest)).await,
        CHECK_VIOLATION,
    );
    ticket(&pool, s.org, "visitor", Some(v), None, Some(guest))
        .await
        .expect("a visitor ticket issued with a guest login is accepted");
    ticket(&pool, s.org, "staff", None, Some(s.owner), None)
        .await
        .expect("a staff ticket names a user only");
}

#[sqlx::test]
async fn client_hash_is_thirty_two_lowercase_hex(pool: PgPool) {
    let s = stay(&pool, "ch-hash", false).await;
    let v = visitor(&pool, s.org).await;
    for bad in [
        "ABCDEF0123456789ABCDEF0123456789",
        "0123456789abcdef0123456789abcde",
    ] {
        refused(
            sqlx::query(
                "INSERT INTO app.chat_conversations (org_id, visitor_id, client_hash) VALUES ($1, $2, $3)",
            )
            .bind(s.org)
            .bind(v)
            .bind(bad)
            .execute(&pool)
            .await,
            CHECK_VIOLATION,
        );
    }
    sqlx::query(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, client_hash) VALUES ($1, $2, $3)",
    )
    .bind(s.org)
    .bind(v)
    .bind(hex32())
    .execute(&pool)
    .await
    .expect("a 32-character lowercase hex client hash is accepted");
}

#[sqlx::test]
async fn escalations_default_to_no_sms(pool: PgPool) {
    let s = stay(&pool, "ch-esc", false).await;
    let sms_sent: bool = sqlx::query_scalar(
        "INSERT INTO app.chat_escalations (org_id, conversation_count) VALUES ($1, 2) RETURNING sms_sent",
    )
    .bind(s.org)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!sms_sent, "a digest without SMS is the default");
}

// ---- negative cases: refunds and payment attempts (§10.6) ------------------------------------

#[sqlx::test]
async fn processed_refund_needs_processed_at(pool: PgPool) {
    let s = stay(&pool, "rf-processed", false).await;
    let attempt = paid_attempt(&pool, &s).await;
    refused(
        sqlx::query(
            "INSERT INTO app.payment_refunds
               (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency, status)
             VALUES ($1, $2, $3, 9001, 50000, 'GHS', 'processed')",
        )
        .bind(s.org)
        .bind(s.reservation)
        .bind(attempt)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
    sqlx::query(
        "INSERT INTO app.payment_refunds
           (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency, status, processed_at)
         VALUES ($1, $2, $3, 9001, 50000, 'GHS', 'processed', now())",
    )
    .bind(s.org)
    .bind(s.reservation)
    .bind(attempt)
    .execute(&pool)
    .await
    .expect("a processed refund with its processed time is accepted");
}

#[sqlx::test]
async fn refund_needs_its_provider_id_and_its_attempt(pool: PgPool) {
    let s = stay(&pool, "rf-ids", false).await;
    let attempt = paid_attempt(&pool, &s).await;
    refused(
        sqlx::query(
            "INSERT INTO app.payment_refunds
               (org_id, reservation_id, attempt_id, amount_minor, currency)
             VALUES ($1, $2, $3, 50000, 'GHS')",
        )
        .bind(s.org)
        .bind(s.reservation)
        .bind(attempt)
        .execute(&pool)
        .await,
        NOT_NULL_VIOLATION,
    );
    refused(
        sqlx::query(
            "INSERT INTO app.payment_refunds
               (org_id, reservation_id, provider_refund_id, amount_minor, currency)
             VALUES ($1, $2, 9002, 50000, 'GHS')",
        )
        .bind(s.org)
        .bind(s.reservation)
        .execute(&pool)
        .await,
        NOT_NULL_VIOLATION,
    );
}

#[sqlx::test]
async fn provider_refund_id_is_recorded_once(pool: PgPool) {
    let s = stay(&pool, "rf-once", false).await;
    let attempt = paid_attempt(&pool, &s).await;
    let insert = "INSERT INTO app.payment_refunds
                    (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency)
                  VALUES ($1, $2, $3, 9003, 50000, 'GHS')";
    sqlx::query(insert)
        .bind(s.org)
        .bind(s.reservation)
        .bind(attempt)
        .execute(&pool)
        .await
        .expect("the first record of a Paystack refund is accepted");
    refused(
        sqlx::query(insert)
            .bind(s.org)
            .bind(s.reservation)
            .bind(attempt)
            .execute(&pool)
            .await,
        UNIQUE_VIOLATION,
    );
}

// ---- negative cases: analytics and scheduler (§10.9, §10.7) ---------------------------------

#[sqlx::test]
async fn analytics_path_is_normalised(pool: PgPool) {
    let s = stay(&pool, "an-path", false).await;
    for path in ["/stays?ref=1", "/Stays", "/stays/ "] {
        refused(
            sqlx::query(
                "INSERT INTO app.analytics_events (org_id, day, path, device, visitor_hash)
                 VALUES ($1, '2027-01-10', $2, 'desktop', $3)",
            )
            .bind(s.org)
            .bind(path)
            .bind(hex32())
            .execute(&pool)
            .await,
            CHECK_VIOLATION,
        );
    }
}

#[sqlx::test]
async fn analytics_visitor_hash_is_thirty_two_hex(pool: PgPool) {
    let s = stay(&pool, "an-hash", false).await;
    let short = hex32()[..31].to_string();
    refused(
        sqlx::query(
            "INSERT INTO app.analytics_events (org_id, day, path, device, visitor_hash)
             VALUES ($1, '2027-01-10', '/stays', 'mobile', $2)",
        )
        .bind(s.org)
        .bind(short)
        .execute(&pool)
        .await,
        CHECK_VIOLATION,
    );
}

#[sqlx::test]
async fn job_names_are_namespaced(pool: PgPool) {
    refused(
        sqlx::query("INSERT INTO app.job_leases (job) VALUES ('purge')")
            .execute(&pool)
            .await,
        CHECK_VIOLATION,
    );
    sqlx::query("INSERT INTO app.job_leases (job) VALUES ('guest.purge')")
        .execute(&pool)
        .await
        .expect("a namespaced job name is accepted");
}

// ---- negative cases: account deletion (§10.5) ------------------------------------------------

#[sqlx::test]
async fn deleting_a_guest_removes_their_signed_in_chats_and_keeps_the_anonymous_one(pool: PgPool) {
    let s = stay(&pool, "del-owner", false).await;
    let guest = insert_user(&pool, "del-guest", "guest@example.com", "Guest").await;
    let v = visitor(&pool, s.org).await;
    let anonymous = conversation(&pool, s.org, v, None).await.unwrap();
    let signed_in = conversation(&pool, s.org, v, Some(guest)).await.unwrap();
    message(&pool, s.org, anonymous, 1, "visitor", None, None)
        .await
        .unwrap();
    message(&pool, s.org, signed_in, 1, "visitor", None, None)
        .await
        .unwrap();
    message(&pool, s.org, signed_in, 2, "bot", None, None)
        .await
        .unwrap();

    sqlx::query("DELETE FROM app.users WHERE id = $1")
        .bind(guest)
        .execute(&pool)
        .await
        .unwrap();

    let signed_in_left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.chat_conversations WHERE id = $1")
            .bind(signed_in)
            .fetch_one(&pool)
            .await
            .unwrap();
    let signed_in_messages: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.chat_messages WHERE conversation_id = $1")
            .bind(signed_in)
            .fetch_one(&pool)
            .await
            .unwrap();
    let anonymous_status: String =
        sqlx::query_scalar("SELECT status FROM app.chat_conversations WHERE id = $1")
            .bind(anonymous)
            .fetch_one(&pool)
            .await
            .unwrap();
    let anonymous_messages: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.chat_messages WHERE conversation_id = $1")
            .bind(anonymous)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (signed_in_left, signed_in_messages),
        (0, 0),
        "the guest-linked chat and its messages are gone"
    );
    assert_eq!(
        (anonymous_status.as_str(), anonymous_messages),
        ("open", 1),
        "the same browser's anonymous chat stays open with its message"
    );
}

// ---- positive cases: migration 0018 and the helper functions ---------------------------------

#[sqlx::test]
async fn support_is_a_member_role_placed_after_manager(pool: PgPool) {
    let roles: String = sqlx::query_scalar("SELECT enum_range(NULL::app.member_role)::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(roles, "{owner,admin,manager,support,cleaner,maintenance}");

    let s = stay(&pool, "sup-role", false).await;
    let support = insert_user(&pool, "sup-user", "support@example.com", "Support").await;
    sqlx::query("INSERT INTO app.members (org_id, user_id, role) VALUES ($1, $2, 'support')")
        .bind(s.org)
        .bind(support)
        .execute(&pool)
        .await
        .expect("a support member is accepted");
}

#[sqlx::test]
async fn normalise_email_trims_lowercases_and_drops_placeholders(pool: PgPool) {
    let cases: [(Option<&str>, Option<&str>); 6] = [
        (Some("x@phone.ebaar.invalid"), None),
        (Some("X@Phone.Ebaar.Invalid"), None),
        (Some(" Ama@X.com "), Some("ama@x.com")),
        (Some("   "), None),
        (None, None),
        (Some("ama@x.com"), Some("ama@x.com")),
    ];
    for (raw, want) in cases {
        let got: Option<String> = sqlx::query_scalar("SELECT app.normalise_email($1)")
            .bind(raw)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(got.as_deref(), want, "normalise_email({raw:?})");
    }
}

#[sqlx::test]
async fn normalise_phone_makes_e164_from_ghana_and_international_forms(pool: PgPool) {
    let cases: [(Option<&str>, Option<&str>); 7] = [
        (Some("024 123 4567"), Some("+233241234567")),
        (Some("233241234567"), Some("+233241234567")),
        (Some("+233 24 123 4567"), Some("+233241234567")),
        (Some("0044 20 7946 0000"), Some("+442079460000")),
        (Some("abc"), None),
        (Some(""), None),
        (None, None),
    ];
    for (raw, want) in cases {
        let got: Option<String> = sqlx::query_scalar("SELECT app.normalise_phone($1)")
            .bind(raw)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(got.as_deref(), want, "normalise_phone({raw:?})");
    }
}

// ---- positive cases: migration 0019 rows and defaults ---------------------------------------

#[sqlx::test]
async fn a_lifted_restriction_frees_its_guest_key(pool: PgPool) {
    let s = stay(&pool, "rs-freed", false).await;
    let guest = insert_user(&pool, "rs-freed-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    let first = restrict(&pool, &Restriction::banned(&s, &key, guest))
        .await
        .unwrap();
    sqlx::query(
        "UPDATE app.guest_restrictions
         SET lifted_at = now(), lifted_by = $2, lift_reason = 'Resolved with the guest'
         WHERE id = $1",
    )
    .bind(first)
    .bind(s.owner)
    .execute(&pool)
    .await
    .expect("a lift with a time, a reason and a staff member is accepted");
    restrict(&pool, &Restriction::banned(&s, &key, guest))
        .await
        .expect("a new restriction may follow a lifted one");
}

#[sqlx::test]
async fn a_suspension_and_a_review_and_a_refund_can_be_recorded(pool: PgPool) {
    let s = stay(&pool, "ok-rows", false).await;
    let guest = insert_user(&pool, "ok-rows-guest", "guest@example.com", "Guest").await;
    let key = format!("u_{guest}");
    let suspended = Restriction {
        kind: "suspended",
        until_on: Some("2027-02-01"),
        ..Restriction::banned(&s, &key, guest)
    };
    restrict(&pool, &suspended)
        .await
        .expect("a suspension with an until date is accepted");

    let request = review_request(&pool, &s, "auto", None).await.unwrap();
    review(&pool, &s, request, 5, "2027-01-01")
        .await
        .expect("a published review is accepted");

    let attempt = paid_attempt(&pool, &s).await;
    sqlx::query(
        "INSERT INTO app.payment_refunds
           (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency)
         VALUES ($1, $2, $3, 9100, 50000, 'GHS')",
    )
    .bind(s.org)
    .bind(s.reservation)
    .bind(attempt)
    .execute(&pool)
    .await
    .expect("a pending refund recorded from Paystack is accepted");
}

#[sqlx::test]
async fn anonymous_and_guest_chat_messages_store_their_authors(pool: PgPool) {
    let s = stay(&pool, "ok-chat", false).await;
    let guest = insert_user(&pool, "ok-chat-guest", "guest@example.com", "Guest").await;
    let v = visitor(&pool, s.org).await;
    let c = conversation(&pool, s.org, v, Some(guest)).await.unwrap();
    message(&pool, s.org, c, 1, "visitor", None, Some(Uuid::new_v4()))
        .await
        .expect("a guest visitor message is accepted");
    ticket(&pool, s.org, "visitor", Some(v), None, Some(guest))
        .await
        .expect("the visitor ticket for that guest is accepted");
}

#[sqlx::test]
async fn analytics_rows_store_a_normalised_path_and_a_hash(pool: PgPool) {
    let s = stay(&pool, "ok-an", false).await;
    sqlx::query(
        "INSERT INTO app.analytics_events (org_id, day, path, property_id, device, visitor_hash)
         VALUES ($1, '2027-01-10', '/stays/dune-house', $2, 'mobile', $3)",
    )
    .bind(s.org)
    .bind(s.property)
    .bind(hex32())
    .execute(&pool)
    .await
    .expect("a normalised path and a 32-hex visitor hash are accepted");
}

#[sqlx::test]
async fn release_markers_has_guest_engagement(pool: PgPool) {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.release_markers WHERE name = 'guest_engagement'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 1, "0019 records the launch instant once");
}

#[sqlx::test]
async fn contract_indexes_exist(pool: PgPool) {
    let names = [
        "guest_restrictions_one_open_key",
        "guest_restrictions_key_idx",
        "review_requests_one_auto_key",
        "reviews_property_published_idx",
        "chat_conversations_one_open_key",
        "chat_messages_client_key",
        "chat_tickets_expiry_idx",
        "chat_escalations_org_created_idx",
        "payment_refunds_pending_idx",
        "payment_attempts_initialized_idx",
        "analytics_events_visitor_idx",
    ];
    let wanted: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let mut found: Vec<String> = sqlx::query_scalar(
        "SELECT indexname::text FROM pg_indexes
         WHERE schemaname = 'app' AND indexname::text = ANY($1)",
    )
    .bind(&wanted)
    .fetch_all(&pool)
    .await
    .unwrap();
    found.sort();
    let mut expected = wanted.clone();
    expected.sort();
    assert_eq!(found, expected, "every index the contract names exists");
}

fn bot_answer_seed() -> String {
    let sql = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations/0019_guest_engagement.sql"
    ))
    .expect("0019 is on disk");
    let start = sql
        .find("INSERT INTO app.chat_bot_answers")
        .expect("0019 seeds the default bot answers");
    let end = sql[start..]
        .find(";\n")
        .expect("the seed statement ends with a semicolon");
    sql[start..start + end + 1].to_string()
}

#[sqlx::test(migrations = false)]
async fn a_storefront_gets_six_default_bot_answers_once(pool: PgPool) {
    migrate_through(&pool, 18).await;
    let owner = insert_user(&pool, "bot-owner", "bot@example.com", "Owner").await;
    sqlx::query(
        "INSERT INTO app.organizations (name, created_by, is_storefront) VALUES ('Ebaar Homes', $1, true)",
    )
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();

    superhost::db::migrate(&pool)
        .await
        .expect("0019 applies over a storefront org");
    let answers: Vec<(i32, String)> =
        sqlx::query_as("SELECT position, question FROM app.chat_bot_answers ORDER BY position")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        answers.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4, 5],
        "six answers, one per position"
    );
    assert_eq!(answers[0].1, "How do I book?");

    sqlx::raw_sql(AssertSqlSafe(bot_answer_seed()))
        .execute(&pool)
        .await
        .expect("the seed statement runs again");
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM app.chat_bot_answers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(after, 6, "re-running the seed adds none");
}

#[sqlx::test(migrations = false)]
async fn without_a_storefront_0019_inserts_no_bot_answers(pool: PgPool) {
    migrate_through(&pool, 18).await;
    let owner = insert_user(&pool, "nobot-owner", "nobot@example.com", "Owner").await;
    sqlx::query("INSERT INTO app.organizations (name, created_by) VALUES ('Coastline Stays', $1)")
        .bind(owner)
        .execute(&pool)
        .await
        .unwrap();

    superhost::db::migrate(&pool)
        .await
        .expect("0019 applies without a storefront");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app.chat_bot_answers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "no storefront, no default answers");
}
