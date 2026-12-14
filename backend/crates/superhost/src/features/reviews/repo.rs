use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{NotificationStatus, PropertyKind, ReservationStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReviewRow {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub booking_ref: Option<String>,
    pub property_id: Uuid,
    pub property_name: String,
    pub property_kind: PropertyKind,
    pub guest_name: String,
    pub display_name: String,
    pub overall: i16,
    pub cleanliness: i16,
    pub accuracy: i16,
    pub communication: i16,
    pub location: i16,
    pub value: i16,
    pub comment: String,
    pub status: String,
    pub hidden_reason: Option<String>,
    pub hidden_by: Option<Uuid>,
    pub hidden_by_name: Option<String>,
    pub hidden_at: Option<OffsetDateTime>,
    pub stay_month: Date,
    pub submitted_at: OffsetDateTime,
}

macro_rules! review_select {
    ($tail:literal) => {
        concat!(
            "SELECT rv.id, rv.reservation_id, res.booking_ref, rv.property_id,
                    p.name AS property_name, p.kind AS property_kind, res.guest_name,
                    rv.display_name, rv.overall, rv.cleanliness, rv.accuracy, rv.communication,
                    rv.location, rv.value, rv.comment, rv.status, rv.hidden_reason, rv.hidden_by,
                    hu.name AS hidden_by_name, rv.hidden_at, rv.stay_month, rv.submitted_at
               FROM app.reviews rv
               JOIN app.reservations res ON res.id = rv.reservation_id AND res.org_id = rv.org_id
               JOIN app.properties p ON p.id = rv.property_id AND p.org_id = rv.org_id
               LEFT JOIN app.users hu ON hu.id = rv.hidden_by ",
            $tail
        )
    };
}

#[derive(Debug, Default, Clone)]
pub struct ListFilter {
    pub property_id: Option<Uuid>,
    pub status: Option<&'static str>,
    pub rating: Option<i16>,
    pub after: Option<(OffsetDateTime, Uuid)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    filter: &ListFilter,
) -> sqlx::Result<Vec<ReviewRow>> {
    let (after_at, after_id) = match filter.after {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(review_select!(
        "WHERE rv.org_id = $1
           AND ($2::uuid IS NULL OR rv.property_id = $2)
           AND ($3::text IS NULL OR rv.status = $3)
           AND ($4::smallint IS NULL OR rv.overall = $4)
           AND ($5::timestamptz IS NULL OR (rv.submitted_at, rv.id) < ($5, $6::uuid))
         ORDER BY rv.submitted_at DESC, rv.id DESC
         LIMIT $7"
    ))
    .bind(org_id)
    .bind(filter.property_id)
    .bind(filter.status)
    .bind(filter.rating)
    .bind(after_at)
    .bind(after_id)
    .bind(filter.fetch)
    .fetch_all(ex)
    .await
}

pub async fn review_for_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<ReviewRow>> {
    sqlx::query_as(review_select!(
        "WHERE rv.org_id = $1 AND rv.reservation_id = $2"
    ))
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

pub async fn review_exists_for_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.reviews WHERE org_id = $1 AND reservation_id = $2)",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_one(ex)
    .await
}

pub async fn review_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ReviewRow>> {
    sqlx::query_as(review_select!(
        "WHERE rv.org_id = $1 AND rv.id = $2 FOR UPDATE OF rv"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn review_by_id(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ReviewRow>> {
    sqlx::query_as(review_select!("WHERE rv.org_id = $1 AND rv.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn hide(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    reason: &str,
    hidden_by: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reviews
            SET status = 'hidden', hidden_reason = $3, hidden_by = $4, hidden_at = now()
          WHERE org_id = $1 AND id = $2 AND status = 'published'",
    )
    .bind(org_id)
    .bind(id)
    .bind(reason)
    .bind(hidden_by)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn unhide(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reviews
            SET status = 'published', hidden_reason = NULL, hidden_by = NULL, hidden_at = NULL
          WHERE org_id = $1 AND id = $2 AND status = 'hidden'",
    )
    .bind(org_id)
    .bind(id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RequestRow {
    pub id: Uuid,
    pub kind: String,
    pub requested_by: Option<Uuid>,
    pub requested_by_name: Option<String>,
    pub email_status: Option<NotificationStatus>,
    pub sms_status: Option<NotificationStatus>,
    pub expires_at: OffsetDateTime,
    pub used_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

macro_rules! request_select {
    ($tail:literal) => {
        concat!(
            "SELECT rr.id, rr.kind, rr.requested_by, ru.name AS requested_by_name,
                    rr.email_status, rr.sms_status, rr.expires_at, rr.used_at, rr.created_at
               FROM app.review_requests rr
               LEFT JOIN app.users ru ON ru.id = rr.requested_by ",
            $tail
        )
    };
}

pub async fn requests_for_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Vec<RequestRow>> {
    sqlx::query_as(request_select!(
        "WHERE rr.org_id = $1 AND rr.reservation_id = $2
          ORDER BY rr.created_at DESC, rr.id DESC"
    ))
    .bind(org_id)
    .bind(reservation_id)
    .fetch_all(ex)
    .await
}

pub async fn request_by_id(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<RequestRow>> {
    sqlx::query_as(request_select!("WHERE rr.org_id = $1 AND rr.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

// The `sha256` hex of a token, computed in SQL (`data-model.md` §10.4 rule 4).
// The token itself is a bound parameter and is never stored.
pub async fn token_hash(ex: impl PgExecutor<'_>, token: &str) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(token)
        .fetch_one(ex)
        .await
}

pub struct NewRequest<'a> {
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub kind: &'a str,
    pub token_hash: &'a str,
    pub requested_by: Option<Uuid>,
    pub expires_at: OffsetDateTime,
}

pub async fn insert_request(ex: impl PgExecutor<'_>, new: &NewRequest<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.review_requests
             (org_id, reservation_id, kind, token_hash, requested_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(new.org_id)
    .bind(new.reservation_id)
    .bind(new.kind)
    .bind(new.token_hash)
    .bind(new.requested_by)
    .bind(new.expires_at)
    .fetch_one(ex)
    .await
}

pub async fn set_request_statuses(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    email_status: Option<NotificationStatus>,
    sms_status: Option<NotificationStatus>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.review_requests SET email_status = $3, sms_status = $4
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(email_status)
    .bind(sms_status)
    .execute(ex)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct RequestWindow {
    pub in_24h: i64,
    pub wait: Option<f64>,
}

pub async fn manual_request_window(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<RequestWindow> {
    sqlx::query_as(
        "SELECT count(*)::bigint AS in_24h,
                EXTRACT(EPOCH FROM ((array_agg(created_at ORDER BY created_at DESC))[3]
                                    + interval '24 hours' - now()))::float8 AS wait
           FROM app.review_requests
          WHERE org_id = $1 AND reservation_id = $2 AND kind = 'manual'
            AND created_at > now() - interval '24 hours'",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReservationRow {
    pub property_title: String,
    pub status: ReservationStatus,
    pub guest_name: String,
    pub check_in: Date,
    pub check_out: Date,
    pub same_day: bool,
}

pub async fn reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ReservationRow>> {
    sqlx::query_as(
        "SELECT coalesce(nullif(btrim(p.public_title), ''), p.name) AS property_title,
                res.status, res.guest_name, res.check_in, res.check_out, res.same_day
           FROM app.reservations res
           JOIN app.properties p ON p.id = res.property_id AND p.org_id = res.org_id
          WHERE res.org_id = $1 AND res.id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Recipients {
    pub email: Option<String>,
    pub phone: Option<String>,
}

pub async fn recipients(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<Recipients>> {
    sqlx::query_as(
        "SELECT coalesce(app.normalise_email(CASE WHEN u.email_verified THEN u.email END),
                         app.normalise_email(res.guest_email)) AS email,
                coalesce(app.normalise_phone(CASE WHEN u.phone_verified THEN u.phone END),
                         app.normalise_phone(res.guest_phone)) AS phone
           FROM app.reservations res
           LEFT JOIN app.users u ON u.id = res.guest_user_id
          WHERE res.org_id = $1 AND res.id = $2",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

pub struct NewReview<'a> {
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub property_id: Uuid,
    pub request_id: Uuid,
    pub guest_user_id: Option<Uuid>,
    pub display_name: &'a str,
    pub overall: i16,
    pub cleanliness: i16,
    pub accuracy: i16,
    pub communication: i16,
    pub location: i16,
    pub value: i16,
    pub comment: &'a str,
    pub check_in: Date,
}

pub async fn insert_review(ex: impl PgExecutor<'_>, new: &NewReview<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.reviews
             (org_id, reservation_id, property_id, request_id, guest_user_id, display_name,
              overall, cleanliness, accuracy, communication, location, value, comment,
              stay_month, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                 date_trunc('month', $14::date)::date, 'published')
         RETURNING id",
    )
    .bind(new.org_id)
    .bind(new.reservation_id)
    .bind(new.property_id)
    .bind(new.request_id)
    .bind(new.guest_user_id)
    .bind(new.display_name)
    .bind(new.overall)
    .bind(new.cleanliness)
    .bind(new.accuracy)
    .bind(new.communication)
    .bind(new.location)
    .bind(new.value)
    .bind(new.comment)
    .bind(new.check_in)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct TokenState {
    pub used_at: Option<OffsetDateTime>,
    pub expires_at: OffsetDateTime,
}

pub async fn token_state(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    token_hash: &str,
) -> sqlx::Result<Option<TokenState>> {
    sqlx::query_as(
        "SELECT used_at, expires_at FROM app.review_requests
          WHERE org_id = $1 AND token_hash = $2",
    )
    .bind(org_id)
    .bind(token_hash)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ConsumedToken {
    pub request_id: Uuid,
    pub reservation_id: Uuid,
    pub property_id: Uuid,
    pub guest_user_id: Option<Uuid>,
    pub guest_name: String,
    pub check_in: Date,
}

pub async fn consume_token(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    token_hash: &str,
) -> sqlx::Result<Option<ConsumedToken>> {
    sqlx::query_as(
        "UPDATE app.review_requests rr
            SET used_at = now()
           FROM app.reservations res
          WHERE rr.org_id = $1 AND rr.token_hash = $2
            AND rr.used_at IS NULL AND rr.expires_at > now()
            AND res.id = rr.reservation_id AND res.org_id = rr.org_id
          RETURNING rr.id AS request_id, res.id AS reservation_id, res.property_id,
                    res.guest_user_id, res.guest_name, res.check_in",
    )
    .bind(org_id)
    .bind(token_hash)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PublicRequestRow {
    pub property_id: Uuid,
    pub property_title: String,
    pub property_kind: PropertyKind,
    pub check_in: Date,
    pub check_out: Date,
    pub same_day: bool,
    pub guest_name: String,
    pub expires_at: OffsetDateTime,
    pub used_at: Option<OffsetDateTime>,
    pub review_id: Option<Uuid>,
}

pub async fn public_request(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    token_hash: &str,
) -> sqlx::Result<Option<PublicRequestRow>> {
    sqlx::query_as(
        "SELECT res.property_id,
                coalesce(nullif(btrim(p.public_title), ''), p.name) AS property_title,
                p.kind AS property_kind, res.check_in, res.check_out, res.same_day,
                res.guest_name, rr.expires_at, rr.used_at,
                (SELECT rv.id FROM app.reviews rv
                  WHERE rv.org_id = rr.org_id AND rv.reservation_id = rr.reservation_id) AS review_id
           FROM app.review_requests rr
           JOIN app.reservations res ON res.id = rr.reservation_id AND res.org_id = rr.org_id
           JOIN app.properties p ON p.id = res.property_id AND p.org_id = res.org_id
          WHERE rr.org_id = $1 AND rr.token_hash = $2",
    )
    .bind(org_id)
    .bind(token_hash)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CoverPhoto {
    pub url: String,
    pub caption: String,
}

pub async fn cover_photo(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Option<CoverPhoto>> {
    sqlx::query_as(
        "SELECT url, caption FROM app.uploads
          WHERE org_id = $1 AND entity_type = 'property' AND entity_id = $2
            AND kind = 'image' AND is_public
          ORDER BY position, created_at DESC, id DESC
          LIMIT 1",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SummaryRow {
    pub property_id: Uuid,
    pub name: String,
    pub kind: PropertyKind,
    pub published: bool,
    pub count: i64,
    pub average: Option<f64>,
    pub cleanliness: Option<f64>,
    pub accuracy: Option<f64>,
    pub communication: Option<f64>,
    pub location: Option<f64>,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BadgeAggregateRow {
    pub property_id: Uuid,
    pub slug: Option<String>,
    pub kind: PropertyKind,
    pub published: bool,
    pub count: i64,
    pub average: Option<f64>,
}

pub async fn badge_aggregates(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<BadgeAggregateRow>> {
    sqlx::query_as(
        "SELECT p.id AS property_id, p.slug, p.kind,
                (p.published_at IS NOT NULL
                 AND (SELECT count(*) FROM app.listings l
                       WHERE l.org_id = p.org_id AND l.property_id = p.id
                         AND l.channel = 'direct' AND l.status = 'active') = 1) AS published,
                count(rv.id)::bigint AS count,
                avg(rv.overall)::float8 AS average
           FROM app.properties p
           LEFT JOIN app.reviews rv
                  ON rv.property_id = p.id AND rv.org_id = p.org_id AND rv.status = 'published'
          WHERE p.org_id = $1 AND p.archived_at IS NULL
          GROUP BY p.id
          ORDER BY p.id",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

macro_rules! due_at {
    () => {
        "(CASE
            WHEN r.status = 'checked_out' THEN r.checked_out_at + interval '2 hours'
            WHEN r.status = 'checked_in' THEN
              ((CASE WHEN r.same_day THEN r.check_in ELSE r.check_out END
                + coalesce(r.end_time, p.check_out_time))
               AT TIME ZONE (CASE WHEN EXISTS (SELECT 1 FROM pg_timezone_names tz
                                                WHERE tz.name = p.timezone)
                                  THEN p.timezone ELSE 'UTC' END))
              + interval '2 hours'
            ELSE NULL
          END)"
    };
}

pub async fn auto_request_due_at(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<OffsetDateTime>> {
    let due = sqlx::query_scalar::<_, Option<OffsetDateTime>>(concat!(
        "SELECT ",
        due_at!(),
        " FROM app.reservations r
           JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
          WHERE r.org_id = $1 AND r.id = $2"
    ))
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await?;
    Ok(due.flatten())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AutoRequestCandidateRow {
    pub reservation_id: Uuid,
    pub property_title: String,
    pub guest_name: String,
    pub check_in: Date,
    pub check_out: Date,
    pub same_day: bool,
    pub email: Option<String>,
    pub phone: Option<String>,
}

pub async fn auto_request_candidates(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<AutoRequestCandidateRow>> {
    sqlx::query_as(concat!(
        "SELECT c.reservation_id, c.property_title, c.guest_name, c.check_in, c.check_out,
                c.same_day, c.email, c.phone
           FROM (
           SELECT r.id AS reservation_id,
                  coalesce(nullif(btrim(p.public_title), ''), p.name) AS property_title,
                  r.guest_name, r.check_in, r.check_out, r.same_day,
                  ",
        due_at!(),
        " AS due_at,
                  coalesce(app.normalise_email(CASE WHEN u.email_verified THEN u.email END),
                           app.normalise_email(r.guest_email)) AS email,
                  coalesce(app.normalise_phone(CASE WHEN u.phone_verified THEN u.phone END),
                           app.normalise_phone(r.guest_phone)) AS phone
             FROM app.reservations r
             JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
             LEFT JOIN app.users u ON u.id = r.guest_user_id
            WHERE r.org_id = $1
              AND r.source IN ('manual', 'website')
              AND r.status IN ('checked_in', 'checked_out')
              AND NOT EXISTS (SELECT 1 FROM app.reviews rv
                               WHERE rv.org_id = r.org_id AND rv.reservation_id = r.id)
              AND NOT EXISTS (SELECT 1 FROM app.review_requests rr
                               WHERE rr.org_id = r.org_id AND rr.reservation_id = r.id
                                 AND rr.kind = 'auto')
         ) c
         WHERE c.due_at >= GREATEST(
                 COALESCE((SELECT at FROM app.release_markers WHERE name = 'guest_engagement'),
                          now()),
                 now() - interval '7 days')
           AND c.due_at <= now()
           AND (c.email IS NOT NULL OR (c.phone IS NOT NULL AND c.phone LIKE '+233%'))
         ORDER BY c.due_at, c.reservation_id
         LIMIT $2"
    ))
    .bind(org_id)
    .bind(limit)
    .fetch_all(ex)
    .await
}

pub async fn claim_auto_request(
    ex: impl PgExecutor<'_>,
    new: &NewRequest<'_>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO app.review_requests
             (org_id, reservation_id, kind, token_hash, requested_by, expires_at)
         VALUES ($1, $2, 'auto', $3, NULL, $4)
         ON CONFLICT DO NOTHING
         RETURNING id",
    )
    .bind(new.org_id)
    .bind(new.reservation_id)
    .bind(new.token_hash)
    .bind(new.expires_at)
    .fetch_optional(ex)
    .await
}

pub async fn summary(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<SummaryRow>> {
    sqlx::query_as(
        "SELECT p.id AS property_id, p.name, p.kind, (p.published_at IS NOT NULL) AS published,
                count(rv.id)::bigint AS count,
                avg(rv.overall)::float8 AS average,
                avg(rv.cleanliness)::float8 AS cleanliness,
                avg(rv.accuracy)::float8 AS accuracy,
                avg(rv.communication)::float8 AS communication,
                avg(rv.location)::float8 AS location,
                avg(rv.value)::float8 AS value
           FROM app.properties p
           LEFT JOIN app.reviews rv
                  ON rv.property_id = p.id AND rv.org_id = p.org_id AND rv.status = 'published'
          WHERE p.org_id = $1 AND p.archived_at IS NULL
          GROUP BY p.id
          ORDER BY p.name, p.id",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}
