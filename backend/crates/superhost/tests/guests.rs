// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well. The fixture has more
// helpers than any one test uses.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

fn day(offset: i64) -> String {
    (today() + Duration::days(offset)).to_string()
}

fn verified_token(keys: &TestKeys, sub: &str, email: &str, name: &str, phone: &str) -> String {
    let mut claims = valid_claims(sub, email, name);
    claims["phoneNumber"] = json!(phone);
    claims["phoneNumberVerified"] = json!(true);
    sign_jwt(&keys.signing, &eddsa_header(), &claims)
}

struct Stay<'a> {
    guest_name: &'a str,
    guest_email: Option<&'a str>,
    guest_phone: Option<&'a str>,
    guest_user_id: Option<Uuid>,
    source: &'a str,
    external_uid: Option<&'a str>,
    status: &'a str,
    cancelled_by: Option<&'a str>,
    cancel_reason: &'a str,
    check_in: String,
    check_out: String,
    hold_expires_at: Option<OffsetDateTime>,
    payment_status: &'a str,
    payment_amount_minor: Option<i64>,
    payment_currency: Option<&'a str>,
    total_minor: Option<i64>,
    currency: Option<&'a str>,
    booking_ref: Option<&'a str>,
    property: Option<Uuid>,
}

impl<'a> Stay<'a> {
    fn new(check_in: &str, check_out: &str) -> Self {
        Self {
            guest_name: "Ama Mensah",
            guest_email: None,
            guest_phone: None,
            guest_user_id: None,
            source: "manual",
            external_uid: None,
            status: "confirmed",
            cancelled_by: None,
            cancel_reason: "",
            check_in: check_in.to_owned(),
            check_out: check_out.to_owned(),
            hold_expires_at: None,
            payment_status: "not_required",
            payment_amount_minor: None,
            payment_currency: None,
            total_minor: None,
            currency: None,
            booking_ref: None,
            property: None,
        }
    }

    fn guest(mut self, name: &'a str, email: Option<&'a str>, phone: Option<&'a str>) -> Self {
        self.guest_name = name;
        self.guest_email = email;
        self.guest_phone = phone;
        self
    }

    fn user(mut self, user_id: Uuid) -> Self {
        self.guest_user_id = Some(user_id);
        self
    }

    fn status(mut self, status: &'a str) -> Self {
        self.status = status;
        self
    }

    fn cancelled(mut self, by: Option<&'a str>, reason: &'a str) -> Self {
        self.status = "cancelled";
        self.cancelled_by = by;
        self.cancel_reason = reason;
        self
    }

    fn paid(mut self, amount: i64, currency: &'a str) -> Self {
        self.payment_status = "paid";
        self.payment_amount_minor = Some(amount);
        self.payment_currency = Some(currency);
        self.total_minor = Some(amount);
        self.currency = Some(currency);
        self
    }

    fn property(mut self, property: Uuid) -> Self {
        self.property = Some(property);
        self
    }

    fn ical(mut self, external_uid: &'a str) -> Self {
        self.source = "ical";
        self.external_uid = Some(external_uid);
        self
    }

    fn booking_ref(mut self, reference: &'a str) -> Self {
        self.booking_ref = Some(reference);
        self.source = "website";
        self
    }
}

async fn insert_stay(
    pool: &PgPool,
    org: Uuid,
    default_property: Uuid,
    listing: Uuid,
    stay: &Stay<'_>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.reservations
             (org_id, property_id, listing_id, guest_name, guest_email, guest_phone,
              guest_user_id, source, external_uid, status, cancelled_by, cancel_reason,
              check_in, check_out, hold_expires_at, payment_status, payment_amount_minor,
              payment_currency, total_minor, currency, booking_ref)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8::app.calendar_source, $9,
                 $10::app.reservation_status, $11::app.cancel_actor, $12, $13::date, $14::date,
                 $15, $16::app.payment_status, $17, $18, $19, $20, $21)
         RETURNING id",
    )
    .bind(org)
    .bind(stay.property.unwrap_or(default_property))
    .bind(listing)
    .bind(stay.guest_name)
    .bind(stay.guest_email)
    .bind(stay.guest_phone)
    .bind(stay.guest_user_id)
    .bind(stay.source)
    .bind(stay.external_uid)
    .bind(stay.status)
    .bind(stay.cancelled_by)
    .bind(stay.cancel_reason)
    .bind(&stay.check_in)
    .bind(&stay.check_out)
    .bind(stay.hold_expires_at)
    .bind(stay.payment_status)
    .bind(stay.payment_amount_minor)
    .bind(stay.payment_currency)
    .bind(stay.total_minor)
    .bind(stay.currency)
    .bind(stay.booking_ref)
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Fixture {
    app: Router,
    pool: PgPool,
    org: Uuid,
    owner: String,
    admin: String,
    manager: String,
    support: String,
    cleaner: String,
    maintenance: String,
    owner_id: Uuid,
    property: Uuid,
    listing: Uuid,
    keys: TestKeys,
}

async fn fixture(pool: PgPool) -> Fixture {
    let keys = TestKeys::new();
    let owner_id = insert_user(&pool, "g-owner", "owner@guests.test", "Owen Owner").await;
    verify_email(&pool, owner_id).await;
    let org = insert_org(&pool, owner_id, "Ebaar Homes").await;
    sqlx::query("UPDATE app.organizations SET default_currency = 'GHS', timezone = 'Africa/Accra' WHERE id = $1")
        .bind(org)
        .execute(&pool)
        .await
        .unwrap();
    let admin_id = insert_user(&pool, "g-admin", "admin@guests.test", "Ada Admin").await;
    add_member(&pool, org, admin_id, "admin").await;
    let manager_id = insert_user(&pool, "g-manager", "manager@guests.test", "Mina Manager").await;
    add_member(&pool, org, manager_id, "manager").await;
    let support_id = insert_user(&pool, "g-support", "support@guests.test", "Sara Support").await;
    add_member(&pool, org, support_id, "support").await;
    let cleaner_id = insert_user(&pool, "g-cleaner", "cleaner@guests.test", "Kofi Cleaner").await;
    add_member(&pool, org, cleaner_id, "cleaner").await;
    let maintenance_id =
        insert_user(&pool, "g-maint", "maint@guests.test", "Musa Maintenance").await;
    add_member(&pool, org, maintenance_id, "maintenance").await;

    let property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name, slug, published_at, city, region, neighbourhood,
             address_line1, postal_code, max_guests, min_nights, max_nights, timezone)
         VALUES ($1, 'Osu Garden Flat', 'osu-garden-flat', now(), 'Accra', 'Greater Accra', 'Osu',
             '12 Oxford Street', 'GA-123', 4, 1, 30, 'Africa/Accra')
         RETURNING id",
    )
    .bind(org)
    .fetch_one(&pool)
    .await
    .unwrap();
    let listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, nightly_price_minor, currency,
             status, ical_export_token)
         VALUES ($1, $2, 'direct', 'Osu Garden Flat', 95000, 'GHS', 'active', $3)
         RETURNING id",
    )
    .bind(org)
    .bind(property)
    .bind("a".repeat(64))
    .fetch_one(&pool)
    .await
    .unwrap();
    let app = app(state_with_db(pool.clone(), &keys));
    Fixture {
        app,
        pool,
        org,
        owner: token_for(&keys, "g-owner", "owner@guests.test", "Owen Owner"),
        admin: token_for(&keys, "g-admin", "admin@guests.test", "Ada Admin"),
        manager: token_for(&keys, "g-manager", "manager@guests.test", "Mina Manager"),
        support: token_for(&keys, "g-support", "support@guests.test", "Sara Support"),
        cleaner: token_for(&keys, "g-cleaner", "cleaner@guests.test", "Kofi Cleaner"),
        maintenance: token_for(&keys, "g-maint", "maint@guests.test", "Musa Maintenance"),
        owner_id,
        property,
        listing,
        keys,
    }
}

impl Fixture {
    async fn send(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        send(&self.app, method, path, token, Some(self.org), body).await
    }

    async fn list(&self, token: &str, query: &str) -> (StatusCode, Value) {
        self.send(Method::GET, &format!("/guests{query}"), Some(token), None)
            .await
    }

    async fn guest(&self, token: &str, key: &str) -> (StatusCode, Value) {
        self.send(Method::GET, &format!("/guests/{key}"), Some(token), None)
            .await
    }

    async fn restrict(&self, token: &str, key: &str, body: Value) -> (StatusCode, Value) {
        self.send(
            Method::POST,
            &format!("/guests/{key}/restrictions"),
            Some(token),
            Some(body),
        )
        .await
    }

    async fn lift(
        &self,
        token: &str,
        key: &str,
        restriction: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        self.send(
            Method::POST,
            &format!("/guests/{key}/restrictions/{restriction}/lift"),
            Some(token),
            Some(body),
        )
        .await
    }

    async fn verified_guest(&self, sub: &str, email: &str, phone: Option<&str>) -> Uuid {
        let id = insert_user(&self.pool, sub, email, sub).await;
        sqlx::query(
            "UPDATE app.users SET email_verified = true, phone = $2, phone_verified = $3
              WHERE id = $1",
        )
        .bind(id)
        .bind(phone)
        .bind(phone.is_some())
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    fn guest_token(&self, sub: &str, email: &str, phone: Option<&str>) -> String {
        match phone {
            Some(phone) => verified_token(&self.keys, sub, email, sub, phone),
            None => token_for(&self.keys, sub, email, sub),
        }
    }

    async fn restriction_row(&self, id: Uuid) -> (Option<Uuid>, Option<String>, Option<String>) {
        sqlx::query_as(
            "SELECT user_id, email_norm, phone_norm FROM app.guest_restrictions WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

fn ban(reason: &str) -> Value {
    json!({ "kind": "banned", "reason": reason })
}

fn suspension(until_on: &str, reason: &str) -> Value {
    json!({ "kind": "suspended", "untilOn": until_on, "reason": reason })
}

const BOOKING_RESTRICTED: &str =
    "We cannot take a booking request from this account right now. Please contact us.";
const PAYMENT_RESTRICTED: &str = "Please contact us about this booking.";

// ---------------------------------------------------------------------------------------------
// Authorization: every refusal before the positive twins (`data-model.md` §10.8).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn support_cleaner_and_maintenance_are_403_on_every_guests_route(pool: PgPool) {
    let f = fixture(pool).await;
    let guest_id = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{guest_id}");
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-10), &day(-7))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(guest_id)
            .status("checked_out"),
    )
    .await;
    let (status, created) = f
        .restrict(&f.owner, &key, ban("Abusive messages to staff"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let restriction = created["restriction"]["id"].as_str().unwrap().to_owned();

    for (role, token) in [
        ("support", &f.support),
        ("cleaner", &f.cleaner),
        ("maintenance", &f.maintenance),
    ] {
        let (status, body) = f.list(token, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{role} list: {body}");
        assert_eq!(body["error"]["code"], "FORBIDDEN", "{role}");

        let (status, body) = f.guest(token, &key).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{role} detail: {body}");

        let (status, body) = f.restrict(token, &key, ban("Another restriction")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{role} restrict: {body}");

        let (status, body) = f
            .lift(
                token,
                &key,
                &restriction,
                json!({ "reason": "trying to lift" }),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{role} lift: {body}");
    }

    // The positive twin: admin and manager read the same list.
    for token in [&f.owner, &f.admin, &f.manager] {
        let (status, body) = f.list(token, "").await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}

#[sqlx::test]
async fn another_orgs_guest_is_404(pool: PgPool) {
    let f = fixture(pool).await;
    let other_owner = insert_user(&f.pool, "g-other-owner", "other@org.test", "Other Owner").await;
    let other_org = insert_other_org(&f.pool, other_owner, "Other Org").await;
    let other_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Other Home') RETURNING id",
    )
    .bind(other_org)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let other_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Other Home', 'GHS', $3) RETURNING id",
    )
    .bind(other_org)
    .bind(other_property)
    .bind("b".repeat(64))
    .fetch_one(&f.pool)
    .await
    .unwrap();
    insert_stay(
        &f.pool,
        other_org,
        other_property,
        other_listing,
        &Stay::new(&day(10), &day(12)).guest("Foreign Guest", Some("foreign@other.test"), None),
    )
    .await;
    let foreign_key = e_key(&f.pool, "foreign@other.test").await;

    let (status, body) = f.guest(&f.owner, &foreign_key).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    // The storefront list does not include the other org's contact either.
    let (status, body) = f.list(&f.owner, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|guest| guest["id"] != foreign_key),
        "{body}"
    );
}

async fn e_key(pool: &PgPool, email: &str) -> String {
    sqlx::query_scalar("SELECT 'e_' || md5(app.normalise_email($1))")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn p_key(pool: &PgPool, phone: &str) -> String {
    sqlx::query_scalar("SELECT 'p_' || md5(app.normalise_phone($1))")
        .bind(phone)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_storefront_staff_members_key_is_404_on_get_and_422_on_restrict(pool: PgPool) {
    let f = fixture(pool).await;
    let key = format!("u_{}", f.owner_id);

    let (status, body) = f.guest(&f.owner, &key).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    let (status, body) = f.restrict(&f.owner, &key, ban("Should never land")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "staff_member");
}

#[sqlx::test]
async fn a_contact_email_equal_to_a_staff_email_is_422_staff_member(pool: PgPool) {
    let f = fixture(pool).await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-5), &day(-3)).guest("Kofi Cleaner", Some("cleaner@guests.test"), None),
    )
    .await;
    let key = e_key(&f.pool, "cleaner@guests.test").await;

    let (status, body) = f.restrict(&f.owner, &key, ban("Should never land")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "staff_member");
}

#[sqlx::test]
async fn restriction_validation_and_malformed_keys_are_400(pool: PgPool) {
    let f = fixture(pool).await;
    let guest_id = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{guest_id}");

    let cases = [
        json!({ "kind": "suspended", "reason": "No end date" }),
        suspension(&day(0), "Today is not after today"),
        suspension(&day(731), "Too far ahead"),
        json!({ "kind": "banned", "untilOn": day(2), "reason": "A ban has no end" }),
        json!({ "kind": "banned", "untilOn": "", "reason": "A ban has no end" }),
        json!({ "kind": "banned", "reason": "ab" }),
    ];
    for body in cases {
        let (status, response) = f.restrict(&f.owner, &key, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {response}");
        assert_eq!(response["error"]["code"], "VALIDATION_ERROR", "{body}");
    }

    for malformed in [
        "u_not-a-uuid".to_owned(),
        "e_short".to_owned(),
        "p_0123456789ABCDEF0123456789ABCDEF".to_owned(),
        "nope".to_owned(),
    ] {
        let (status, body) = f.guest(&f.owner, &malformed).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed}: {body}");
        let (status, body) = f.restrict(&f.owner, &malformed, ban("Bad key")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed}: {body}");
    }

    // The positive twin: tomorrow is a valid suspension end.
    let (status, body) = f
        .restrict(&f.owner, &key, suspension(&day(1), "Payment dispute"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["restriction"]["kind"], "suspended");
    assert_eq!(body["restriction"]["untilOn"], day(1));
    assert_eq!(body["restriction"]["reason"], "Payment dispute");
    assert_eq!(body["restriction"]["active"], true);
    assert_eq!(
        body["restriction"]["createdBy"]["userId"],
        f.owner_id.to_string()
    );
    assert_eq!(body["restriction"]["createdBy"]["name"], "Owen Owner");
}

#[sqlx::test]
async fn a_second_active_restriction_is_409_and_lifting_a_lifted_one_is_422(pool: PgPool) {
    let f = fixture(pool).await;
    let guest_id = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{guest_id}");

    let (status, created) = f.restrict(&f.owner, &key, ban("First ban")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let restriction = created["restriction"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["restriction"]["active"], true);
    assert!(created["affectedBookings"].is_array());

    let (status, body) = f.restrict(&f.owner, &key, ban("Second ban")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "CONFLICT");

    let (status, lifted) = f
        .lift(
            &f.owner,
            &key,
            &restriction,
            json!({ "reason": "Resolved" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lifted}");
    assert_eq!(lifted["active"], false);
    assert_eq!(lifted["liftReason"], "Resolved");
    assert!(lifted["liftedAt"].is_string());
    assert_eq!(lifted["liftedBy"]["userId"], f.owner_id.to_string());

    let (status, body) = f
        .lift(&f.owner, &key, &restriction, json!({ "reason": "Again" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "invalid_transition");

    // An id outside this guest's set is 404.
    let (status, body) = f
        .lift(
            &f.owner,
            &key,
            &Uuid::new_v4().to_string(),
            json!({ "reason": "Nope" }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

    // Both actions are audited with the contract's `changes.after`.
    type AuditRow = (String, String, String, Option<String>, Option<Uuid>);
    let audits: Vec<AuditRow> = sqlx::query_as(
        "SELECT action, entity_type, changes->'after'->>'kind',
                changes->'after'->>'guestKey', actor_user_id
           FROM app.audit_log
          WHERE action IN ('guest.restrict', 'guest.lift')
          ORDER BY created_at, id",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 2, "{audits:?}");
    assert_eq!(audits[0].0, "guest.restrict");
    assert_eq!(audits[0].1, "guest_restriction");
    assert_eq!(audits[0].2, "banned");
    assert_eq!(audits[0].3.as_deref(), Some(key.as_str()));
    assert_eq!(audits[0].4, Some(f.owner_id));
    assert_eq!(audits[1].0, "guest.lift");
    assert_eq!(audits[1].2, "banned");
    assert_eq!(audits[1].3.as_deref(), Some(key.as_str()));
    assert_eq!(audits[1].4, Some(f.owner_id));
    let until: Option<String> = sqlx::query_scalar(
        "SELECT changes->'after'->>'untilOn' FROM app.audit_log
          WHERE action = 'guest.restrict'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(until, None, "a ban's untilOn is null in the audit row");
}

// ---------------------------------------------------------------------------------------------
// Identity, list and detail.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_list_merges_verified_contacts_and_excludes_staff_ical_and_other_orgs(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-17))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(ama)
            .status("checked_out"),
    )
    .await;
    // An unlinked manual row with Ama's verified email belongs to the same u_ key.
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-10), &day(-8))
            .guest("Ama (old)", Some("AMA@guests.test"), None)
            .status("checked_out"),
    )
    .await;
    // An iCal row without a contact is listed nowhere.
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(30), &day(32))
            .guest("Airbnb guest", None, None)
            .ical("ical-1"),
    )
    .await;
    // An unverified user does not claim the email row; it becomes an e_ contact.
    let unverified = insert_user(
        &f.pool,
        "g-unverified",
        "unverified@guests.test",
        "Uma Unverified",
    )
    .await;
    sqlx::query("UPDATE app.users SET email_verified = false WHERE id = $1")
        .bind(unverified)
        .execute(&f.pool)
        .await
        .unwrap();
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-5), &day(-4))
            .guest("Uma Unverified", Some("unverified@guests.test"), None)
            .status("checked_out"),
    )
    .await;

    let (status, body) = f.list(&f.owner, "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let guests = body["data"].as_array().unwrap();
    let ama_key = format!("u_{ama}");
    let ama_row = guests.iter().find(|g| g["id"] == ama_key).unwrap();
    assert_eq!(ama_row["kind"], "registered");
    assert_eq!(ama_row["name"], "g-ama");
    assert_eq!(ama_row["email"], "ama@guests.test");
    assert_eq!(ama_row["emailVerified"], true);
    assert_eq!(ama_row["phone"], "+233241234567");
    assert_eq!(ama_row["phoneVerified"], true);
    assert_eq!(ama_row["bookings"], 2, "linked + verified-email row");
    assert_eq!(ama_row["completedStays"], 2);
    assert_eq!(ama_row["restriction"], Value::Null);
    assert!(ama_row["likelihood"]["score"].is_i64());

    // The unverified account is listed with no bookings; the email row is a separate contact key.
    let unverified_key = format!("u_{unverified}");
    let unverified_row = guests.iter().find(|g| g["id"] == unverified_key).unwrap();
    assert_eq!(unverified_row["bookings"], 0);
    let contact_key = e_key(&f.pool, "unverified@guests.test").await;
    let contact_row = guests.iter().find(|g| g["id"] == contact_key).unwrap();
    assert_eq!(contact_row["kind"], "contact");
    assert_eq!(contact_row["bookings"], 1);
    assert_eq!(contact_row["emailVerified"], false);
    assert_eq!(contact_row["name"], "Uma Unverified");

    // No u_ key for any staff member, and the iCal row made no guest.
    assert!(
        guests
            .iter()
            .all(|g| g["id"] != format!("u_{}", f.owner_id)),
        "staff are never guests: {body}"
    );
    assert_eq!(guests.len(), 3, "{body}");
}

#[sqlx::test]
async fn the_internal_bootstrap_identity_is_not_a_guest_but_registered_guests_remain(pool: PgPool) {
    let f = fixture(pool).await;
    let bootstrap = insert_user(
        &f.pool,
        "system:bootstrap",
        "system@ebaarhomes.invalid",
        "Ebaar Homes bootstrap",
    )
    .await;
    let registered = insert_user(
        &f.pool,
        "g-registered-guest",
        "registered@guests.test",
        "Registered Guest",
    )
    .await;

    let (status, body) = f.list(&f.owner, "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let guests = body["data"].as_array().unwrap();
    let bootstrap_key = format!("u_{bootstrap}");
    let registered_key = format!("u_{registered}");
    assert!(
        guests.iter().all(|guest| guest["id"] != bootstrap_key),
        "the internal bootstrap actor must not appear in guest results: {body}"
    );
    assert_eq!(guests.len(), 1, "{body}");
    assert_eq!(guests[0]["id"], registered_key);
    assert_eq!(guests[0]["kind"], "registered");

    let (status, body) = f.guest(&f.owner, &bootstrap_key).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let (status, body) = f.guest(&f.owner, &registered_key).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], registered_key);
}

#[sqlx::test]
async fn search_status_sort_and_cursor_paging_follow_the_contract(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-30), &day(-28))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(ama)
            .status("checked_out")
            .paid(100_000, "GHS"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest("Percent%Guest", Some("percent@guests.test"), None)
            .status("checked_out"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-15), &day(-14))
            .guest("Dollar Guest", Some("dollar@guests.test"), None)
            .status("checked_out")
            .paid(900_000, "USD"),
    )
    .await;

    // q matches name, email and phone, case-insensitively; % and _ are literal.
    let (status, body) = f.list(&f.owner, "?q=AMA%40GUESTS.TEST").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    let (status, body) = f.list(&f.owner, "?q=%2B233241234567").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"].as_array().unwrap().len(),
        1,
        "phone match: {body}"
    );
    let (_, body) = f.list(&f.owner, "?q=%25").await;
    assert_eq!(
        body["data"].as_array().unwrap().len(),
        1,
        "literal percent: {body}"
    );
    assert_eq!(body["data"][0]["name"], "Percent%Guest");

    // sort=spend uses the storefront default currency only: the USD spender does not outrank GHS.
    let (status, body) = f.list(&f.owner, "?sort=spend").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let keys: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|guest| guest["id"].as_str().unwrap())
        .collect();
    assert_eq!(keys[0], format!("u_{ama}"), "{body}");
    assert!(keys[1].starts_with("e_") && keys[2].starts_with("e_"));

    // sort=bookings orders by booking count, then key.
    let (status, body) = f.list(&f.owner, "?sort=bookings&limit=2").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    assert!(body["nextCursor"].is_string());

    // Follow the cursor to the end: every guest once, no duplicates.
    let mut seen: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|guest| guest["id"].as_str().unwrap().to_owned())
        .collect();
    let mut cursor = body["nextCursor"].as_str().unwrap().to_owned();
    loop {
        let (status, page) = f
            .list(&f.owner, &format!("?sort=bookings&limit=2&cursor={cursor}"))
            .await;
        assert_eq!(status, StatusCode::OK, "{page}");
        for guest in page["data"].as_array().unwrap() {
            seen.push(guest["id"].as_str().unwrap().to_owned());
        }
        match page["nextCursor"].as_str() {
            Some(next) => cursor = next.to_owned(),
            None => break,
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3, "{seen:?}");

    // The default sort (last_seen) pages the same way.
    let (status, page) = f.list(&f.owner, "?limit=1").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["data"].as_array().unwrap().len(), 1);
    assert!(page["nextCursor"].is_string());
    let (status, next) = f
        .list(
            &f.owner,
            &format!("?limit=2&cursor={}", page["nextCursor"].as_str().unwrap()),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{next}");
    assert!(
        next["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|guest| guest["id"] != page["data"][0]["id"])
    );

    // status=restricted lists only the banned guest.
    let (status, _) = f
        .restrict(&f.owner, &format!("u_{ama}"), ban("Chargeback fraud"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, body) = f.list(&f.owner, "?status=restricted").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], format!("u_{ama}"));
    assert_eq!(body["data"][0]["restriction"]["kind"], "banned");
    let (status, body) = f.list(&f.owner, "?status=active").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn a_detail_returns_exactly_the_contract_stats(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let second_property: Uuid = sqlx::query_scalar(
        "INSERT INTO app.properties (org_id, name) VALUES ($1, 'Labadi Beach House') RETURNING id",
    )
    .bind(f.org)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let second_listing: Uuid = sqlx::query_scalar(
        "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
         VALUES ($1, $2, 'direct', 'Labadi', 'GHS', $3) RETURNING id",
    )
    .bind(f.org)
    .bind(second_property)
    .bind("c".repeat(64))
    .fetch_one(&f.pool)
    .await
    .unwrap();

    let stay_1 = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-60), &day(-57))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(ama)
            .status("checked_out")
            .paid(285_000, "GHS"),
    )
    .await;
    let stay_2 = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-40), &day(-38))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .status("checked_out")
            .paid(190_000, "GHS"),
    )
    .await;
    let stay_3 = insert_stay(
        &f.pool,
        f.org,
        second_property,
        second_listing,
        &Stay::new(&day(-20), &day(-17))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .status("checked_out")
            .paid(285_000, "GHS"),
    )
    .await;
    // Cancelled by the guest, an expired hold, a staff cancellation and an upcoming stay.
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-15), &day(-14))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .cancelled(Some("guest"), ""),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-12), &day(-11))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .booking_ref("EB-GE06EX")
            .cancelled(Some("system"), "hold_expired"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-9), &day(-8))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .cancelled(Some("staff"), "Dates changed"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(10), &day(13))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .status("confirmed"),
    )
    .await;
    // The second property has two completed stays (the tie goes to the most recent).
    insert_stay(
        &f.pool,
        f.org,
        second_property,
        second_listing,
        &Stay::new(&day(-5), &day(-3))
            .guest("Ama Mensah", Some("ama@guests.test"), None)
            .user(ama)
            .status("checked_out"),
    )
    .await;

    // A processed refund on the first stay.
    let attempt: Uuid = sqlx::query_scalar(
        "INSERT INTO app.payment_attempts
             (org_id, reservation_id, reference, amount_minor, currency, status, paid_at)
         VALUES ($1, $2, 'PAY-TEST-GE06', 285000, 'GHS', 'paid', now())
         RETURNING id",
    )
    .bind(f.org)
    .bind(stay_1)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.payment_refunds
             (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
              status, processed_at)
         VALUES ($1, $2, $3, 900001, 50000, 'GHS', 'processed', now())",
    )
    .bind(f.org)
    .bind(stay_1)
    .bind(attempt)
    .execute(&f.pool)
    .await
    .unwrap();

    // Two reviews given, average 4.5.
    insert_review(&f.pool, f.org, f.property, stay_2, ama, 5).await;
    insert_review(&f.pool, f.org, f.property, stay_3, ama, 4).await;
    // One linked chat conversation.
    let visitor: Uuid = sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash) VALUES ($1, $2) RETURNING id",
    )
    .bind(f.org)
    .bind(format!(
        "{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    ))
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let conversation: Uuid = sqlx::query_scalar(
        "INSERT INTO app.chat_conversations (org_id, visitor_id, guest_user_id, status)
         VALUES ($1, $2, $3, 'open') RETURNING id",
    )
    .bind(f.org)
    .bind(visitor)
    .bind(ama)
    .fetch_one(&f.pool)
    .await
    .unwrap();

    let (status, body) = f.guest(&f.owner, &format!("u_{ama}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], format!("u_{ama}"));
    assert_eq!(body["bookings"], 7, "expired holds are excluded: {body}");
    assert_eq!(body["completedStays"], 4);
    assert_eq!(body["upcoming"], 1);
    assert_eq!(body["lastStayOn"], day(-3));
    assert_eq!(body["stats"]["nights"], 3 + 2 + 3 + 2);
    assert_eq!(body["stats"]["cancellations"]["byGuest"], 1);
    assert_eq!(body["stats"]["cancellations"]["byStaff"], 1);
    assert_eq!(body["stats"]["cancellations"]["expired"], 1);
    // GHS 760000 paid, less the 50000 refund; USD never enters the default-currency spend.
    assert_eq!(
        body["stats"]["paidSpend"],
        json!([{ "currency": "GHS", "amountMinor": 710000 }])
    );
    assert_eq!(
        body["stats"]["refunded"],
        json!([{ "currency": "GHS", "amountMinor": 50000 }])
    );
    assert_eq!(body["stats"]["ratingsGiven"]["count"], 2);
    assert_eq!(body["stats"]["ratingsGiven"]["average"], 4.5);
    assert_eq!(
        body["stats"]["favouriteProperty"]["id"],
        second_property.to_string()
    );
    assert_eq!(body["stats"]["favouriteProperty"]["stays"], 2);
    assert!(
        body["firstSeenAt"]
            .as_str()
            .is_some_and(|at| !at.is_empty())
    );
    assert!(body["lastSeenAt"].as_str().is_some_and(|at| !at.is_empty()));
    assert!(body["firstSeenAt"].as_str().unwrap() <= body["lastSeenAt"].as_str().unwrap());
    assert_eq!(body["restrictions"], json!([]));
    assert_eq!(body["likelihood"]["estimate"], true);
    assert!(body["likelihood"]["score"].as_i64().unwrap() > 0);
    let reasons = body["likelihood"]["reasons"].as_array().unwrap();
    assert!(
        reasons
            .iter()
            .any(|reason| reason["code"] == "stayed_before")
    );
    assert!(
        reasons
            .iter()
            .any(|reason| reason["code"] == "rated_highly")
    );
    let reservations = body["reservations"].as_array().unwrap();
    assert_eq!(
        reservations.len(),
        8,
        "cancelled and expired rows stay visible"
    );
    assert_eq!(reservations[0]["checkIn"], day(10), "newest check-in first");
    let conversations = body["conversations"].as_array().unwrap();
    assert_eq!(conversations.len(), 1, "{body}");
    assert_eq!(conversations[0]["id"], conversation.to_string());
    assert_eq!(conversations[0]["status"], "open");
    assert!(conversations[0]["lastMessageAt"].is_string());
}

async fn insert_review(
    pool: &PgPool,
    org: Uuid,
    property: Uuid,
    reservation: Uuid,
    guest_user_id: Uuid,
    overall: i16,
) -> Uuid {
    let request: Uuid = sqlx::query_scalar(
        "INSERT INTO app.review_requests
             (org_id, reservation_id, kind, token_hash, requested_by, expires_at)
         VALUES ($1, $2, 'manual', $3, $4, now() + interval '30 days')
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(format!(
        "{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    ))
    .bind(guest_user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO app.reviews
             (org_id, reservation_id, property_id, request_id, guest_user_id, display_name,
              overall, cleanliness, accuracy, communication, location, value, comment, stay_month)
         VALUES ($1, $2, $3, $4, $5, 'Ama', $6, $6, $6, $6, $6, $6, 'Lovely stay', date_trunc('month', current_date)::date)
         RETURNING id",
    )
    .bind(org)
    .bind(reservation)
    .bind(property)
    .bind(request)
    .bind(guest_user_id)
    .bind(overall)
    .fetch_one(pool)
    .await
    .unwrap()
}

// ---------------------------------------------------------------------------------------------
// Spill-over: a restriction stores only contacts the guest proved (`data-model.md` §10.3 S4).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn restricting_a_registered_guest_with_unverified_contacts_stores_only_the_user_id(
    pool: PgPool,
) {
    let f = fixture(pool).await;
    let ama = insert_user(&f.pool, "g-ama", "ama@guests.test", "g-ama").await;
    sqlx::query("UPDATE app.users SET email_verified = false, phone = '+233241234567', phone_verified = false WHERE id = $1")
        .bind(ama)
        .execute(&f.pool)
        .await
        .unwrap();
    let key = format!("u_{ama}");

    let (status, created) = f
        .restrict(&f.owner, &key, ban("Unverified contacts are not stored"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["restriction"]["id"].as_str().unwrap().to_owned();
    let restriction = Uuid::parse_str(&id).unwrap();
    let (user_id, email_norm, phone_norm) = f.restriction_row(restriction).await;
    assert_eq!(user_id, Some(ama));
    assert_eq!(email_norm, None, "an unverified email is not stored");
    assert_eq!(phone_norm, None, "an unverified phone is not stored");

    // The account later moves away from that email; another person proves it. No spill-over.
    sqlx::query("UPDATE app.users SET email = 'moved@guests.test' WHERE id = $1")
        .bind(ama)
        .execute(&f.pool)
        .await
        .unwrap();
    f.verified_guest("g-new", "ama@guests.test", None).await;
    let token = f.guest_token("g-new", "ama@guests.test", None);
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

#[sqlx::test]
async fn contact_restrictions_store_only_their_own_contact(pool: PgPool) {
    let f = fixture(pool).await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest(
                "Email Contact",
                Some("contact@guests.test"),
                Some("+233209990001"),
            )
            .status("checked_out"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-10), &day(-8))
            .guest("Phone Contact", None, Some("+233209990002"))
            .status("checked_out"),
    )
    .await;

    let email_key = e_key(&f.pool, "contact@guests.test").await;
    let (status, created) = f
        .restrict(&f.owner, &email_key, ban("Email contact ban"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = Uuid::parse_str(created["restriction"]["id"].as_str().unwrap()).unwrap();
    let (user_id, email_norm, phone_norm) = f.restriction_row(id).await;
    assert_eq!(user_id, None);
    assert_eq!(email_norm.as_deref(), Some("contact@guests.test"));
    assert_eq!(phone_norm, None, "an e_ key stores no phone");

    let phone_key = p_key(&f.pool, "+233209990002").await;
    let (status, created) = f
        .restrict(&f.owner, &phone_key, ban("Phone contact ban"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = Uuid::parse_str(created["restriction"]["id"].as_str().unwrap()).unwrap();
    let (user_id, email_norm, phone_norm) = f.restriction_row(id).await;
    assert_eq!(user_id, None);
    assert_eq!(email_norm, None);
    assert_eq!(phone_norm.as_deref(), Some("+233209990002"));
}

// ---------------------------------------------------------------------------------------------
// Evasion: the caller side may be unverified (`data-model.md` §10.3).
// ---------------------------------------------------------------------------------------------

fn booking_body(check_in: &str, check_out: &str, contact_phone: Option<&str>) -> Value {
    let mut body = json!({
        "propertySlug": "osu-garden-flat",
        "checkIn": check_in,
        "checkOut": check_out,
        "guestCount": 2,
        "guestName": "Ama Mensah",
        "notes": "",
        "idempotencyKey": Uuid::new_v4(),
    });
    if let Some(phone) = contact_phone {
        body["contactPhone"] = json!(phone);
    }
    body
}

async fn book(
    f: &Fixture,
    token: &str,
    check_in: &str,
    check_out: &str,
    contact_phone: Option<&str>,
) -> (StatusCode, Value) {
    send(
        &f.app,
        Method::POST,
        "/guest/bookings",
        Some(token),
        None,
        Some(booking_body(check_in, check_out, contact_phone)),
    )
    .await
}

#[sqlx::test]
async fn a_banned_contact_cannot_evade_with_a_new_account_or_a_contact_phone(pool: PgPool) {
    let f = fixture(pool).await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-30), &day(-28))
            .guest("Email Contact", Some("banned@guests.test"), None)
            .status("checked_out"),
    )
    .await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest("Phone Contact", None, Some("+233209990010"))
            .status("checked_out"),
    )
    .await;
    let email_key = e_key(&f.pool, "banned@guests.test").await;
    let phone_key = p_key(&f.pool, "+233209990010").await;
    let (status, _) = f.restrict(&f.owner, &email_key, ban("Chargeback")).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = f.restrict(&f.owner, &phone_key, ban("Chargeback")).await;
    assert_eq!(status, StatusCode::CREATED);

    // A new account types the banned email, unverified on the new account: refused.
    insert_user(&f.pool, "g-evade-email", "banned@guests.test", "New Person").await;
    let email_token =
        unverified_token_for(&f.keys, "g-evade-email", "banned@guests.test", "New Person");
    let (status, body) = book(&f, &email_token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "BUSINESS_RULE");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
    assert_eq!(body["error"]["message"], BOOKING_RESTRICTED);

    // A new account with the banned phone (email unrelated, phone unverified on it): refused.
    let phone_token = unverified_phone_token_for(
        &f.keys,
        "g-evade-phone",
        "someone-else@guests.test",
        "+233209990010",
    );
    let (status, body) = book(&f, &phone_token, &day(45), &day(47), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
    assert_eq!(body["error"]["message"], BOOKING_RESTRICTED);

    // A clean account that types the banned phone as contactPhone: refused.
    f.verified_guest("g-clean", "clean@guests.test", None).await;
    let clean = f.guest_token("g-clean", "clean@guests.test", None);
    let (status, body) = book(&f, &clean, &day(50), &day(52), Some("+233209990010")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");

    // Without the banned contactPhone the same account books normally.
    let (status, body) = book(&f, &clean, &day(50), &day(52), Some("+233209990099")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");

    // A registered guest's verified phone also stops a new account that only shares that phone.
    let registered = f
        .verified_guest("g-reg", "reg@guests.test", Some("+233209990040"))
        .await;
    let (status, _) = f
        .restrict(&f.owner, &format!("u_{registered}"), ban("Registered ban"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let shared_phone = unverified_phone_token_for(
        &f.keys,
        "g-reg-evade",
        "new-reg@guests.test",
        "+233209990040",
    );
    let (status, body) = book(&f, &shared_phone, &day(55), &day(57), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
}

#[sqlx::test]
async fn an_expired_suspension_stops_blocking_and_lifting_a_ban_unblocks(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{ama}");

    // A suspension that ended today is inactive: booking works.
    sqlx::query(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, user_id, kind, until_on, reason, created_by)
         VALUES ($1, $2, $3, 'suspended', current_date, 'Ended today', $4)",
    )
    .bind(f.org)
    .bind(&key)
    .bind(ama)
    .bind(f.owner_id)
    .execute(&f.pool)
    .await
    .unwrap();
    let token = f.guest_token("g-ama", "ama@guests.test", Some("+233241234567"));
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");

    // Creating a new restriction closes the expired suspension first (lift_reason = expired).
    let (status, created) = f.restrict(&f.owner, &key, ban("New ban")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let expired: (String, Option<String>) = sqlx::query_as(
        "SELECT lift_reason, lifted_by::text FROM app.guest_restrictions
          WHERE org_id = $1 AND guest_key = $2 AND lift_reason = 'expired'",
    )
    .bind(f.org)
    .bind(&key)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(expired.0, "expired");
    assert_eq!(expired.1, Some(f.owner_id.to_string()));
    let ban_id = created["restriction"]["id"].as_str().unwrap().to_owned();

    let (status, body) = book(&f, &token, &day(45), &day(47), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["message"], BOOKING_RESTRICTED);

    let (status, lifted) = f
        .lift(
            &f.owner,
            &key,
            &ban_id,
            json!({ "reason": "Paid the balance" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lifted}");

    let (status, body) = book(&f, &token, &day(50), &day(52), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

// ---------------------------------------------------------------------------------------------
// The restriction set spans keys (`data-model.md` §10.3).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_ban_made_on_an_email_contact_stays_with_the_person_after_they_register(pool: PgPool) {
    let f = fixture(pool).await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest("Set Guest", Some("set@guests.test"), None)
            .status("checked_out"),
    )
    .await;
    let email_key = e_key(&f.pool, "set@guests.test").await;
    let (status, created) = f
        .restrict(&f.owner, &email_key, ban("Damaged the flat"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let restriction = created["restriction"]["id"].as_str().unwrap().to_owned();

    // The contact registers and verifies the email.
    let user = f.verified_guest("g-set", "set@guests.test", None).await;
    let user_key = format!("u_{user}");

    let (status, detail) = f.guest(&f.owner, &user_key).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["restriction"]["kind"], "banned");
    assert_eq!(detail["restrictions"].as_array().unwrap().len(), 1);
    assert_eq!(detail["likelihood"]["score"], 0);
    assert_eq!(detail["likelihood"]["level"], "low");
    assert_eq!(
        detail["likelihood"]["reasons"].as_array().unwrap().len(),
        1,
        "the restricted override replaces the reasons"
    );
    assert_eq!(detail["likelihood"]["reasons"][0]["code"], "restricted");

    let (status, list) = f.list(&f.owner, "?status=restricted").await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(
        list["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|guest| guest["id"] == user_key)
    );

    // A second active restriction through the u_ route is 409.
    let (status, body) = f.restrict(&f.owner, &user_key, ban("Second")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // Lifting through the u_ route succeeds even though the row was created under e_.
    let (status, lifted) = f
        .lift(
            &f.owner,
            &user_key,
            &restriction,
            json!({ "reason": "Settled" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lifted}");
    let (status, detail) = f.guest(&f.owner, &user_key).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["restriction"], Value::Null);

    // The registered person can book again through the same email.
    let token = f.guest_token("g-set", "set@guests.test", None);
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

#[sqlx::test]
async fn a_ban_made_on_a_phone_contact_stays_with_the_person_after_they_register(pool: PgPool) {
    let f = fixture(pool).await;
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest("Phone Guest", None, Some("+233209990020"))
            .status("checked_out"),
    )
    .await;
    let phone_key = p_key(&f.pool, "+233209990020").await;
    let (status, created) = f.restrict(&f.owner, &phone_key, ban("No shows")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let restriction = created["restriction"]["id"].as_str().unwrap().to_owned();

    let user = f
        .verified_guest("g-phone", "phone-guest@guests.test", Some("+233209990020"))
        .await;
    let user_key = format!("u_{user}");
    let (status, detail) = f.guest(&f.owner, &user_key).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["restriction"]["kind"], "banned");

    let (status, body) = f.restrict(&f.owner, &user_key, ban("Second")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    let (status, lifted) = f
        .lift(
            &f.owner,
            &user_key,
            &restriction,
            json!({ "reason": "Settled" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lifted}");

    let token = f.guest_token("g-phone", "phone-guest@guests.test", Some("+233209990020"));
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

#[sqlx::test]
async fn an_unverified_matching_email_shows_nothing_and_two_rows_show_the_ban(pool: PgPool) {
    let f = fixture(pool).await;
    // An e_ ban on an email the account has never verified: it is not in the u_ set.
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-20), &day(-18))
            .guest("Hidden Contact", Some("hidden@guests.test"), None)
            .status("checked_out"),
    )
    .await;
    let email_key = e_key(&f.pool, "hidden@guests.test").await;
    let (status, _) = f.restrict(&f.owner, &email_key, ban("Hidden")).await;
    assert_eq!(status, StatusCode::CREATED);

    let hidden = insert_user(&f.pool, "g-hidden", "hidden@guests.test", "g-hidden").await;
    sqlx::query("UPDATE app.users SET email_verified = false WHERE id = $1")
        .bind(hidden)
        .execute(&f.pool)
        .await
        .unwrap();
    let hidden_key = format!("u_{hidden}");
    let (status, detail) = f.guest(&f.owner, &hidden_key).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["restriction"], Value::Null);
    assert_eq!(detail["restrictions"], json!([]));
    assert!(
        !detail["likelihood"]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason["code"] == "restricted")
    );

    // Two active rows for one verified person: the summary shows the ban, then the suspension.
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let ama_key = format!("u_{ama}");
    let suspended_email = e_key(&f.pool, "ama@guests.test").await;
    let banned_phone = p_key(&f.pool, "+233241234567").await;
    sqlx::query(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, email_norm, kind, until_on, reason, created_by)
         VALUES ($1, $2, 'ama@guests.test', 'suspended', current_date + 5, 'Suspension', $3)",
    )
    .bind(f.org)
    .bind(&suspended_email)
    .bind(f.owner_id)
    .execute(&f.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, phone_norm, kind, reason, created_by)
         VALUES ($1, $2, '+233241234567', 'banned', 'Ban wins', $3)",
    )
    .bind(f.org)
    .bind(&banned_phone)
    .bind(f.owner_id)
    .execute(&f.pool)
    .await
    .unwrap();

    let (status, summary) = f.list(&f.owner, "?q=ama%40guests.test").await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    let row = summary["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|guest| guest["id"] == ama_key)
        .unwrap();
    assert_eq!(row["restriction"]["kind"], "banned");
    let ban_id = row["restriction"]["id"].as_str().unwrap().to_owned();

    let (status, lifted) = f
        .lift(
            &f.owner,
            &ama_key,
            &ban_id,
            json!({ "reason": "Ban settled" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lifted}");
    let (status, summary) = f.guest(&f.owner, &ama_key).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["restriction"]["kind"], "suspended");
}

// ---------------------------------------------------------------------------------------------
// Payment effects and the staff `guestRestriction` (`api.md` §22.4).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_ban_blocks_payment_but_a_suspension_does_not(pool: PgPool) {
    let f = fixture_with_paystack(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let stay = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(20), &day(22))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(ama)
            .booking_ref("EB-GE06AB")
            .paid(285_000, "GHS"),
    )
    .await;
    sqlx::query(
        "UPDATE app.reservations
            SET payment_status = 'awaiting_payment', payment_amount_minor = NULL,
                payment_currency = NULL, total_minor = 285000, currency = 'GHS'
          WHERE id = $1",
    )
    .bind(stay)
    .execute(&f.pool)
    .await
    .unwrap();
    let key = format!("u_{ama}");
    let token = f.guest_token("g-ama", "ama@guests.test", Some("+233241234567"));

    let (status, created) = f.restrict(&f.owner, &key, ban("Chargeback")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let ban_id = created["restriction"]["id"].as_str().unwrap().to_owned();

    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings/EB-GE06AB/pay",
        Some(&token),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
    assert_eq!(body["error"]["message"], PAYMENT_RESTRICTED);
    let (status, body) = send(
        &f.app,
        Method::GET,
        "/guest/bookings/EB-GE06AB",
        Some(&token),
        None,
        None,
    )
    .await;
    assert_eq!(body["status"], "confirmed", "{body}");
    assert_eq!(status, StatusCode::OK);
    assert!(
        !body.to_string().contains("guestRestriction"),
        "a guest response never carries the restriction"
    );

    // Lifting the ban and suspending instead lets the payment start; nothing is cancelled.
    let (status, _) = f
        .lift(
            &f.owner,
            &key,
            &ban_id,
            json!({ "reason": "Chargeback settled" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = f
        .restrict(&f.owner, &key, suspension(&day(7), "Card fraud review"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, started) = send(
        &f.app,
        Method::POST,
        "/guest/bookings/EB-GE06AB/pay",
        Some(&token),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(
        started["authorizationUrl"],
        "https://checkout.paystack.com/test"
    );
    let (status, after) = send(
        &f.app,
        Method::GET,
        "/guest/bookings/EB-GE06AB",
        Some(&token),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after["status"], "confirmed");
    let attempts: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.payment_attempts WHERE reservation_id = $1")
            .bind(stay)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(attempts, 1);
}

#[sqlx::test]
async fn a_banned_booking_phone_blocks_payment_for_another_account(pool: PgPool) {
    let f = fixture_with_paystack(pool).await;
    let banned_phone = "+233201112223";

    // The phone exists as a contact through a contact stay.
    insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(5), &day(7))
            .guest("Kojo Contact", None, Some(banned_phone))
            .paid(190_000, "GHS"),
    )
    .await;
    let key = p_key(&f.pool, banned_phone).await;
    let (status, created) = f.restrict(&f.owner, &key, ban("No-show")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    // A different, clean account books with that phone typed as the contact phone.
    let kofi = f.verified_guest("g-kofi", "kofi@guests.test", None).await;
    let stay = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(20), &day(22))
            .guest("Kofi Mensah", Some("kofi@guests.test"), Some(banned_phone))
            .user(kofi)
            .booking_ref("EB-GE06PC")
            .paid(285_000, "GHS"),
    )
    .await;
    sqlx::query(
        "UPDATE app.reservations
            SET payment_status = 'awaiting_payment', payment_amount_minor = NULL,
                payment_currency = NULL, total_minor = 285000, currency = 'GHS'
          WHERE id = $1",
    )
    .bind(stay)
    .execute(&f.pool)
    .await
    .unwrap();
    let token = f.guest_token("g-kofi", "kofi@guests.test", None);
    let (status, body) = send(
        &f.app,
        Method::POST,
        "/guest/bookings/EB-GE06PC/pay",
        Some(&token),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
    assert_eq!(body["error"]["message"], PAYMENT_RESTRICTED);
}

async fn fixture_with_paystack(pool: PgPool) -> Fixture {
    use superhost::crypto::{Aad, EncryptionKey, SecretMap};
    use superhost::features::integrations::ProviderEndpoints;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let mut f = fixture(pool).await;
    let key = EncryptionKey::from_bytes([0x3c; 32]);
    let secrets = SecretMap::from_pairs([("testApiKey", "sk_test_1234567890abcdef")]);
    let sealed = key
        .seal_secrets(&secrets, &Aad::provider_settings(f.org, "paystack"))
        .unwrap();
    sqlx::query(
        "INSERT INTO app.provider_settings
             (org_id, provider, status, config, secret_ciphertext, secret_nonce)
         VALUES ($1, 'paystack', 'active', '{\"mode\":\"test\"}', $2, $3)",
    )
    .bind(f.org)
    .bind(sealed.ciphertext())
    .bind(sealed.nonce().as_slice())
    .execute(&f.pool)
    .await
    .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = vec![0_u8; 16_384];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let line = request.lines().next().unwrap_or_default();
            let body = request.split("\r\n\r\n").nth(1).unwrap_or("{}");
            let payload: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let answer = if line.starts_with("POST /transaction/initialize") {
                let reference = payload["reference"].as_str().unwrap_or("");
                json!({ "status": true, "message": "ok", "data": {
                    "authorization_url": "https://checkout.paystack.com/test",
                    "access_code": "test-access",
                    "reference": reference,
                }})
            } else {
                json!({ "status": true, "message": "ok", "data": [] })
            };
            let text = answer.to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                text.len(),
                text
            );
            let _ = stream.write_all(response.as_bytes()).await;
        }
    });
    let endpoints = ProviderEndpoints {
        plunk: base.clone(),
        appstract_sms: base.clone(),
        onesignal: base.clone(),
        paystack: base,
    };
    f.app = app(state_with_db(f.pool.clone(), &f.keys)
        .with_encryption_key(Some(key))
        .with_provider_endpoints(endpoints)
        .with_app_env("test"));
    f
}

#[sqlx::test]
async fn staff_views_and_the_dashboard_carry_the_restriction_and_guests_never_do(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let other = f
        .verified_guest("g-other", "other@guests.test", Some("+233241234568"))
        .await;
    let arriving = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(0), &day(2))
            .guest("Ama Mensah", Some("ama@guests.test"), Some("+233241234567"))
            .user(ama)
            .status("confirmed"),
    )
    .await;
    let departing = insert_stay(
        &f.pool,
        f.org,
        f.property,
        f.listing,
        &Stay::new(&day(-3), &day(0))
            .guest(
                "Other Guest",
                Some("other@guests.test"),
                Some("+233241234568"),
            )
            .user(other)
            .status("checked_in"),
    )
    .await;
    let (status, created) = f
        .restrict(&f.owner, &format!("u_{ama}"), ban("Chargeback"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = f
        .restrict(
            &f.owner,
            &format!("u_{other}"),
            suspension(&day(3), "Review"),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    // The ban response lists the guest's upcoming non-cancelled stay for staff to review.
    let affected = created["affectedBookings"].as_array().unwrap();
    assert_eq!(affected.len(), 1, "{created}");
    assert_eq!(affected[0]["id"], arriving.to_string());
    assert_eq!(affected[0]["checkIn"], day(0));
    assert_eq!(affected[0]["status"], "confirmed");
    assert_eq!(affected[0]["bookingRef"], Value::Null);

    let (status, reservation) = f
        .send(
            Method::GET,
            &format!("/reservations/{arriving}"),
            Some(&f.owner),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reservation}");
    assert_eq!(reservation["guestRestriction"], "banned");
    let (status, reservation) = f
        .send(
            Method::GET,
            &format!("/reservations/{departing}"),
            Some(&f.owner),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reservation}");
    assert_eq!(reservation["guestRestriction"], "suspended");

    let (status, dash) = f
        .send(
            Method::GET,
            &format!("/dashboard?date={}", day(0)),
            Some(&f.owner),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{dash}");
    let check_in = dash["checkIns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == arriving.to_string())
        .unwrap();
    assert_eq!(check_in["guestRestriction"], "banned");
    let check_out = dash["checkOuts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == departing.to_string())
        .unwrap();
    assert_eq!(check_out["guestRestriction"], "suspended");

    // A guest booking response and the public properties never carry the key.
    let token = f.guest_token("g-ama", "ama@guests.test", Some("+233241234567"));
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, public) = f.send(Method::GET, "/public/properties", None, None).await;
    assert_eq!(status, StatusCode::OK, "{public}");
    assert!(!public.to_string().contains("guestRestriction"));
    assert!(!public.to_string().contains("guest_restricted"));
}

// ---------------------------------------------------------------------------------------------
// The public helpers later cards call, and the purge job.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_public_service_helpers_match_the_contract_rule(pool: PgPool) {
    use superhost::features::guests::RestrictionKind;
    use superhost::features::guests::service::{self as guests, ContactMatch};

    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{ama}");
    let (status, _) = f.restrict(&f.owner, &key, ban("Chargeback")).await;
    assert_eq!(status, StatusCode::CREATED);

    let by_user = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: Some(ama),
            email: None,
            phone: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(by_user, Some(RestrictionKind::Banned));

    let by_email = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: None,
            email: Some("AMA@GUESTS.TEST"),
            phone: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        by_email,
        Some(RestrictionKind::Banned),
        "the caller side may be unverified"
    );

    let by_phone = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: None,
            email: None,
            phone: Some("0241234567"),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        by_phone,
        Some(RestrictionKind::Banned),
        "Ghana local phone forms normalise"
    );

    let unconcerned = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: None,
            email: Some("nobody@guests.test"),
            phone: Some("+233209990999"),
        },
    )
    .await
    .unwrap();
    assert_eq!(unconcerned, None);

    // A placeholder phone-account email is no contact at all.
    let placeholder = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: None,
            email: Some("guest-abc@phone.ebaar.invalid"),
            phone: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(placeholder, None);

    let batch = guests::active_restriction_kinds(
        &f.pool,
        f.org,
        &[
            ContactMatch {
                user_id: Some(ama),
                email: None,
                phone: None,
            },
            ContactMatch {
                user_id: None,
                email: Some("nobody@guests.test"),
                phone: None,
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!(batch, vec![Some(RestrictionKind::Banned), None]);

    assert_eq!(
        guests::guest_key_for_user(&f.pool, f.org, ama)
            .await
            .unwrap(),
        Some(key)
    );
    assert_eq!(
        guests::guest_key_for_user(&f.pool, f.org, f.owner_id)
            .await
            .unwrap(),
        None,
        "staff are never guests"
    );
    assert_eq!(
        guests::guest_key_for_user(&f.pool, f.org, Uuid::new_v4())
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test]
async fn the_guest_purge_deletes_only_old_lifted_rows_and_writes_one_audit_row(pool: PgPool) {
    use std::time::Duration as StdDuration;

    use superhost::features::guests::jobs::PurgeJob;
    use superhost::jobs::{Job, JobContext};

    let f = fixture(pool).await;
    let ama = f.verified_guest("g-ama", "ama@guests.test", None).await;
    let other_owner = insert_user(&f.pool, "g-other-owner", "other@org.test", "Other").await;
    let other_org = insert_other_org(&f.pool, other_owner, "Other Org").await;
    let insert_lifted = async |org: Uuid, user: Uuid, months: i32| -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO app.guest_restrictions
                 (org_id, guest_key, user_id, kind, reason, created_by, lifted_at, lifted_by,
                  lift_reason)
             VALUES ($1, $2, $3, 'banned', 'Old ban', $4,
                     now() - make_interval(months => $5), $4, 'Settled')
             RETURNING id",
        )
        .bind(org)
        .bind(format!("u_{user}"))
        .bind(user)
        .bind(f.owner_id)
        .bind(months)
        .fetch_one(&f.pool)
        .await
        .unwrap()
    };
    let old = insert_lifted(f.org, ama, 25).await;
    let recent = insert_lifted(f.org, ama, 23).await;
    let _foreign = insert_lifted(other_org, other_owner, 25).await;
    // An open ban is never purged.
    let open: Uuid = sqlx::query_scalar(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, user_id, kind, reason, created_by)
         VALUES ($1, $2, $3, 'banned', 'Still open', $4) RETURNING id",
    )
    .bind(f.org)
    .bind(format!("u_{ama}"))
    .bind(ama)
    .bind(f.owner_id)
    .fetch_one(&f.pool)
    .await
    .unwrap();

    let state = state_with_db(f.pool.clone(), &f.keys);
    let context = JobContext {
        state: &state,
        pool: &f.pool,
        started_at: OffsetDateTime::now_utc(),
    };
    let processed = PurgeJob
        .run(
            context,
            tokio::time::Instant::now() + StdDuration::from_secs(5),
        )
        .await
        .unwrap();
    assert_eq!(processed, 1);

    let remaining: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.guest_restrictions WHERE org_id = $1")
            .bind(f.org)
            .fetch_all(&f.pool)
            .await
            .unwrap();
    assert!(!remaining.contains(&old));
    assert!(remaining.contains(&recent));
    assert!(remaining.contains(&open));
    let foreign_left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.guest_restrictions WHERE org_id = $1")
            .bind(other_org)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(foreign_left, 1, "another org's rows are untouched");

    let audits: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action, changes->'after'->>'deleted' FROM app.audit_log
          WHERE action = 'retention.purge'",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 1, "one retention.purge row per run");
    assert_eq!(audits[0].0, "retention.purge");
    assert_eq!(audits[0].1.as_deref(), Some("1"));
}

#[sqlx::test]
async fn a_phone_only_account_stores_no_placeholder_email(pool: PgPool) {
    use superhost::features::guests::service::{self as guests, ContactMatch};

    let f = fixture(pool).await;
    let user = insert_user(
        &f.pool,
        "g-phone-only",
        "guest-abc@phone.ebaar.invalid",
        "Phone Only",
    )
    .await;
    sqlx::query(
        "UPDATE app.users
            SET email_verified = true, phone = '+233241200001', phone_verified = true
          WHERE id = $1",
    )
    .bind(user)
    .execute(&f.pool)
    .await
    .unwrap();
    let key = format!("u_{user}");
    let (status, created) = f.restrict(&f.owner, &key, ban("Phone account ban")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = Uuid::parse_str(created["restriction"]["id"].as_str().unwrap()).unwrap();
    let (stored_user, email_norm, phone_norm) = f.restriction_row(id).await;
    assert_eq!(stored_user, Some(user));
    assert_eq!(email_norm, None, "the placeholder is not a contact");
    assert_eq!(phone_norm.as_deref(), Some("+233241200001"));

    let by_placeholder = guests::active_restriction_kind(
        &f.pool,
        f.org,
        &ContactMatch {
            user_id: None,
            email: Some("guest-abc@phone.ebaar.invalid"),
            phone: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(by_placeholder, None);
}

#[sqlx::test]
async fn a_live_suspension_blocks_new_requests(pool: PgPool) {
    let f = fixture(pool).await;
    let ama = f
        .verified_guest("g-ama", "ama@guests.test", Some("+233241234567"))
        .await;
    let key = format!("u_{ama}");
    let (status, created) = f
        .restrict(&f.owner, &key, suspension(&day(2), "Payment review"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let restriction = created["restriction"]["id"].as_str().unwrap().to_owned();
    let token = f.guest_token("g-ama", "ama@guests.test", Some("+233241234567"));

    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["rule"], "guest_restricted");
    assert_eq!(body["error"]["message"], BOOKING_RESTRICTED);

    let (status, _) = f
        .lift(
            &f.owner,
            &key,
            &restriction,
            json!({ "reason": "Review finished" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = book(&f, &token, &day(40), &day(42), None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}
