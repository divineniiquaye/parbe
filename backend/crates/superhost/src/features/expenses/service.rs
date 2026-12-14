use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use superhost_domain::dates::{format_date, parse_date};
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use time::{Date, Duration};
use uuid::Uuid;

use super::dto::{
    CategoryTotal, CurrencyTotals, ExpenseCategory, ExpenseCreate, ExpenseGroup, ExpensePatch,
    ExpenseQuery, ExpenseTotals, ExpenseValues, ExpenseView, GroupTotals, PayeeKind, PayeeView,
    Period, PeriodView, PropertyTotal, RangeQuery,
};
use super::error;
use super::repo::{self, ExpenseRow, ListFilter, TotalRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::maintenance::service as maintenance_service;
use crate::features::properties;

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
const DELETERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin];

const DEFAULT_RANGE_DAYS: i64 = 30;
const MAX_RANGE_DAYS: i64 = 400;

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: ExpenseQuery,
) -> Result<Page<ExpenseView>, AppError> {
    require_role(actor, WRITERS)?;
    let range = match (query.from.as_deref(), query.to.as_deref()) {
        (None, None) => None,
        (Some(from), Some(to)) => Some(check_range(from, to)?),
        _ => return Err(error::invalid("from", "from and to must be given together")),
    };
    let limit = clamp_limit(query.limit);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<String, Uuid> = decode_cursor(raw)?;
            let date =
                parse_date(&key.t).ok_or_else(|| error::invalid("cursor", "invalid cursor"))?;
            Some((date, key.i))
        }
    };
    let filter = ListFilter {
        from: range.map(|(from, _)| from),
        to: range.map(|(_, to)| to),
        property_id: query.property_id,
        categories: categories_filter(query.category, query.group),
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |row: &ExpenseRow| SortKey {
        t: format_date(row.spent_on),
        i: row.id,
    });
    Ok(Page {
        data: page
            .data
            .into_iter()
            .map(view)
            .collect::<Result<Vec<_>, _>>()?,
        next_cursor: page.next_cursor,
    })
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<ExpenseView, AppError> {
    require_role(actor, WRITERS)?;
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(error::not_found)?;
    view(row)
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: ExpenseCreate,
) -> Result<ExpenseView, AppError> {
    require_role(actor, WRITERS)?;
    let values = input.into_values()?;
    let org = actor.org_id;

    check_ticket(db, actor, &values).await?;
    let mut tx = db.begin().await?;
    check_property_and_billing(&mut tx, org, &values).await?;
    let id = repo::insert(&mut tx, org, actor.user_id, &values).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "expense.create",
            entity_type: "expense",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&values)),
        },
    )
    .await?;
    let row = repo::get(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    tx.commit().await?;
    view(row)
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: ExpensePatch,
) -> Result<ExpenseView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;

    // The merged values are previewed from an unlocked read, and the ticket is checked on the pool
    // before the transaction opens. The locked read must then give the same property and ticket; if a
    // concurrent PATCH moved either, the check is stale and nothing is written.
    let before_row = repo::get(db, org, id).await?.ok_or_else(error::not_found)?;
    let preview = input.clone().apply(values_of(&before_row)?)?;
    check_ticket(db, actor, &preview).await?;

    let mut tx = db.begin().await?;
    let stored_row = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    let stored = values_of(&stored_row)?;
    let values = input.apply(stored.clone())?;
    if values.property_id != preview.property_id
        || values.maintenance_ticket_id != preview.maintenance_ticket_id
    {
        return Err(error::changed_concurrently());
    }
    check_property_and_billing(&mut tx, org, &values).await?;
    repo::update(&mut tx, org, id, &values).await?;

    let (before, after) = changed(&snapshot(&stored), &snapshot(&values));
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "expense.update",
            entity_type: "expense",
            entity_id: Some(id),
            before: Some(before),
            after: Some(after),
        },
    )
    .await?;
    let row = repo::get(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    tx.commit().await?;
    view(row)
}

pub async fn delete(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, DELETERS)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let row = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(error::not_found)?;
    let stored = values_of(&row)?;
    repo::delete(&mut tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "expense.delete",
            entity_type: "expense",
            entity_id: Some(id),
            before: Some(snapshot(&stored)),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn summary(
    db: &PgPool,
    actor: &Actor,
    query: RangeQuery,
) -> Result<ExpenseTotals, AppError> {
    require_role(actor, WRITERS)?;
    let (from, to) = match (query.from.as_deref(), query.to.as_deref()) {
        (None, None) => {
            let today = repo::local_today(db).await?;
            (
                today - Duration::days(DEFAULT_RANGE_DAYS - 1),
                today + Duration::days(1),
            )
        }
        (Some(from), Some(to)) => check_range(from, to)?,
        _ => return Err(error::invalid("from", "from and to must be given together")),
    };
    totals(db, actor, from, to).await
}

pub async fn totals(
    db: &PgPool,
    actor: &Actor,
    from: Date,
    to: Date,
) -> Result<ExpenseTotals, AppError> {
    require_role(actor, WRITERS)?;
    let rows = repo::totals(db, actor.org_id, from, to).await?;
    build_totals(from, to, rows)
}

// ---------------------------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------------------------

async fn check_property_and_billing(
    conn: &mut PgConnection,
    org: Uuid,
    values: &ExpenseValues,
) -> Result<(), AppError> {
    properties::service::ensure_exists(conn, org, values.property_id).await?;
    if values.period.is_none() && values.category.group() == ExpenseGroup::Bill {
        return Err(error::billing_period_required());
    }
    Ok(())
}

async fn check_ticket(db: &PgPool, actor: &Actor, values: &ExpenseValues) -> Result<(), AppError> {
    let Some(ticket) = values.maintenance_ticket_id else {
        return Ok(());
    };
    let detail = maintenance_service::get(db, actor, ticket).await?;
    if detail.ticket.property.id == values.property_id {
        Ok(())
    } else {
        Err(error::ticket_property_mismatch())
    }
}

fn check_range(from: &str, to: &str) -> Result<(Date, Date), AppError> {
    let from_date =
        parse_date(from).ok_or_else(|| error::invalid("from", "must be a date as YYYY-MM-DD"))?;
    let to_date =
        parse_date(to).ok_or_else(|| error::invalid("to", "must be a date as YYYY-MM-DD"))?;
    let days = (to_date - from_date).whole_days();
    if !(1..=MAX_RANGE_DAYS).contains(&days) {
        return Err(error::invalid("to", "must be 1 to 400 days after from"));
    }
    Ok((from_date, to_date))
}

fn categories_filter(
    category: Option<ExpenseCategory>,
    group: Option<ExpenseGroup>,
) -> Option<Vec<String>> {
    match (category, group) {
        (None, None) => None,
        (Some(category), None) => Some(vec![category.as_str().to_owned()]),
        (None, Some(group)) => Some(
            ExpenseCategory::ALL
                .into_iter()
                .filter(|category| category.group() == group)
                .map(|category| category.as_str().to_owned())
                .collect(),
        ),
        (Some(category), Some(group)) => Some(if category.group() == group {
            vec![category.as_str().to_owned()]
        } else {
            Vec::new()
        }),
    }
}

// ---------------------------------------------------------------------------------------------
// Mapping and audit snapshots
// ---------------------------------------------------------------------------------------------

fn view(row: ExpenseRow) -> Result<ExpenseView, AppError> {
    let category = category_of(&row.category)?;
    let kind = payee_kind_of(&row.payee_kind)?;
    Ok(ExpenseView {
        id: row.id,
        property_id: row.property_id,
        property_name: row.property_name,
        category,
        group: category.group(),
        spent_on: row.spent_on,
        amount_minor: row.amount_minor,
        currency: row.currency,
        payee: PayeeView {
            name: row.payee_name,
            kind,
        },
        description: row.description,
        reference: row.reference,
        period: match (row.period_start, row.period_end) {
            (Some(start), Some(end)) => Some(PeriodView { start, end }),
            _ => None,
        },
        maintenance_ticket_id: row.maintenance_ticket_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn values_of(row: &ExpenseRow) -> Result<ExpenseValues, AppError> {
    Ok(ExpenseValues {
        property_id: row.property_id,
        category: category_of(&row.category)?,
        spent_on: row.spent_on,
        amount_minor: row.amount_minor,
        currency: row.currency.clone(),
        payee_name: row.payee_name.clone(),
        payee_kind: payee_kind_of(&row.payee_kind)?,
        description: row.description.clone(),
        reference: row.reference.clone(),
        period: match (row.period_start, row.period_end) {
            (Some(start), Some(end)) => Some(Period { start, end }),
            _ => None,
        },
        maintenance_ticket_id: row.maintenance_ticket_id,
    })
}

fn category_of(raw: &str) -> Result<ExpenseCategory, AppError> {
    ExpenseCategory::parse(raw).ok_or_else(|| AppError::internal("unknown expense category"))
}

fn payee_kind_of(raw: &str) -> Result<PayeeKind, AppError> {
    PayeeKind::parse(raw).ok_or_else(|| AppError::internal("unknown payee kind"))
}

fn snapshot(values: &ExpenseValues) -> Value {
    json!({
        "propertyId": values.property_id,
        "category": values.category.as_str(),
        "spentOn": format_date(values.spent_on),
        "amountMinor": values.amount_minor,
        "currency": values.currency,
        "payee": { "name": values.payee_name, "kind": values.payee_kind.as_str() },
        "description": values.description,
        "reference": values.reference,
        "period": values.period.map(|period| json!({
            "start": format_date(period.start),
            "end": format_date(period.end),
        })),
        "maintenanceTicketId": values.maintenance_ticket_id,
    })
}

fn changed(before: &Value, after: &Value) -> (Value, Value) {
    let (Some(old), Some(new)) = (before.as_object(), after.as_object()) else {
        return (json!({}), json!({}));
    };
    let mut before_out = Map::new();
    let mut after_out = Map::new();
    for (key, value) in new {
        if old.get(key) != Some(value) {
            before_out.insert(key.clone(), old.get(key).cloned().unwrap_or(Value::Null));
            after_out.insert(key.clone(), value.clone());
        }
    }
    (Value::Object(before_out), Value::Object(after_out))
}

fn build_totals(from: Date, to: Date, rows: Vec<TotalRow>) -> Result<ExpenseTotals, AppError> {
    let mut by_currency: Vec<CurrencyTotals> = Vec::new();
    for row in rows {
        let category = category_of(&row.category)?;
        let group = category.group();
        if by_currency.last().map(|entry| entry.currency.as_str()) != Some(row.currency.as_str()) {
            by_currency.push(CurrencyTotals {
                currency: row.currency.clone(),
                total_minor: 0,
                by_group: GroupTotals::default(),
                by_category: Vec::new(),
                by_property: Vec::new(),
            });
        }
        let Some(entry) = by_currency.last_mut() else {
            return Err(AppError::internal("expense totals out of order"));
        };
        entry.total_minor = checked(entry.total_minor, row.total_minor)?;
        add_to_group(&mut entry.by_group, group, row.total_minor)?;
        match entry
            .by_category
            .iter_mut()
            .find(|c| c.category == category)
        {
            Some(existing) => {
                existing.total_minor = checked(existing.total_minor, row.total_minor)?;
            }
            None => entry.by_category.push(CategoryTotal {
                category,
                group,
                total_minor: row.total_minor,
            }),
        }
        match entry
            .by_property
            .iter_mut()
            .find(|p| p.property_id == row.property_id)
        {
            Some(existing) => {
                existing.total_minor = checked(existing.total_minor, row.total_minor)?;
            }
            None => entry.by_property.push(PropertyTotal {
                property_id: row.property_id,
                property_name: row.property_name,
                total_minor: row.total_minor,
            }),
        }
    }
    for entry in &mut by_currency {
        entry.by_category.sort_by_key(|c| c.category);
    }
    Ok(ExpenseTotals {
        from,
        to,
        by_currency,
    })
}

fn add_to_group(
    groups: &mut GroupTotals,
    group: ExpenseGroup,
    amount: i64,
) -> Result<(), AppError> {
    let slot = match group {
        ExpenseGroup::Bill => &mut groups.bill,
        ExpenseGroup::Repair => &mut groups.repair,
        ExpenseGroup::Supply => &mut groups.supply,
        ExpenseGroup::Other => &mut groups.other,
    };
    *slot = checked(*slot, amount)?;
    Ok(())
}

fn checked(total: i64, amount: i64) -> Result<i64, AppError> {
    total
        .checked_add(amount)
        .ok_or_else(|| AppError::internal("expense total overflow"))
}
