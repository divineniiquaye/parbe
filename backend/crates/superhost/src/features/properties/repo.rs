use sqlx::PgExecutor;
use time::{OffsetDateTime, Time};
use uuid::Uuid;

macro_rules! property_select {
    ($tail:literal) => {
        concat!(
            "SELECT p.id, p.kind, p.space_type, p.name, p.address_line1, p.address_line2, p.city, p.region,
                    p.postal_code, p.country_code, p.timezone, p.bedrooms, p.bathrooms, p.half_bathrooms,
                    p.max_guests, p.check_in_time, p.check_out_time, p.wifi_name, p.wifi_password,
                    p.door_code, p.parking_info, p.house_rules, p.amenities, p.notes, p.archived_at,
                    p.created_at, p.updated_at,
                    (SELECT count(*) FROM app.listings l WHERE l.property_id = p.id) AS listing_count,
                    (SELECT u.url FROM app.uploads u
                      WHERE u.org_id = p.org_id AND u.entity_type = 'property'
                        AND u.entity_id = p.id AND u.kind = 'image'
                      ORDER BY u.created_at DESC, u.id DESC LIMIT 1) AS cover_photo_url
               FROM app.properties p ",
            $tail
        )
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PropertyRow {
    pub id: Uuid,
    pub kind: crate::enums::PropertyKind,
    pub space_type: Option<crate::enums::SpaceType>,
    pub name: String,
    pub address_line1: String,
    pub address_line2: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country_code: Option<String>,
    pub timezone: String,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub half_bathrooms: i16,
    pub max_guests: i16,
    pub check_in_time: Time,
    pub check_out_time: Time,
    pub wifi_name: String,
    pub wifi_password: String,
    pub door_code: String,
    pub parking_info: String,
    pub house_rules: String,
    pub amenities: Vec<String>,
    pub notes: String,
    pub archived_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub listing_count: i64,
    pub cover_photo_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PropertyValues {
    pub kind: crate::enums::PropertyKind,
    pub space_type: Option<crate::enums::SpaceType>,
    pub name: String,
    pub address_line1: String,
    pub address_line2: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country_code: Option<String>,
    pub timezone: String,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub half_bathrooms: i16,
    pub max_guests: i16,
    pub check_in_time: Time,
    pub check_out_time: Time,
    pub wifi_name: String,
    pub wifi_password: String,
    pub door_code: String,
    pub parking_info: String,
    pub house_rules: String,
    pub amenities: Vec<String>,
    pub notes: String,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    include_archived: bool,
) -> sqlx::Result<Vec<PropertyRow>> {
    sqlx::query_as(property_select!(
        "WHERE p.org_id = $1 AND ($2 OR p.archived_at IS NULL) ORDER BY p.name, p.id"
    ))
    .bind(org_id)
    .bind(include_archived)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PropertyRow>> {
    sqlx::query_as(property_select!("WHERE p.org_id = $1 AND p.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PropertyRow>> {
    sqlx::query_as(property_select!(
        "WHERE p.org_id = $1 AND p.id = $2 FOR UPDATE"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn archived_state(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "SELECT archived_at IS NOT NULL FROM app.properties WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    v: &PropertyValues,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.properties (
             org_id, name, address_line1, address_line2, city, region, postal_code, country_code,
             timezone, bedrooms, bathrooms, half_bathrooms, max_guests, check_in_time, check_out_time,
             wifi_name, wifi_password, door_code, parking_info, house_rules, amenities, notes, kind,
             space_type)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                 $16, $17, $18, $19, $20, $21, $22, $23, $24)
         RETURNING id",
    )
    .bind(org_id)
    .bind(&v.name)
    .bind(&v.address_line1)
    .bind(&v.address_line2)
    .bind(&v.city)
    .bind(&v.region)
    .bind(&v.postal_code)
    .bind(&v.country_code)
    .bind(&v.timezone)
    .bind(v.bedrooms)
    .bind(v.bathrooms)
    .bind(v.half_bathrooms)
    .bind(v.max_guests)
    .bind(v.check_in_time)
    .bind(v.check_out_time)
    .bind(&v.wifi_name)
    .bind(&v.wifi_password)
    .bind(&v.door_code)
    .bind(&v.parking_info)
    .bind(&v.house_rules)
    .bind(&v.amenities)
    .bind(&v.notes)
    .bind(v.kind)
    .bind(v.space_type)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    v: &PropertyValues,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.properties SET
             name = $3, address_line1 = $4, address_line2 = $5, city = $6, region = $7, postal_code = $8,
             country_code = $9, timezone = $10, bedrooms = $11, bathrooms = $12, half_bathrooms = $13,
             max_guests = $14, check_in_time = $15, check_out_time = $16, wifi_name = $17,
             wifi_password = $18, door_code = $19, parking_info = $20, house_rules = $21,
             amenities = $22, notes = $23, kind = $24, space_type = $25
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(&v.name)
    .bind(&v.address_line1)
    .bind(&v.address_line2)
    .bind(&v.city)
    .bind(&v.region)
    .bind(&v.postal_code)
    .bind(&v.country_code)
    .bind(&v.timezone)
    .bind(v.bedrooms)
    .bind(v.bathrooms)
    .bind(v.half_bathrooms)
    .bind(v.max_guests)
    .bind(v.check_in_time)
    .bind(v.check_out_time)
    .bind(&v.wifi_name)
    .bind(&v.wifi_password)
    .bind(&v.door_code)
    .bind(&v.parking_info)
    .bind(&v.house_rules)
    .bind(&v.amenities)
    .bind(&v.notes)
    .bind(v.kind)
    .bind(v.space_type)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn archive(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE app.properties SET archived_at = COALESCE(archived_at, now()) WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .execute(ex)
        .await
        .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChecklistRow {
    pub id: Uuid,
    pub position: i32,
    pub label: String,
}

pub async fn checklist(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<Vec<ChecklistRow>> {
    sqlx::query_as(
        "SELECT id, position, label FROM app.property_checklist_items
          WHERE org_id = $1 AND property_id = $2
          ORDER BY position",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_all(ex)
    .await
}

pub async fn clear_checklist(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app.property_checklist_items WHERE org_id = $1 AND property_id = $2")
        .bind(org_id)
        .bind(property_id)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn insert_checklist_item(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    position: i32,
    label: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO app.property_checklist_items (org_id, property_id, position, label)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(position)
    .bind(label)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn org_timezone(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT timezone FROM app.organizations WHERE id = $1")
        .bind(org_id)
        .fetch_one(ex)
        .await
}

pub async fn max_guests(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<i16>> {
    sqlx::query_scalar("SELECT max_guests FROM app.properties WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}
