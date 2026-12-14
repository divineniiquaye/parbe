use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{CalendarSource, CancelActor, PaymentStatus, ReservationStatus};

macro_rules! guest_base {
    () => {
        "WITH storefront AS (
             SELECT o.id AS org_id, o.default_currency,
                    (now() AT TIME ZONE o.timezone)::date AS today
               FROM app.organizations o
              WHERE o.id = $1
         ),
         staff AS (
             SELECT m.user_id FROM app.members m WHERE m.org_id = $1
         ),
         guest_users AS (
             SELECT u.id, u.name, u.email, u.email_verified, u.phone, u.phone_verified,
                    u.created_at, u.updated_at
               FROM app.users u
              WHERE u.auth_user_id <> 'system:bootstrap'
                AND NOT EXISTS (SELECT 1 FROM staff s WHERE s.user_id = u.id)
         ),
         res AS (
             SELECT r.id, r.property_id, r.booking_ref, r.source, r.created_at, r.guest_name,
                    r.status, r.cancelled_by, r.cancel_reason, r.check_in, r.check_out,
                    r.hold_expires_at, r.payment_status, r.payment_amount_minor,
                    r.payment_currency, r.total_minor, r.currency, r.guest_user_id,
                    app.normalise_email(r.guest_email) AS email_norm,
                    app.normalise_phone(r.guest_phone) AS phone_norm
               FROM app.reservations r
              WHERE r.org_id = $1
         ),
         claimed AS (
             SELECT DISTINCT ON (r.id) r.id AS reservation_id, 'u_' || gu.id::text AS key
               FROM res r
               JOIN guest_users gu
                 ON gu.id = r.guest_user_id
                 OR (r.guest_user_id IS NULL
                     AND ((gu.email_verified
                           AND app.normalise_email(gu.email) = r.email_norm)
                       OR (gu.phone_verified
                           AND app.normalise_phone(gu.phone) = r.phone_norm)))
              ORDER BY r.id,
                       CASE WHEN gu.id = r.guest_user_id THEN 0
                            WHEN gu.email_verified
                                 AND app.normalise_email(gu.email) = r.email_norm THEN 1
                            ELSE 2 END,
                       gu.id
         ),
         refunds AS (
             SELECT f.reservation_id, f.currency, SUM(f.amount_minor)::bigint AS amount_minor
               FROM app.payment_refunds f
              WHERE f.org_id = $1 AND f.status = 'processed'
              GROUP BY f.reservation_id, f.currency
         ),
         attributed AS (
             SELECT r.id, r.property_id, r.booking_ref, r.source, r.created_at, r.guest_name,
                    r.status, r.cancelled_by, r.cancel_reason, r.check_in, r.check_out,
                    r.hold_expires_at, r.payment_status, r.payment_amount_minor,
                    r.payment_currency, r.total_minor, r.currency, r.guest_user_id,
                    r.email_norm, r.phone_norm,
                    COALESCE(cl.key,
                             CASE WHEN r.email_norm IS NOT NULL
                                  THEN 'e_' || md5(r.email_norm)
                                  ELSE 'p_' || md5(r.phone_norm) END) AS key,
                    COALESCE((SELECT SUM(rf.amount_minor) FROM refunds rf
                               WHERE rf.reservation_id = r.id
                                 AND rf.currency =
                                     (SELECT sf.default_currency FROM storefront sf)), 0)::bigint
                      AS refunded_default
               FROM res r
               LEFT JOIN claimed cl ON cl.reservation_id = r.id
              WHERE (r.guest_user_id IS NULL
                     AND (r.email_norm IS NOT NULL OR r.phone_norm IS NOT NULL))
                 OR cl.key IS NOT NULL
         ),
         latest_res AS (
             SELECT DISTINCT ON (key) key, guest_name
               FROM attributed
              ORDER BY key, check_in DESC, created_at DESC, id DESC
         ),
         contact_keys AS (
             SELECT key, max(email_norm) AS email_norm, max(phone_norm) AS phone_norm
               FROM attributed
              WHERE left(key, 2) IN ('e_', 'p_')
              GROUP BY key
         ),
         guests AS (
             SELECT 'u_' || gu.id::text AS key, 'registered'::text AS kind, gu.id AS user_id,
                    gu.name AS account_name, gu.email AS account_email,
                    gu.email_verified AS account_email_verified,
                    gu.phone AS account_phone, gu.phone_verified AS account_phone_verified,
                    gu.created_at AS user_created_at, gu.updated_at AS user_updated_at,
                    NULL::text AS contact_email, NULL::text AS contact_phone
               FROM guest_users gu
             UNION ALL
             SELECT ck.key, 'contact', NULL, NULL, NULL, false, NULL, false, NULL, NULL,
                    ck.email_norm,
                    CASE WHEN left(ck.key, 2) = 'p_' THEN ck.phone_norm END
               FROM contact_keys ck
         ),
         stats AS (
             SELECT a.key,
                    count(*) FILTER (
                        WHERE NOT (a.status = 'cancelled' AND a.cancel_reason = 'hold_expired')
                    ) AS bookings,
                    count(*) FILTER (WHERE a.status = 'checked_out') AS completed_stays,
                    COALESCE(SUM(CASE WHEN a.status = 'checked_out'
                                      THEN a.check_out - a.check_in END), 0)::bigint AS nights,
                    count(*) FILTER (
                        WHERE a.status IN ('tentative', 'confirmed')
                          AND a.check_in >= sf.today
                          AND (a.status = 'confirmed' OR a.hold_expires_at IS NULL
                               OR a.hold_expires_at > now())
                    ) AS upcoming,
                    max(a.check_out) FILTER (WHERE a.status = 'checked_out') AS last_stay_on,
                    count(*) FILTER (
                        WHERE a.status = 'cancelled' AND a.cancelled_by = 'guest'
                    ) AS cancels_by_guest,
                    count(*) FILTER (
                        WHERE a.status = 'cancelled'
                          AND (a.cancelled_by = 'staff'
                               OR (a.cancelled_by IS NULL AND a.cancel_reason <> 'hold_expired'))
                    ) AS cancels_by_staff,
                    count(*) FILTER (
                        WHERE a.status = 'cancelled' AND a.cancel_reason = 'hold_expired'
                    ) AS cancels_expired,
                    count(*) FILTER (
                        WHERE a.status = 'cancelled' AND a.source = 'website'
                          AND (a.cancel_reason = 'hold_expired' OR a.cancelled_by = 'staff')
                    ) AS failed_requests,
                    min(a.created_at) AS first_res_at,
                    max(a.created_at) AS last_res_at,
                    COALESCE(SUM(CASE WHEN a.payment_status IN ('paid', 'refunded')
                                       AND a.payment_currency = sf.default_currency
                                      THEN a.payment_amount_minor ELSE 0 END), 0)::bigint
                      - COALESCE(SUM(a.refunded_default), 0)::bigint AS spend_default
               FROM attributed a
               CROSS JOIN storefront sf
              GROUP BY a.key, sf.today, sf.default_currency
         ),
         ratings AS (
             SELECT r.guest_user_id, count(*) AS count, avg(r.overall)::float8 AS average
               FROM app.reviews r
              WHERE r.org_id = $1 AND r.guest_user_id IS NOT NULL
              GROUP BY r.guest_user_id
         ),
         active_restrictions AS (
             SELECT gr.id, gr.user_id, gr.email_norm, gr.phone_norm, gr.kind, gr.until_on,
                    gr.created_at
               FROM app.guest_restrictions gr
               CROSS JOIN storefront sf
              WHERE gr.org_id = $1 AND gr.lifted_at IS NULL
                AND (gr.kind = 'banned' OR gr.until_on > sf.today)
         ),
         summary AS (
             SELECT g.key, g.kind, g.user_id, g.account_email_verified AS email_verified,
                    g.account_phone_verified AS phone_verified, g.contact_email, g.contact_phone,
                    COALESCE(NULLIF(btrim(g.account_name), ''), lr.guest_name, '') AS name,
                    CASE WHEN g.kind = 'registered'
                         THEN app.normalise_email(g.account_email)
                         ELSE g.contact_email END AS email,
                    CASE WHEN g.kind = 'registered'
                         THEN g.account_phone ELSE g.contact_phone END AS phone,
                    LEAST(g.user_created_at, st.first_res_at) AS first_seen_at,
                    GREATEST(g.user_updated_at, st.last_res_at) AS last_seen_at
               FROM guests g
               LEFT JOIN stats st ON st.key = g.key
               LEFT JOIN latest_res lr ON lr.key = g.key
         )"
    };
}

macro_rules! guest_select {
    () => {
        "
        SELECT s.key, s.kind, s.user_id, s.name, s.email, s.email_verified, s.phone,
               s.phone_verified, s.contact_email, s.contact_phone,
               COALESCE(st.bookings, 0)::bigint AS bookings,
               COALESCE(st.completed_stays, 0)::bigint AS completed_stays,
               COALESCE(st.upcoming, 0)::bigint AS upcoming,
               COALESCE(st.nights, 0)::bigint AS nights,
               st.last_stay_on,
               s.first_seen_at, s.last_seen_at,
               COALESCE(st.cancels_by_guest, 0)::bigint AS cancels_by_guest,
               COALESCE(st.cancels_by_staff, 0)::bigint AS cancels_by_staff,
               COALESCE(st.cancels_expired, 0)::bigint AS cancels_expired,
               COALESCE(st.failed_requests, 0)::bigint AS failed_requests,
               COALESCE(st.spend_default, 0)::bigint AS spend_default,
               rt.count AS ratings_count, rt.average AS ratings_average,
               rs.active_count, rs.strongest_id, rs.strongest_kind, rs.strongest_until,
               sf.today AS today
          FROM summary s
          CROSS JOIN storefront sf
          LEFT JOIN stats st ON st.key = s.key
          LEFT JOIN ratings rt ON rt.guest_user_id = s.user_id
          LEFT JOIN LATERAL (
              SELECT count(*)::bigint AS active_count,
                     (array_agg(ar.id ORDER BY
                          CASE WHEN ar.kind = 'banned' THEN 0 ELSE 1 END,
                          ar.until_on DESC NULLS FIRST, ar.created_at DESC, ar.id DESC))[1]
                         AS strongest_id,
                     (array_agg(ar.kind ORDER BY
                          CASE WHEN ar.kind = 'banned' THEN 0 ELSE 1 END,
                          ar.until_on DESC NULLS FIRST, ar.created_at DESC, ar.id DESC))[1]
                         AS strongest_kind,
                     (array_agg(ar.until_on ORDER BY
                          CASE WHEN ar.kind = 'banned' THEN 0 ELSE 1 END,
                          ar.until_on DESC NULLS FIRST, ar.created_at DESC, ar.id DESC))[1]
                         AS strongest_until
                FROM active_restrictions ar
               WHERE CASE WHEN s.kind = 'registered' THEN
                              ar.user_id = s.user_id
                              OR (s.email_verified AND ar.email_norm = s.email)
                              OR (s.phone_verified
                                  AND ar.phone_norm = app.normalise_phone(s.phone))
                          ELSE
                              (s.contact_email IS NOT NULL
                               AND ar.email_norm = s.contact_email)
                              OR (s.contact_phone IS NOT NULL
                                  AND ar.phone_norm = s.contact_phone)
                          END
          ) rs ON TRUE"
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuestRow {
    pub key: String,
    pub kind: String,
    pub user_id: Option<Uuid>,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub bookings: i64,
    pub completed_stays: i64,
    pub upcoming: i64,
    pub nights: i64,
    pub last_stay_on: Option<Date>,
    pub first_seen_at: OffsetDateTime,
    pub last_seen_at: OffsetDateTime,
    pub cancels_by_guest: i64,
    pub cancels_by_staff: i64,
    pub cancels_expired: i64,
    pub failed_requests: i64,
    pub spend_default: i64,
    pub ratings_count: Option<i64>,
    pub ratings_average: Option<f64>,
    pub active_count: i64,
    pub strongest_id: Option<Uuid>,
    pub strongest_kind: Option<String>,
    pub strongest_until: Option<Date>,
    pub today: Date,
}

#[derive(Debug, Clone)]
pub enum After {
    LastSeen(OffsetDateTime, String),
    Bookings(i64, String),
    Spend(i64, String),
}

#[derive(Debug, Clone)]
pub struct ListFilter {
    pub q: Option<String>,
    pub status: super::dto::GuestStatus,
    pub sort: super::dto::GuestSort,
    pub after: Option<After>,
    pub fetch: i64,
}

fn status_str(status: super::dto::GuestStatus) -> &'static str {
    match status {
        super::dto::GuestStatus::All => "all",
        super::dto::GuestStatus::Active => "active",
        super::dto::GuestStatus::Restricted => "restricted",
    }
}

const LIST_WHERE: &str = " WHERE ($2::text IS NULL
              OR s.name ILIKE $2 ESCAPE '\\'
              OR s.email ILIKE $2 ESCAPE '\\'
              OR s.phone ILIKE $2 ESCAPE '\\')
          AND ($3::text = 'all'
               OR ($3::text = 'restricted' AND rs.active_count > 0)
               OR ($3::text = 'active' AND rs.active_count = 0))";

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    filter: &ListFilter,
) -> sqlx::Result<Vec<GuestRow>> {
    let status = status_str(filter.status);
    match (filter.sort, &filter.after) {
        (super::dto::GuestSort::LastSeen, None) => {
            let sql = format!(
                "{}{}{} ORDER BY s.last_seen_at DESC, s.key ASC LIMIT $4",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        (super::dto::GuestSort::LastSeen, Some(After::LastSeen(instant, key))) => {
            let sql = format!(
                "{}{}{} AND (s.last_seen_at, s.key) < ($4, $5)
                  ORDER BY s.last_seen_at DESC, s.key ASC LIMIT $6",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(*instant)
                .bind(key.clone())
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        (super::dto::GuestSort::Bookings, None) => {
            let sql = format!(
                "{}{}{} ORDER BY COALESCE(st.bookings, 0) DESC, s.key ASC LIMIT $4",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        (super::dto::GuestSort::Bookings, Some(After::Bookings(count, key))) => {
            let sql = format!(
                "{}{}{} AND (COALESCE(st.bookings, 0) < $4
                             OR (COALESCE(st.bookings, 0) = $4 AND s.key > $5))
                  ORDER BY COALESCE(st.bookings, 0) DESC, s.key ASC LIMIT $6",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(*count)
                .bind(key.clone())
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        (super::dto::GuestSort::Spend, None) => {
            let sql = format!(
                "{}{}{} ORDER BY COALESCE(st.spend_default, 0) DESC, s.key ASC LIMIT $4",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        (super::dto::GuestSort::Spend, Some(After::Spend(amount, key))) => {
            let sql = format!(
                "{}{}{} AND (COALESCE(st.spend_default, 0) < $4
                             OR (COALESCE(st.spend_default, 0) = $4 AND s.key > $5))
                  ORDER BY COALESCE(st.spend_default, 0) DESC, s.key ASC LIMIT $6",
                guest_base!(),
                guest_select!(),
                LIST_WHERE
            );
            sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
                .bind(org_id)
                .bind(filter.q.clone())
                .bind(status)
                .bind(*amount)
                .bind(key.clone())
                .bind(filter.fetch)
                .fetch_all(ex)
                .await
        }
        // The service pairs every sort with its own cursor kind; a mismatch is an empty page.
        _ => Ok(Vec::new()),
    }
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    key: &str,
) -> sqlx::Result<Option<GuestRow>> {
    let sql = format!(
        "{}{} WHERE s.key = $2 LIMIT 1",
        guest_base!(),
        guest_select!()
    );
    sqlx::query_as::<_, GuestRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(key)
        .fetch_optional(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CurrencyTotalRow {
    pub currency: String,
    pub paid_minor: i64,
    pub refunded_minor: i64,
}

pub async fn currency_totals(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    key: &str,
) -> sqlx::Result<Vec<CurrencyTotalRow>> {
    let sql = format!(
        "{}{}
         SELECT currency, SUM(paid)::bigint AS paid_minor,
                SUM(refunded)::bigint AS refunded_minor
           FROM (SELECT a.payment_currency AS currency,
                        a.payment_amount_minor AS paid, 0::bigint AS refunded
                   FROM attributed a
                  WHERE a.key = $2 AND a.payment_status IN ('paid', 'refunded')
                    AND a.payment_currency IS NOT NULL AND a.payment_amount_minor IS NOT NULL
                 UNION ALL
                 SELECT rf.currency, 0::bigint, rf.amount_minor
                   FROM refunds rf
                   JOIN attributed a2 ON a2.id = rf.reservation_id
                  WHERE a2.key = $2) amounts
          GROUP BY currency
          ORDER BY currency",
        guest_base!(),
        ""
    );
    sqlx::query_as::<_, CurrencyTotalRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(key)
        .fetch_all(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FavouriteRow {
    pub property_id: Uuid,
    pub name: String,
    pub stays: i64,
}

pub async fn favourite_property(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    key: &str,
) -> sqlx::Result<Option<FavouriteRow>> {
    let sql = format!(
        "{}{}
         SELECT a.property_id, p.name, count(*)::bigint AS stays
           FROM attributed a
           JOIN app.properties p ON p.id = a.property_id AND p.org_id = $1
          WHERE a.key = $2 AND a.status = 'checked_out'
          GROUP BY a.property_id, p.name
          ORDER BY count(*) DESC, max(a.check_out) DESC, a.property_id
          LIMIT 1",
        guest_base!(),
        ""
    );
    sqlx::query_as::<_, FavouriteRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(key)
        .fetch_optional(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DetailReservationRow {
    pub id: Uuid,
    pub booking_ref: Option<String>,
    pub property_id: Uuid,
    pub property_name: String,
    pub source: CalendarSource,
    pub status: ReservationStatus,
    pub check_in: Date,
    pub check_out: Date,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub payment_status: PaymentStatus,
    pub cancelled_by: Option<CancelActor>,
}

pub async fn detail_reservations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    key: &str,
) -> sqlx::Result<Vec<DetailReservationRow>> {
    let sql = format!(
        "{}{}
         SELECT a.id, a.booking_ref, a.property_id, p.name AS property_name, a.source, a.status,
                a.check_in, a.check_out, a.total_minor, a.currency, a.payment_status,
                a.cancelled_by
           FROM attributed a
           JOIN app.properties p ON p.id = a.property_id AND p.org_id = $1
          WHERE a.key = $2
          ORDER BY a.check_in DESC, a.id DESC
          LIMIT 100",
        guest_base!(),
        ""
    );
    sqlx::query_as::<_, DetailReservationRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(key)
        .fetch_all(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ConversationRow {
    pub id: Uuid,
    pub status: String,
    pub last_message_at: OffsetDateTime,
}

pub async fn conversations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Vec<ConversationRow>> {
    sqlx::query_as(
        "SELECT id, status, last_message_at
           FROM app.chat_conversations
          WHERE org_id = $1 AND guest_user_id = $2
          ORDER BY last_message_at DESC, id DESC
          LIMIT 20",
    )
    .bind(org_id)
    .bind(user_id)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RestrictionRow {
    pub id: Uuid,
    pub kind: String,
    pub until_on: Option<Date>,
    pub reason: String,
    pub created_by: Uuid,
    pub created_by_name: String,
    pub created_at: OffsetDateTime,
    pub lifted_at: Option<OffsetDateTime>,
    pub lifted_by: Option<Uuid>,
    pub lifted_by_name: Option<String>,
    pub lift_reason: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SetParams {
    pub user_id: Option<Uuid>,
    pub email_norm: Option<String>,
    pub phone_norm: Option<String>,
}

const SET_PREDICATE: &str = "(($2::uuid IS NOT NULL AND gr.user_id = $2)
      OR ($3::text IS NOT NULL AND gr.email_norm = app.normalise_email($3))
      OR ($4::text IS NOT NULL AND gr.phone_norm = app.normalise_phone($4)))";

pub async fn restrictions_for(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    set: &SetParams,
) -> sqlx::Result<Vec<RestrictionRow>> {
    let sql = format!(
        "SELECT gr.id, gr.kind, gr.until_on, gr.reason, gr.created_at,
                gr.created_by, cu.name AS created_by_name,
                gr.lifted_at, gr.lifted_by, lu.name AS lifted_by_name, gr.lift_reason
           FROM app.guest_restrictions gr
           JOIN app.users cu ON cu.id = gr.created_by
           LEFT JOIN app.users lu ON lu.id = gr.lifted_by
          WHERE gr.org_id = $1 AND {SET_PREDICATE}
          ORDER BY gr.created_at DESC, gr.id DESC"
    );
    sqlx::query_as::<_, RestrictionRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(set.user_id)
        .bind(set.email_norm.clone())
        .bind(set.phone_norm.clone())
        .fetch_all(ex)
        .await
}

pub async fn restriction_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    set: &SetParams,
) -> sqlx::Result<Option<RestrictionRow>> {
    let sql = format!(
        "SELECT gr.id, gr.kind, gr.until_on, gr.reason, gr.created_at,
                gr.created_by, cu.name AS created_by_name,
                gr.lifted_at, gr.lifted_by, lu.name AS lifted_by_name, gr.lift_reason
           FROM app.guest_restrictions gr
           JOIN app.users cu ON cu.id = gr.created_by
           LEFT JOIN app.users lu ON lu.id = gr.lifted_by
          WHERE gr.org_id = $1 AND gr.id = $5 AND {SET_PREDICATE}
          FOR UPDATE OF gr"
    );
    sqlx::query_as::<_, RestrictionRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(set.user_id)
        .bind(set.email_norm.clone())
        .bind(set.phone_norm.clone())
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn restriction_by_id(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<RestrictionRow>> {
    sqlx::query_as(
        "SELECT gr.id, gr.kind, gr.until_on, gr.reason, gr.created_at,
                gr.created_by, cu.name AS created_by_name,
                gr.lifted_at, gr.lifted_by, lu.name AS lifted_by_name, gr.lift_reason
           FROM app.guest_restrictions gr
           JOIN app.users cu ON cu.id = gr.created_by
           LEFT JOIN app.users lu ON lu.id = gr.lifted_by
          WHERE gr.org_id = $1 AND gr.id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub struct NewRestriction<'a> {
    pub guest_key: &'a str,
    pub user_id: Option<Uuid>,
    pub email_norm: Option<&'a str>,
    pub phone_norm: Option<&'a str>,
    pub kind: &'a str,
    pub until_on: Option<Date>,
    pub reason: &'a str,
    pub created_by: Uuid,
}

pub async fn insert_restriction(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    new: &NewRestriction<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.guest_restrictions
             (org_id, guest_key, user_id, email_norm, phone_norm, kind, until_on, reason,
              created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id",
    )
    .bind(org_id)
    .bind(new.guest_key)
    .bind(new.user_id)
    .bind(new.email_norm)
    .bind(new.phone_norm)
    .bind(new.kind)
    .bind(new.until_on)
    .bind(new.reason)
    .bind(new.created_by)
    .fetch_one(ex)
    .await
}

pub async fn close_expired_suspensions(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    set: &SetParams,
    actor: Uuid,
) -> sqlx::Result<u64> {
    let sql = format!(
        "UPDATE app.guest_restrictions gr
            SET lifted_at = now(), lifted_by = $5, lift_reason = 'expired'
          WHERE gr.org_id = $1
            AND gr.lifted_at IS NULL AND gr.kind = 'suspended'
            AND gr.until_on <= (SELECT (now() AT TIME ZONE o.timezone)::date
                                  FROM app.organizations o WHERE o.id = $1)
            AND {SET_PREDICATE}"
    );
    let result = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(set.user_id)
        .bind(set.email_norm.clone())
        .bind(set.phone_norm.clone())
        .bind(actor)
        .execute(ex)
        .await?;
    Ok(result.rows_affected())
}

pub async fn active_in_set(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    set: &SetParams,
) -> sqlx::Result<Option<String>> {
    let sql = format!(
        "SELECT gr.kind
           FROM app.guest_restrictions gr
           CROSS JOIN app.organizations o
          WHERE gr.org_id = $1 AND o.id = $1 AND gr.lifted_at IS NULL
            AND (gr.kind = 'banned'
                 OR gr.until_on > (now() AT TIME ZONE o.timezone)::date)
            AND {SET_PREDICATE}
          ORDER BY CASE WHEN gr.kind = 'banned' THEN 0 ELSE 1 END,
                   gr.until_on DESC NULLS FIRST, gr.created_at DESC, gr.id DESC
          LIMIT 1"
    );
    sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(set.user_id)
        .bind(set.email_norm.clone())
        .bind(set.phone_norm.clone())
        .fetch_optional(ex)
        .await
}

pub async fn lift_restriction(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    actor: Uuid,
    reason: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.guest_restrictions
            SET lifted_at = now(), lifted_by = $3, lift_reason = $4
          WHERE org_id = $1 AND id = $2 AND lifted_at IS NULL",
    )
    .bind(org_id)
    .bind(id)
    .bind(actor)
    .bind(reason)
    .execute(ex)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AffectedRow {
    pub id: Uuid,
    pub booking_ref: Option<String>,
    pub check_in: Date,
    pub status: ReservationStatus,
}

pub async fn affected_bookings(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    key: &str,
) -> sqlx::Result<Vec<AffectedRow>> {
    let sql = format!(
        "{}{}
         SELECT a.id, a.booking_ref, a.check_in, a.status
           FROM attributed a
           CROSS JOIN storefront sf
          WHERE a.key = $2 AND a.status <> 'cancelled' AND a.check_out >= sf.today
          ORDER BY a.check_in, a.id
          LIMIT 100",
        guest_base!(),
        ""
    );
    sqlx::query_as::<_, AffectedRow>(sqlx::AssertSqlSafe(sql))
        .bind(org_id)
        .bind(key)
        .fetch_all(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
}

pub async fn user(ex: impl PgExecutor<'_>, user_id: Uuid) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as(
        "SELECT id, email, email_verified, phone, phone_verified FROM app.users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(ex)
    .await
}

pub async fn is_staff(ex: impl PgExecutor<'_>, org_id: Uuid, user_id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.members m
                         WHERE m.org_id = $1 AND m.user_id = $2)",
    )
    .bind(org_id)
    .bind(user_id)
    .fetch_one(ex)
    .await
}

pub async fn staff_contact_exists(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    email: Option<&str>,
    phone: Option<&str>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1
               FROM app.members m
               JOIN app.users u ON u.id = m.user_id
              WHERE m.org_id = $1
                AND (($2::text IS NOT NULL
                      AND app.normalise_email(u.email) = app.normalise_email($2))
                  OR ($3::text IS NOT NULL AND u.phone IS NOT NULL
                      AND app.normalise_phone(u.phone) = app.normalise_phone($3))))",
    )
    .bind(org_id)
    .bind(email)
    .bind(phone)
    .fetch_one(ex)
    .await
}

pub async fn org_today(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Option<Date>> {
    sqlx::query_scalar(
        "SELECT (now() AT TIME ZONE o.timezone)::date FROM app.organizations o WHERE o.id = $1",
    )
    .bind(org_id)
    .fetch_optional(ex)
    .await
}

// The stored side is always a proved or identifying contact, so the caller side may be unverified;
// a placeholder phone-account email never matches.
pub async fn active_kinds(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_ids: &[Option<Uuid>],
    emails: &[Option<String>],
    phones: &[Option<String>],
) -> sqlx::Result<Vec<(i64, String)>> {
    sqlx::query_as(
        "SELECT DISTINCT ON (c.idx) c.idx AS idx, gr.kind
           FROM unnest($2::uuid[], $3::text[], $4::text[])
                WITH ORDINALITY AS c(user_id, email, phone, idx)
           JOIN app.organizations o ON o.id = $1
           JOIN app.guest_restrictions gr
             ON gr.org_id = $1
            AND gr.lifted_at IS NULL
            AND (gr.kind = 'banned'
                 OR gr.until_on > (now() AT TIME ZONE o.timezone)::date)
            AND ((c.user_id IS NOT NULL AND gr.user_id = c.user_id)
              OR (c.email IS NOT NULL AND gr.email_norm = app.normalise_email(c.email))
              OR (c.phone IS NOT NULL AND gr.phone_norm = app.normalise_phone(c.phone)))
          ORDER BY c.idx,
                   CASE WHEN gr.kind = 'banned' THEN 0 ELSE 1 END,
                   gr.until_on DESC NULLS FIRST, gr.created_at DESC",
    )
    .bind(org_id)
    .bind(user_ids)
    .bind(emails)
    .bind(phones)
    .fetch_all(ex)
    .await
}

pub async fn guest_key_for_user(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar::<_, Option<String>>(
        "SELECT CASE
                    WHEN EXISTS (SELECT 1 FROM app.members m
                                  WHERE m.org_id = $2 AND m.user_id = u.id) THEN NULL
                    ELSE 'u_' || u.id::text
                END
           FROM app.users u
          WHERE u.id = $1",
    )
    .bind(user_id)
    .bind(org_id)
    .fetch_optional(ex)
    .await
    .map(Option::flatten)
}

pub async fn purge_lifted(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query(
        "DELETE FROM app.guest_restrictions
          WHERE org_id = $1 AND lifted_at IS NOT NULL
            AND lifted_at < now() - interval '24 months'",
    )
    .bind(org_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected())
}
