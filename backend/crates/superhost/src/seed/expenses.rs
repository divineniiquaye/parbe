use time::{Date, Duration};
use uuid::Uuid;

use super::SeedError;
use super::Tx;
use super::spec;

pub(super) async fn demo_org(
    tx: &mut Tx<'_>,
    org: Uuid,
    owner: Uuid,
    properties: &[Uuid],
    tickets: &[Uuid],
    today: Date,
) -> Result<usize, SeedError> {
    for expense in &spec::EXPENSES {
        let (period_start, period_end) = match expense.period {
            Some((start, end)) => (
                Some(today + Duration::days(start)),
                Some(today + Duration::days(end)),
            ),
            None => (None, None),
        };
        let ticket = expense.ticket.map(|index| tickets[index]);
        sqlx::query(
            "INSERT INTO app.expenses (
                 org_id, property_id, category, spent_on, amount_minor, currency, payee_name,
                 payee_kind, description, period_start, period_end, maintenance_ticket_id,
                 created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(org)
        .bind(properties[expense.property])
        .bind(expense.category)
        .bind(today + Duration::days(expense.spent_days))
        .bind(expense.amount_minor)
        .bind(expense.currency)
        .bind(expense.payee)
        .bind(expense.payee_kind)
        .bind(expense.description)
        .bind(period_start)
        .bind(period_end)
        .bind(ticket)
        .bind(owner)
        .execute(&mut **tx)
        .await?;
    }
    Ok(spec::EXPENSES.len())
}
