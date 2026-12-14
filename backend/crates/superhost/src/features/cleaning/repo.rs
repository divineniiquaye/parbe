use sqlx::PgExecutor;
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

use crate::enums::{CleaningKind, CleaningStatus};

macro_rules! task_select {
    ($tail:literal) => {
        concat!(
            "SELECT t.id, t.org_id, t.kind, t.status, t.scheduled_for, t.reservation_id, t.assignee_user_id,
                    u.name AS assignee_name, t.notes, t.issue_note, t.started_at, t.completed_at,
                    t.created_at, t.updated_at,
                    t.property_id, p.name AS property_name, p.check_in_time, p.check_out_time,
                    p.address_line1, p.address_line2, p.city, p.region, p.postal_code, p.country_code,
                    p.wifi_password, p.door_code,
                    (SELECT min(r.check_in) FROM app.reservations r
                      WHERE r.org_id = t.org_id AND r.property_id = t.property_id
                        AND r.status <> 'cancelled' AND r.check_in >= t.scheduled_for) AS next_check_in,
                    (SELECT count(*) FROM app.cleaning_task_items i WHERE i.task_id = t.id AND i.done) AS done_count,
                    (SELECT count(*) FROM app.cleaning_task_items i WHERE i.task_id = t.id) AS total_count,
                    (SELECT count(*) FROM app.uploads up
                      WHERE up.org_id = t.org_id AND up.entity_type = 'cleaning_task' AND up.entity_id = t.id) AS photo_count
               FROM app.cleaning_tasks t
               JOIN app.properties p ON p.id = t.property_id AND p.org_id = t.org_id
               LEFT JOIN app.users u ON u.id = t.assignee_user_id ",
            $tail
        )
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TaskRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub kind: CleaningKind,
    pub status: CleaningStatus,
    pub scheduled_for: Date,
    pub reservation_id: Option<Uuid>,
    pub assignee_user_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub notes: String,
    pub issue_note: String,
    pub started_at: Option<OffsetDateTime>,
    pub completed_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub property_id: Uuid,
    pub property_name: String,
    pub check_in_time: Time,
    pub check_out_time: Time,
    pub address_line1: String,
    pub address_line2: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country_code: Option<String>,
    pub wifi_password: String,
    pub door_code: String,
    pub next_check_in: Option<Date>,
    pub done_count: i64,
    pub total_count: i64,
    pub photo_count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ItemRow {
    pub id: Uuid,
    pub position: i32,
    pub label: String,
    pub done: bool,
    pub done_at: Option<OffsetDateTime>,
}

#[derive(Debug, Default, Clone)]
pub struct TaskFilter {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub status: Option<CleaningStatus>,
    pub property_id: Option<Uuid>,
    pub assignee: Option<Uuid>,
    pub unassigned: bool,
    pub after: Option<(Date, Uuid)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    f: &TaskFilter,
) -> sqlx::Result<Vec<TaskRow>> {
    let (after_date, after_id) = match f.after {
        Some((d, i)) => (Some(d), Some(i)),
        None => (None, None),
    };
    sqlx::query_as(task_select!(
        "WHERE t.org_id = $1
           AND ($2::date IS NULL OR t.scheduled_for >= $2)
           AND ($3::date IS NULL OR t.scheduled_for < $3)
           AND ($4::app.cleaning_status IS NULL OR t.status = $4)
           AND ($5::uuid IS NULL OR t.property_id = $5)
           AND ($6::uuid IS NULL OR t.assignee_user_id = $6)
           AND (NOT $7::bool OR t.assignee_user_id IS NULL)
           AND ($8::date IS NULL OR (t.scheduled_for, t.id) > ($8, $9::uuid))
         ORDER BY t.scheduled_for, t.id
         LIMIT $10"
    ))
    .bind(org_id)
    .bind(f.from)
    .bind(f.to)
    .bind(f.status)
    .bind(f.property_id)
    .bind(f.assignee)
    .bind(f.unassigned)
    .bind(after_date)
    .bind(after_id)
    .bind(f.fetch)
    .fetch_all(ex)
    .await
}

pub async fn get(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<Option<TaskRow>> {
    sqlx::query_as(task_select!("WHERE t.org_id = $1 AND t.id = $2"))
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn get_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<TaskRow>> {
    sqlx::query_as(task_select!(
        "WHERE t.org_id = $1 AND t.id = $2 FOR UPDATE OF t"
    ))
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn items(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    task_id: Uuid,
) -> sqlx::Result<Vec<ItemRow>> {
    sqlx::query_as(
        "SELECT id, position, label, done, done_at FROM app.cleaning_task_items
          WHERE org_id = $1 AND task_id = $2 ORDER BY position",
    )
    .bind(org_id)
    .bind(task_id)
    .fetch_all(ex)
    .await
}

pub async fn insert_turnover(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
    created_by: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks (org_id, property_id, reservation_id, kind, status, scheduled_for,
                                         assignee_user_id, created_by)
         SELECT r.org_id, r.property_id, r.id, 'turnover'::app.cleaning_kind, 'scheduled'::app.cleaning_status,
                r.check_out,
                (SELECT prev.assignee_user_id FROM app.cleaning_tasks prev
                  WHERE prev.org_id = r.org_id AND prev.property_id = r.property_id AND prev.kind = 'turnover'
                  ORDER BY prev.scheduled_for DESC, prev.created_at DESC
                  LIMIT 1),
                $3::uuid
           FROM app.reservations r
          WHERE r.org_id = $1 AND r.id = $2
         ON CONFLICT (reservation_id) DO NOTHING
         RETURNING id",
    )
    .bind(org_id)
    .bind(reservation_id)
    .bind(created_by)
    .fetch_optional(ex)
    .await
}

pub async fn insert_adhoc(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    scheduled_for: Date,
    assignee: Option<Uuid>,
    notes: &str,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.cleaning_tasks (org_id, property_id, kind, status, scheduled_for, assignee_user_id, notes, created_by)
         VALUES ($1, $2, 'adhoc', 'scheduled', $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(scheduled_for)
    .bind(assignee)
    .bind(notes)
    .bind(created_by)
    .fetch_one(ex)
    .await
}

pub async fn copy_checklist(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    task_id: Uuid,
    property_id: Uuid,
) -> sqlx::Result<u64> {
    sqlx::query(
        "INSERT INTO app.cleaning_task_items (org_id, task_id, position, label)
         SELECT c.org_id, $2::uuid, c.position, c.label
           FROM app.property_checklist_items c
          WHERE c.org_id = $1 AND c.property_id = $3
          ORDER BY c.position",
    )
    .bind(org_id)
    .bind(task_id)
    .bind(property_id)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

pub async fn update_fields(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    scheduled_for: Date,
    assignee: Option<Uuid>,
    notes: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.cleaning_tasks SET scheduled_for = $3, assignee_user_id = $4, notes = $5
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(scheduled_for)
    .bind(assignee)
    .bind(notes)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn set_status(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    status: CleaningStatus,
    issue_note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.cleaning_tasks
            SET status = $3,
                issue_note = COALESCE($4, issue_note),
                started_at = COALESCE(started_at, CASE WHEN $3 = 'in_progress'::app.cleaning_status THEN now() END),
                completed_at = CASE WHEN $3 = 'done'::app.cleaning_status THEN COALESCE(completed_at, now()) END
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(status)
    .bind(issue_note)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn set_item_done(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    task_id: Uuid,
    item_id: Uuid,
    done: bool,
    by: Uuid,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE app.cleaning_task_items
            SET done = $4,
                done_at = CASE WHEN $4 THEN now() END,
                done_by = CASE WHEN $4 THEN $5::uuid END
          WHERE org_id = $1 AND task_id = $2 AND id = $3 AND done <> $4",
    )
    .bind(org_id)
    .bind(task_id)
    .bind(item_id)
    .bind(done)
    .bind(by)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

pub async fn unassign_open_tasks(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE app.cleaning_tasks SET assignee_user_id = NULL
          WHERE org_id = $1 AND assignee_user_id = $2 AND status <> 'done'",
    )
    .bind(org_id)
    .bind(user_id)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

pub async fn task_for_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM app.cleaning_tasks WHERE org_id = $1 AND reservation_id = $2",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

pub async fn due(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    viewer: Option<Uuid>,
    until: Date,
    limit: i64,
) -> sqlx::Result<Vec<TaskRow>> {
    sqlx::query_as(task_select!(
        "WHERE t.org_id = $1
           AND t.status IN ('scheduled', 'in_progress', 'issue')
           AND t.scheduled_for <= $2
           AND ($3::uuid IS NULL OR t.assignee_user_id = $3)
         ORDER BY t.scheduled_for, t.id
         LIMIT $4"
    ))
    .bind(org_id)
    .bind(until)
    .bind(viewer)
    .bind(limit)
    .fetch_all(ex)
    .await
}

pub async fn due_count(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    viewer: Option<Uuid>,
    until: Date,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM app.cleaning_tasks t
          WHERE t.org_id = $1
            AND t.status IN ('scheduled', 'in_progress', 'issue')
            AND t.scheduled_for <= $2
            AND ($3::uuid IS NULL OR t.assignee_user_id = $3)",
    )
    .bind(org_id)
    .bind(until)
    .bind(viewer)
    .fetch_one(ex)
    .await
}
