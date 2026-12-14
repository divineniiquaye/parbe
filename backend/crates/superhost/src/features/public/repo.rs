use sqlx::PgExecutor;
use time::{Date, Time};
use uuid::Uuid;

const FIND: &str =
    "SELECT p.id, p.kind, p.space_type, p.slug, p.name, p.public_title, p.public_summary,
            p.public_description, p.neighbourhood, p.city, p.region, p.country_code, p.bedrooms,
            p.bathrooms, p.half_bathrooms, p.max_guests, p.check_in_time, p.check_out_time,
            p.amenities, p.house_rules, p.min_nights, p.max_nights, p.published_at,
            (SELECT count(*)::bigint FROM app.reviews rv
              WHERE rv.org_id = p.org_id AND rv.property_id = p.id
                AND rv.status = 'published') AS rating_count,
            (SELECT avg(rv.overall)::float8 FROM app.reviews rv
              WHERE rv.org_id = p.org_id AND rv.property_id = p.id
                AND rv.status = 'published') AS rating_average,
            -- The property-local date decides today and the date range. `timezone` is validated by
            -- shape only, so an unknown zone falls back to UTC instead of failing the query.
            CASE WHEN EXISTS (SELECT 1 FROM pg_timezone_names tz WHERE tz.name = p.timezone)
                 THEN (now() AT TIME ZONE p.timezone)::date
                 ELSE (now() AT TIME ZONE 'UTC')::date END AS local_today,
            (SELECT l.nightly_price_minor FROM app.listings l
              WHERE l.org_id = p.org_id AND l.property_id = p.id
                AND l.channel = 'direct' AND l.status = 'active') AS nightly_price_minor,
            (SELECT l.currency FROM app.listings l
              WHERE l.org_id = p.org_id AND l.property_id = p.id
                AND l.channel = 'direct' AND l.status = 'active') AS currency
       FROM app.properties p
      WHERE p.org_id = $1
        AND p.published_at IS NOT NULL AND p.archived_at IS NULL
        AND (SELECT count(*) FROM app.listings l
              WHERE l.org_id = p.org_id AND l.property_id = p.id
                AND l.channel = 'direct' AND l.status = 'active') = 1
        AND ($2::text IS NULL OR p.slug = $2)
        AND ($5::smallint IS NULL OR p.max_guests >= $5)
        AND ($6::text IS NULL OR p.kind::text = $6)
        AND ($3::date IS NULL OR NOT EXISTS (
              SELECT 1 FROM app.reservations r
               WHERE r.org_id = p.org_id AND r.property_id = p.id
                 AND r.status <> 'cancelled'
                 AND NOT (r.source = 'website' AND r.hold_expires_at IS NOT NULL
                          AND r.hold_expires_at <= clock_timestamp())
                 AND r.stay && daterange($3::date, $4::date, '[)')))
        AND ($3::date IS NULL OR NOT EXISTS (
              SELECT 1 FROM app.blocks b
               WHERE b.org_id = p.org_id AND b.property_id = p.id
                 AND b.span && daterange($3::date, $4::date, '[)')))
      ORDER BY p.published_at, p.id";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PublicPropertyRow {
    pub id: Uuid,
    pub kind: crate::enums::PropertyKind,
    pub space_type: Option<crate::enums::SpaceType>,
    pub slug: Option<String>,
    pub name: String,
    pub public_title: String,
    pub public_summary: String,
    pub public_description: String,
    pub neighbourhood: String,
    pub city: String,
    pub region: String,
    pub country_code: Option<String>,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub half_bathrooms: i16,
    pub max_guests: i16,
    pub check_in_time: Time,
    pub check_out_time: Time,
    pub amenities: Vec<String>,
    pub house_rules: String,
    pub min_nights: i16,
    pub max_nights: i16,
    pub local_today: Date,
    pub nightly_price_minor: Option<i64>,
    pub currency: Option<String>,
    pub published_at: Option<time::OffsetDateTime>,
    pub rating_count: i64,
    pub rating_average: Option<f64>,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    stay: Option<(Date, Date)>,
    guests: Option<i16>,
    kind: Option<crate::enums::PropertyKind>,
) -> sqlx::Result<Vec<PublicPropertyRow>> {
    find(ex, org_id, None, stay, guests, kind).await
}

pub async fn published_homes(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*)::bigint
           FROM app.properties p
          WHERE p.org_id = $1
            AND p.published_at IS NOT NULL
            AND p.archived_at IS NULL
            AND (SELECT count(*) FROM app.listings l
                  WHERE l.org_id = p.org_id AND l.property_id = p.id
                    AND l.channel = 'direct' AND l.status = 'active') = 1",
    )
    .bind(org_id)
    .fetch_one(ex)
    .await
}

pub async fn by_slug(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    slug: &str,
) -> sqlx::Result<Option<PublicPropertyRow>> {
    Ok(find(ex, org_id, Some(slug), None, None, None)
        .await?
        .into_iter()
        .next())
}

async fn find(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    slug: Option<&str>,
    stay: Option<(Date, Date)>,
    guests: Option<i16>,
    kind: Option<crate::enums::PropertyKind>,
) -> sqlx::Result<Vec<PublicPropertyRow>> {
    let (from, to) = match stay {
        Some((from, to)) => (Some(from), Some(to)),
        None => (None, None),
    };
    sqlx::query_as(FIND)
        .bind(org_id)
        .bind(slug)
        .bind(from)
        .bind(to)
        .bind(guests)
        .bind(kind.map(crate::enums::PropertyKind::as_str))
        .fetch_all(ex)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PhotoRow {
    pub entity_id: Uuid,
    pub url: String,
    pub caption: String,
}

pub async fn photos(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Vec<PhotoRow>> {
    sqlx::query_as(
        "SELECT entity_id, url, caption FROM app.uploads
          WHERE org_id = $1 AND entity_type = 'property' AND entity_id = $2
            AND kind = 'image' AND is_public
          ORDER BY position, created_at DESC, id DESC",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_all(ex)
    .await
}

pub async fn photos_for(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_ids: &[Uuid],
) -> sqlx::Result<Vec<PhotoRow>> {
    sqlx::query_as(
        "SELECT entity_id, url, caption FROM app.uploads
          WHERE org_id = $1 AND entity_type = 'property' AND entity_id = ANY($2)
            AND kind = 'image' AND is_public
          ORDER BY entity_id, position, created_at DESC, id DESC",
    )
    .bind(org_id)
    .bind(property_ids)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct SpanRow {
    pub start: Date,
    pub end: Date,
}

pub async fn stay_spans(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SpanRow>> {
    sqlx::query_as(
        "SELECT r.check_in AS start, r.check_out AS end
           FROM app.reservations r
          WHERE r.org_id = $1 AND r.property_id = $2
            AND r.status <> 'cancelled'
            AND NOT (r.source = 'website' AND r.hold_expires_at IS NOT NULL
                     AND r.hold_expires_at <= clock_timestamp())
            AND r.stay && daterange($3::date, $4::date, '[)')
          ORDER BY r.check_in, r.id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct CategoryRow {
    pub cleanliness: Option<f64>,
    pub accuracy: Option<f64>,
    pub communication: Option<f64>,
    pub location: Option<f64>,
    pub value: Option<f64>,
}

pub async fn category_averages(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<CategoryRow> {
    sqlx::query_as(
        "SELECT avg(cleanliness)::float8 AS cleanliness,
                avg(accuracy)::float8 AS accuracy,
                avg(communication)::float8 AS communication,
                avg(location)::float8 AS location,
                avg(value)::float8 AS value
           FROM app.reviews
          WHERE org_id = $1 AND property_id = $2 AND status = 'published'",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_one(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PublicReviewRow {
    pub id: Uuid,
    pub display_name: String,
    pub stay_month: Date,
    pub overall: i16,
    pub comment: String,
    pub submitted_at: time::OffsetDateTime,
}

pub async fn published_reviews(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    after: Option<(time::OffsetDateTime, Uuid)>,
    fetch: i64,
) -> sqlx::Result<Vec<PublicReviewRow>> {
    let (after_at, after_id) = match after {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(
        "SELECT id, display_name, stay_month, overall, comment, submitted_at
           FROM app.reviews
          WHERE org_id = $1 AND property_id = $2 AND status = 'published'
            AND ($3::timestamptz IS NULL OR (submitted_at, id) < ($3, $4::uuid))
          ORDER BY submitted_at DESC, id DESC
          LIMIT $5",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(after_at)
    .bind(after_id)
    .bind(fetch)
    .fetch_all(ex)
    .await
}

pub async fn block_spans(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SpanRow>> {
    sqlx::query_as(
        "SELECT b.starts_on AS start, b.ends_on AS end
           FROM app.blocks b
          WHERE b.org_id = $1 AND b.property_id = $2
            AND b.span && daterange($3::date, $4::date, '[)')
          ORDER BY b.starts_on, b.id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}
