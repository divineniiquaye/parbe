use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor, PgPool};
use superhost_domain::dates::format_date;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::Date;
use uuid::Uuid;

use super::dto::{
    CleaningTaskView, ItemView, Progress, PropertyRef, StatusInput, TaskCreate, TaskPatch,
    TaskQuery, UserRef, parse_day,
};
use super::error;
use super::repo::{self, ItemRow, TaskFilter, TaskRow};
use crate::audit::{self, Change};
use crate::auth::{Actor, repo as auth_repo};
use crate::authz::{can_view_property_secrets, require_role};
use crate::enums::{CleaningStatus, MemberRole};
use crate::error::AppError;
use crate::features::properties;
use crate::features::properties::dto::{Access, Address};

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
const ASSIGNABLE: &[MemberRole] = &[
    MemberRole::Cleaner,
    MemberRole::Manager,
    MemberRole::Admin,
    MemberRole::Owner,
];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

fn is_writer(actor: &Actor) -> bool {
    WRITERS.contains(&actor.role)
}

fn can_see(actor: &Actor, row: &TaskRow) -> bool {
    match actor.role {
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager => true,
        MemberRole::Cleaner => row.assignee_user_id == Some(actor.user_id),
        MemberRole::Support | MemberRole::Maintenance => false,
    }
}

fn deny_support(actor: &Actor) -> Result<(), AppError> {
    if actor.role == MemberRole::Support {
        Err(ApiError::forbidden().into())
    } else {
        Ok(())
    }
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: TaskQuery,
) -> Result<Page<CleaningTaskView>, AppError> {
    deny_support(actor)?;
    if actor.role == MemberRole::Maintenance {
        return Ok(Page {
            data: Vec::new(),
            next_cursor: None,
        });
    }
    let limit = clamp_limit(query.limit);
    let from = query
        .from
        .as_deref()
        .map(|d| parse_day(d, "from"))
        .transpose()?;
    let to = query
        .to
        .as_deref()
        .map(|d| parse_day(d, "to"))
        .transpose()?;
    let (mut assignee, mut unassigned) = match query.assignee.as_deref() {
        None => (None, false),
        Some("me") => (Some(actor.user_id), false),
        Some("unassigned") => (None, true),
        Some(raw) => (Some(parse_user(raw)?), false),
    };
    if actor.role == MemberRole::Cleaner {
        // A cleaner only ever lists their own tasks, whatever the filter said.
        assignee = Some(actor.user_id);
        unassigned = false;
    }
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<String, Uuid> = decode_cursor(raw)?;
            Some((parse_day(&key.t, "cursor")?, key.i))
        }
    };
    let filter = TaskFilter {
        from,
        to,
        status: query.status,
        property_id: query.property_id,
        assignee,
        unassigned,
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |r: &TaskRow| SortKey {
        t: format_date(r.scheduled_for),
        i: r.id,
    });
    let mut data = Vec::with_capacity(page.data.len());
    for row in page.data {
        let visible = vault_visible(db, actor, &row).await?;
        data.push(view(row, Vec::new(), visible));
    }
    Ok(Page {
        data,
        next_cursor: page.next_cursor,
    })
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<CleaningTaskView, AppError> {
    deny_support(actor)?;
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    if !can_see(actor, &row) {
        return Err(not_found());
    }
    let items = repo::items(db, actor.org_id, id).await?;
    let visible = vault_visible(db, actor, &row).await?;
    Ok(view(
        row,
        items.into_iter().map(item_view).collect(),
        visible,
    ))
}

pub async fn create_adhoc(
    db: &PgPool,
    actor: &Actor,
    input: TaskCreate,
) -> Result<CleaningTaskView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;
    let day = parse_day(&input.scheduled_for, "scheduledFor")?;
    let notes = notes_text(input.notes.as_deref())?;

    let mut tx = db.begin().await?;
    properties::service::ensure_active(&mut tx, org, input.property_id).await?;
    if let Some(assignee) = input.assignee_user_id {
        ensure_assignable(&mut tx, org, assignee).await?;
    }
    let id = repo::insert_adhoc(
        &mut *tx,
        org,
        input.property_id,
        day,
        input.assignee_user_id,
        &notes,
        actor.user_id,
    )
    .await?;
    repo::copy_checklist(&mut *tx, org, id, input.property_id).await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    let items = repo::items(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "cleaning.create",
            entity_type: "cleaning_task",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(row, items.into_iter().map(item_view).collect(), true))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: TaskPatch,
) -> Result<CleaningTaskView, AppError> {
    require_role(actor, WRITERS)?;
    let org = actor.org_id;
    let scheduled = input
        .scheduled_for
        .as_deref()
        .map(|d| parse_day(d, "scheduledFor"))
        .transpose()?;
    let notes = match &input.notes {
        Some(raw) => Some(notes_text(Some(raw))?),
        None => None,
    };

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    let assignee = match input.assignee_user_id {
        None => before.assignee_user_id,
        Some(None) => None,
        Some(Some(user)) => {
            ensure_assignable(&mut tx, org, user).await?;
            Some(user)
        }
    };
    let day = scheduled.unwrap_or(before.scheduled_for);
    let notes_value = notes.unwrap_or_else(|| before.notes.clone());
    repo::update_fields(&mut *tx, org, id, day, assignee, &notes_value).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "cleaning.update",
            entity_type: "cleaning_task",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    let items = repo::items(&mut *tx, org, id).await?;
    tx.commit().await?;
    Ok(view(
        after,
        items.into_iter().map(item_view).collect(),
        true,
    ))
}

pub async fn set_status(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: StatusInput,
) -> Result<CleaningTaskView, AppError> {
    deny_support(actor)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if !can_see(actor, &before) {
        return Err(not_found());
    }
    let from = before.status;
    let to = input.status;
    if from == to {
        let items = repo::items(&mut *tx, org, id).await?;
        let visible = vault_visible(&mut *tx, actor, &before).await?;
        return Ok(view(
            before,
            items.into_iter().map(item_view).collect(),
            visible,
        ));
    }
    if from == CleaningStatus::Done && !is_writer(actor) {
        return Err(ApiError::forbidden().into());
    }
    if !transition_allowed(from, to) {
        return Err(error::invalid_transition());
    }
    let items = repo::items(&mut *tx, org, id).await?;
    if to == CleaningStatus::Done && items.iter().any(|i| !i.done) {
        return Err(error::checklist_incomplete());
    }
    let issue_note = if to == CleaningStatus::Issue {
        let note = input
            .issue_note
            .as_deref()
            .map(str::trim)
            .unwrap_or_default();
        if note.is_empty() || note.chars().count() > 2000 {
            return Err(error::issue_note_required());
        }
        Some(note.to_owned())
    } else {
        None
    };
    repo::set_status(&mut *tx, org, id, to, issue_note.as_deref()).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "cleaning.status",
            entity_type: "cleaning_task",
            entity_id: Some(id),
            before: Some(json!({ "status": from })),
            after: Some(json!({ "status": to })),
        },
    )
    .await?;
    let items = repo::items(&mut *tx, org, id).await?;
    // After the status change, so a `done` that ends the cleaner's last open task hides the vault.
    let visible = vault_visible(&mut *tx, actor, &after).await?;
    tx.commit().await?;
    Ok(view(
        after,
        items.into_iter().map(item_view).collect(),
        visible,
    ))
}

pub async fn set_item(
    db: &PgPool,
    actor: &Actor,
    task_id: Uuid,
    item_id: Uuid,
    done: bool,
) -> Result<CleaningTaskView, AppError> {
    deny_support(actor)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let row = repo::get_for_update(&mut *tx, org, task_id)
        .await?
        .ok_or_else(not_found)?;
    if !can_see(actor, &row) {
        return Err(not_found());
    }
    if row.status == CleaningStatus::Done && !is_writer(actor) {
        return Err(ApiError::forbidden().into());
    }
    let items = repo::items(&mut *tx, org, task_id).await?;
    let item = items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(not_found)?;
    if item.done != done {
        repo::set_item_done(&mut *tx, org, task_id, item_id, done, actor.user_id).await?;
        audit::write(
            &mut tx,
            org,
            Some(actor.user_id),
            Change {
                action: "cleaning.item",
                entity_type: "cleaning_task",
                entity_id: Some(task_id),
                before: Some(json!({ "item": item.label, "done": item.done })),
                after: Some(json!({ "item": item.label, "done": done })),
            },
        )
        .await?;
    }
    let items = repo::items(&mut *tx, org, task_id).await?;
    let row = repo::get(&mut *tx, org, task_id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    let visible = vault_visible(db, actor, &row).await?;
    Ok(view(
        row,
        items.into_iter().map(item_view).collect(),
        visible,
    ))
}

pub async fn create_turnover(
    conn: &mut PgConnection,
    actor: &Actor,
    reservation_id: Uuid,
) -> Result<CleaningTaskView, AppError> {
    let org = actor.org_id;
    let task_id =
        match repo::insert_turnover(&mut *conn, org, reservation_id, actor.user_id).await? {
            Some(id) => {
                let property = repo::get(&mut *conn, org, id)
                    .await?
                    .ok_or_else(not_found)?
                    .property_id;
                repo::copy_checklist(&mut *conn, org, id, property).await?;
                let row = repo::get(&mut *conn, org, id)
                    .await?
                    .ok_or_else(not_found)?;
                audit::write(
                    conn,
                    org,
                    Some(actor.user_id),
                    Change {
                        action: "cleaning.create",
                        entity_type: "cleaning_task",
                        entity_id: Some(id),
                        before: None,
                        after: Some(snapshot(&row)),
                    },
                )
                .await?;
                id
            }
            None => repo::task_for_reservation(&mut *conn, org, reservation_id)
                .await?
                .ok_or_else(not_found)?,
        };
    let row = repo::get(&mut *conn, org, task_id)
        .await?
        .ok_or_else(not_found)?;
    let items = repo::items(&mut *conn, org, task_id).await?;
    let visible = can_view_property_secrets(&mut *conn, actor, row.property_id).await?;
    Ok(view(
        row,
        items.into_iter().map(item_view).collect(),
        visible,
    ))
}

pub async fn dashboard_due(
    db: &PgPool,
    actor: &Actor,
    until: Date,
) -> Result<(i64, Vec<CleaningTaskView>), AppError> {
    if matches!(actor.role, MemberRole::Support | MemberRole::Maintenance) {
        return Ok((0, Vec::new()));
    }
    let viewer = if is_writer(actor) {
        None
    } else {
        Some(actor.user_id)
    };
    let count = repo::due_count(db, actor.org_id, viewer, until).await?;
    let rows = repo::due(db, actor.org_id, viewer, until, 10).await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let visible = vault_visible(db, actor, &row).await?;
        items.push(view(row, Vec::new(), visible));
    }
    Ok((count, items))
}

pub async fn unassign_user(
    conn: &mut PgConnection,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<u64, AppError> {
    Ok(repo::unassign_open_tasks(conn, org_id, user_id).await?)
}

pub fn transition_allowed(from: CleaningStatus, to: CleaningStatus) -> bool {
    use CleaningStatus::*;
    matches!(
        (from, to),
        (Scheduled, InProgress)
            | (InProgress, Done)
            | (Scheduled | InProgress, Issue)
            | (Issue, InProgress)
            | (Done, InProgress)
    )
}

async fn ensure_assignable(
    conn: &mut PgConnection,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<(), AppError> {
    match auth_repo::membership_role(&mut *conn, org_id, user_id).await? {
        Some(role) if ASSIGNABLE.contains(&role) => Ok(()),
        _ => Err(error::invalid_assignee()),
    }
}

fn parse_user(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw).map_err(|_| {
        let mut fields = FieldErrors::new();
        fields.add("assignee", "must be me, unassigned, or a user id");
        AppError::from(ApiError::fields(fields))
    })
}

fn notes_text(raw: Option<&str>) -> Result<String, AppError> {
    let text = raw.unwrap_or("").trim();
    if text.chars().count() > 2000 {
        let mut fields = FieldErrors::new();
        fields.add("notes", "must be at most 2000 characters");
        return Err(ApiError::fields(fields).into());
    }
    Ok(text.to_owned())
}

async fn vault_visible(
    ex: impl PgExecutor<'_>,
    actor: &Actor,
    row: &TaskRow,
) -> Result<bool, AppError> {
    match actor.role {
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager => Ok(true),
        MemberRole::Support | MemberRole::Maintenance => Ok(false),
        MemberRole::Cleaner => {
            if row.assignee_user_id == Some(actor.user_id) && row.status != CleaningStatus::Done {
                return Ok(true);
            }
            can_view_property_secrets(ex, actor, row.property_id).await
        }
    }
}

fn snapshot(row: &TaskRow) -> Value {
    json!({
        "status": row.status,
        "scheduledFor": format_date(row.scheduled_for),
        "assigneeUserId": row.assignee_user_id,
        "notes": row.notes,
        "issueNote": row.issue_note,
    })
}

fn item_view(row: ItemRow) -> ItemView {
    ItemView {
        id: row.id,
        position: row.position,
        label: row.label,
        done: row.done,
        done_at: row.done_at,
    }
}

fn view(row: TaskRow, items: Vec<ItemView>, visible: bool) -> CleaningTaskView {
    let access = if visible {
        Access {
            visible: true,
            wifi_password: Some(row.wifi_password.clone()),
            door_code: Some(row.door_code.clone()),
        }
    } else {
        Access::hidden()
    };
    CleaningTaskView {
        id: row.id,
        kind: row.kind,
        status: row.status,
        scheduled_for: row.scheduled_for,
        property: PropertyRef {
            id: row.property_id,
            name: row.property_name,
            check_in_time: row.check_in_time,
            check_out_time: row.check_out_time,
            address: Address {
                line1: row.address_line1,
                line2: row.address_line2,
                city: row.city,
                region: row.region,
                postal_code: row.postal_code,
                country_code: row.country_code,
            },
            access,
        },
        reservation_id: row.reservation_id,
        next_check_in: row.next_check_in,
        assignee: match (row.assignee_user_id, row.assignee_name) {
            (Some(user_id), Some(name)) => Some(UserRef { user_id, name }),
            _ => None,
        },
        notes: row.notes,
        issue_note: row.issue_note,
        items,
        progress: Progress {
            done: row.done_count,
            total: row.total_count,
        },
        photo_count: row.photo_count,
        started_at: row.started_at,
        completed_at: row.completed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CleaningStatus::*;

    #[test]
    fn status_matrix_matches_the_contract() {
        let allowed = [
            (Scheduled, InProgress),
            (Scheduled, Issue),
            (InProgress, Done),
            (InProgress, Issue),
            (Issue, InProgress),
            (Done, InProgress),
        ];
        let all = [Scheduled, InProgress, Done, Issue];
        for from in all {
            for to in all {
                assert_eq!(
                    transition_allowed(from, to),
                    allowed.contains(&(from, to)),
                    "{from:?} -> {to:?}"
                );
            }
        }
    }
}
