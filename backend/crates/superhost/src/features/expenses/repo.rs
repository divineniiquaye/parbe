use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::dto::ExpenseValues;

macro_rules! expense_select {
    ($tail:literal) => {
        concat!(
            "SELECT e.id, e.property_id, p.name AS property_name, e.category, e.spent_on,
                    e.amount_minor, e.currency::text AS currency, e.payee_name, e.payee_kind,
                    e.description, e.reference, e.period_start, e.period_end,
                    e.maintenance_ticket_id, e.created_at, e.updated_at
               FROM app.expenses e
               JOIN app.properties p ON p.id = e.property_id AND p.org_id = e.org_id ",
            $tail
        )
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExpenseRow {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub category: String,
    pub spent_on: Date,
    pub amount_minor: i64,
    pub currency: String,
    pub payee_name: String,
    pub payee_kind: String,
    pub description: String,
    pub reference: String,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub maintenance_ticket_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Default, Clone)]
pub struct ListFilter {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub property_id: Option<Uuid>,
    pub categories: Option<Vec<String>>,
    pub after: Option<(Date, Uuid)>,
    pub fetch: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TotalRow {
    pub currency: String,
    pub category: String,
    pub property_id: Uuid,
    pub property_name: String,
    pub total_minor: i64,
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ExpenseRow>> {
    sqlx::query_as(expense_select!("WHERE e.org_id = $1 AND e.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ExpenseRow>> {
    sqlx::query_as(expense_select!(
        "WHERE e.org_id = $1 AND e.id = $2 FOR UPDATE OF e"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    filter: &ListFilter,
) -> sqlx::Result<Vec<ExpenseRow>> {
    let (after_date, after_id) = match filter.after {
        Some((date, id)) => (Some(date), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(expense_select!(
        "WHERE e.org_id = $1
           AND ($2::date IS NULL OR e.spent_on >= $2)
           AND ($3::date IS NULL OR e.spent_on < $3)
           AND ($4::uuid IS NULL OR e.property_id = $4)
           AND ($5::text[] IS NULL OR e.category = ANY($5::text[]))
           AND ($6::date IS NULL OR e.spent_on < $6 OR (e.spent_on = $6 AND e.id > $7::uuid))
         ORDER BY e.spent_on DESC, e.id
         LIMIT $8"
    ))
    .bind(org_id)
    .bind(filter.from)
    .bind(filter.to)
    .bind(filter.property_id)
    .bind(filter.categories.as_deref())
    .bind(after_date)
    .bind(after_id)
    .bind(filter.fetch)
    .fetch_all(ex)
    .await
}

pub async fn totals(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<TotalRow>> {
    sqlx::query_as(
        "SELECT e.currency::text AS currency, e.category, e.property_id, p.name AS property_name,
                sum(e.amount_minor)::bigint AS total_minor
           FROM app.expenses e
           JOIN app.properties p ON p.id = e.property_id AND p.org_id = e.org_id
          WHERE e.org_id = $1 AND e.spent_on >= $2 AND e.spent_on < $3
          GROUP BY e.currency, e.category, e.property_id, p.name
          ORDER BY e.currency, e.category, p.name, e.property_id",
    )
    .bind(org_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

pub async fn insert(
    conn: &mut PgConnection,
    org_id: Uuid,
    created_by: Uuid,
    values: &ExpenseValues,
) -> sqlx::Result<Uuid> {
    let (period_start, period_end) = match values.period {
        Some(period) => (Some(period.start), Some(period.end)),
        None => (None, None),
    };
    sqlx::query_scalar(
        "INSERT INTO app.expenses (
             org_id, property_id, category, spent_on, amount_minor, currency, payee_name,
             payee_kind, description, reference, period_start, period_end,
             maintenance_ticket_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id",
    )
    .bind(org_id)
    .bind(values.property_id)
    .bind(values.category.as_str())
    .bind(values.spent_on)
    .bind(values.amount_minor)
    .bind(&values.currency)
    .bind(&values.payee_name)
    .bind(values.payee_kind.as_str())
    .bind(&values.description)
    .bind(&values.reference)
    .bind(period_start)
    .bind(period_end)
    .bind(values.maintenance_ticket_id)
    .bind(created_by)
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    org_id: Uuid,
    id: Uuid,
    values: &ExpenseValues,
) -> sqlx::Result<u64> {
    let (period_start, period_end) = match values.period {
        Some(period) => (Some(period.start), Some(period.end)),
        None => (None, None),
    };
    sqlx::query(
        "UPDATE app.expenses
            SET property_id = $3, category = $4, spent_on = $5, amount_minor = $6,
                currency = $7, payee_name = $8, payee_kind = $9, description = $10,
                reference = $11, period_start = $12, period_end = $13,
                maintenance_ticket_id = $14
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(values.property_id)
    .bind(values.category.as_str())
    .bind(values.spent_on)
    .bind(values.amount_minor)
    .bind(&values.currency)
    .bind(&values.payee_name)
    .bind(values.payee_kind.as_str())
    .bind(&values.description)
    .bind(&values.reference)
    .bind(period_start)
    .bind(period_end)
    .bind(values.maintenance_ticket_id)
    .execute(conn)
    .await
    .map(|done| done.rows_affected())
}

pub async fn delete(conn: &mut PgConnection, org_id: Uuid, id: Uuid) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM app.expenses WHERE org_id = $1 AND id = $2")
        .bind(org_id)
        .bind(id)
        .execute(conn)
        .await
        .map(|done| done.rows_affected())
}

pub async fn local_today(ex: impl PgExecutor<'_>) -> sqlx::Result<Date> {
    sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Africa/Accra')::date")
        .fetch_one(ex)
        .await
}
