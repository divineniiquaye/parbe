use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{TicketPriority, TicketStatus};

macro_rules! ticket_select {
    ($tail:literal) => {
        concat!(
            "SELECT t.id, t.org_id, t.property_id, p.name AS property_name, t.title, t.description,
                    t.priority, t.status, t.assignee_user_id, a.name AS assignee_name, t.vendor_name,
                    t.cost_minor, t.cost_currency, t.reported_by, r.name AS reported_by_name,
                    t.cleaning_task_id, t.resolved_at, t.created_at, t.updated_at,
                    (SELECT count(*) FROM app.ticket_comments c WHERE c.ticket_id = t.id) AS comment_count,
                    (SELECT count(*) FROM app.uploads up
                      WHERE up.org_id = t.org_id AND up.entity_type = 'maintenance_ticket' AND up.entity_id = t.id)
                      AS photo_count,
                    CASE t.priority WHEN 'urgent' THEN 4 WHEN 'high' THEN 3 WHEN 'medium' THEN 2 ELSE 1 END AS priority_rank
               FROM app.maintenance_tickets t
               JOIN app.properties p ON p.id = t.property_id AND p.org_id = t.org_id
               JOIN app.users r ON r.id = t.reported_by
               LEFT JOIN app.users a ON a.id = t.assignee_user_id ",
            $tail
        )
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TicketRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub title: String,
    pub description: String,
    pub priority: TicketPriority,
    pub status: TicketStatus,
    pub assignee_user_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub vendor_name: String,
    pub cost_minor: Option<i64>,
    pub cost_currency: Option<String>,
    pub reported_by: Uuid,
    pub reported_by_name: String,
    pub cleaning_task_id: Option<Uuid>,
    pub resolved_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub comment_count: i64,
    pub photo_count: i64,
    pub priority_rank: i32,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CommentRow {
    pub id: Uuid,
    pub author_user_id: Uuid,
    pub author_name: String,
    pub body: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Default, Clone)]
pub struct TicketFilter {
    pub status: Option<TicketStatus>,
    pub priority: Option<TicketPriority>,
    pub property_id: Option<Uuid>,
    pub assignee: Option<Uuid>,
    pub unassigned: bool,
    pub open_only: bool,
    pub viewer: Option<Uuid>,
    pub viewer_reported_only: bool,
    pub after: Option<(i32, OffsetDateTime, Uuid)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    f: &TicketFilter,
) -> sqlx::Result<Vec<TicketRow>> {
    let (after_rank, after_at, after_id) = match f.after {
        Some((rank, at, id)) => (Some(rank), Some(at), Some(id)),
        None => (None, None, None),
    };
    sqlx::query_as(ticket_select!(
        "WHERE t.org_id = $1
           AND ($2::app.ticket_status IS NULL OR t.status = $2)
           AND ($3::app.ticket_priority IS NULL OR t.priority = $3)
           AND ($4::uuid IS NULL OR t.property_id = $4)
           AND ($5::uuid IS NULL OR t.assignee_user_id = $5)
           AND (NOT $6::bool OR t.assignee_user_id IS NULL)
           AND (NOT $7::bool OR t.status <> 'resolved')
           AND ($8::uuid IS NULL OR t.reported_by = $8 OR (NOT $9::bool AND t.assignee_user_id = $8))
           AND ($10::int IS NULL
                OR (CASE t.priority WHEN 'urgent' THEN 4 WHEN 'high' THEN 3 WHEN 'medium' THEN 2 ELSE 1 END,
                    t.created_at, t.id) < ($10::int, $11::timestamptz, $12::uuid))
         ORDER BY priority_rank DESC, t.created_at DESC, t.id DESC
         LIMIT $13"
    ))
    .bind(org_id)
    .bind(f.status)
    .bind(f.priority)
    .bind(f.property_id)
    .bind(f.assignee)
    .bind(f.unassigned)
    .bind(f.open_only)
    .bind(f.viewer)
    .bind(f.viewer_reported_only)
    .bind(after_rank)
    .bind(after_at)
    .bind(after_id)
    .bind(f.fetch)
    .fetch_all(ex)
    .await
}

pub async fn get(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<TicketRow>> {
    sqlx::query_as(ticket_select!("WHERE t.org_id = $1 AND t.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<TicketRow>> {
    sqlx::query_as(ticket_select!(
        "WHERE t.org_id = $1 AND t.id = $2 FOR UPDATE OF t"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn comments(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    ticket_id: Uuid,
) -> sqlx::Result<Vec<CommentRow>> {
    sqlx::query_as(
        "SELECT c.id, c.author_user_id, u.name AS author_name, c.body, c.created_at
           FROM app.ticket_comments c
           JOIN app.users u ON u.id = c.author_user_id
          WHERE c.org_id = $1 AND c.ticket_id = $2
          ORDER BY c.created_at, c.id",
    )
    .bind(org_id)
    .bind(ticket_id)
    .fetch_all(ex)
    .await
}

pub async fn insert_comment(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    ticket_id: Uuid,
    author: Uuid,
    body: &str,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.ticket_comments (org_id, ticket_id, author_user_id, body)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(org_id)
    .bind(ticket_id)
    .bind(author)
    .bind(body)
    .fetch_one(ex)
    .await
}

pub struct TicketWrite<'a> {
    pub property_id: Uuid,
    pub title: &'a str,
    pub description: &'a str,
    pub priority: TicketPriority,
    pub status: TicketStatus,
    pub assignee: Option<Uuid>,
    pub vendor_name: &'a str,
    pub cost: Option<(i64, &'a str)>,
    pub cleaning_task_id: Option<Uuid>,
    pub resolved_at: Option<OffsetDateTime>,
}

pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reported_by: Uuid,
    w: &TicketWrite<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.maintenance_tickets (org_id, property_id, title, description, priority, status,
             assignee_user_id, vendor_name, cost_minor, cost_currency, reported_by, cleaning_task_id, resolved_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         RETURNING id",
    )
    .bind(org_id)
    .bind(w.property_id)
    .bind(w.title)
    .bind(w.description)
    .bind(w.priority)
    .bind(w.status)
    .bind(w.assignee)
    .bind(w.vendor_name)
    .bind(w.cost.map(|c| c.0))
    .bind(w.cost.map(|c| c.1))
    .bind(reported_by)
    .bind(w.cleaning_task_id)
    .bind(w.resolved_at)
    .fetch_one(ex)
    .await
}

pub async fn update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    w: &TicketWrite<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.maintenance_tickets
            SET property_id = $3, title = $4, description = $5, priority = $6, status = $7,
                assignee_user_id = $8, vendor_name = $9, cost_minor = $10, cost_currency = $11,
                cleaning_task_id = $12, resolved_at = $13
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(w.property_id)
    .bind(w.title)
    .bind(w.description)
    .bind(w.priority)
    .bind(w.status)
    .bind(w.assignee)
    .bind(w.vendor_name)
    .bind(w.cost.map(|c| c.0))
    .bind(w.cost.map(|c| c.1))
    .bind(w.cleaning_task_id)
    .bind(w.resolved_at)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn cleaning_task_exists(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM app.cleaning_tasks WHERE org_id = $1 AND id = $2)",
    )
    .bind(org_id)
    .bind(id)
    .fetch_one(ex)
    .await
}

pub async fn unassign_open_tickets(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE app.maintenance_tickets SET assignee_user_id = NULL
          WHERE org_id = $1 AND assignee_user_id = $2 AND status <> 'resolved'",
    )
    .bind(org_id)
    .bind(user_id)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

pub async fn open_summary(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    viewer: Option<Uuid>,
) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE t.priority = 'urgent')
           FROM app.maintenance_tickets t
          WHERE t.org_id = $1 AND t.status <> 'resolved'
            AND ($2::uuid IS NULL OR t.reported_by = $2 OR t.assignee_user_id = $2)",
    )
    .bind(org_id)
    .bind(viewer)
    .fetch_one(ex)
    .await
}

pub async fn open_top(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    viewer: Option<Uuid>,
    limit: i64,
) -> sqlx::Result<Vec<TicketRow>> {
    sqlx::query_as(ticket_select!(
        "WHERE t.org_id = $1 AND t.status <> 'resolved'
           AND ($2::uuid IS NULL OR t.reported_by = $2 OR t.assignee_user_id = $2)
         ORDER BY priority_rank DESC, t.created_at ASC, t.id ASC
         LIMIT $3"
    ))
    .bind(org_id)
    .bind(viewer)
    .bind(limit)
    .fetch_all(ex)
    .await
}
