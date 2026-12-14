use serde_json::json;
use sqlx::{PgConnection, PgPool};
use superhost_domain::dates::now_utc;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use super::dto::{
    CommentInput, CommentView, PropertyRef, TicketCreate, TicketDetail, TicketPatch, TicketQuery,
    TicketView, UserRef, check_body, check_description, check_title, check_vendor, validate_cost,
};
use super::error;
use super::repo::{self, CommentRow, TicketFilter, TicketRow, TicketWrite};
use crate::audit::{self, Change};
use crate::auth::{Actor, repo as auth_repo};
use crate::enums::{MemberRole, TicketPriority, TicketStatus};
use crate::error::AppError;
use crate::features::properties;

fn not_found() -> AppError {
    ApiError::not_found().into()
}

fn is_writer(actor: &Actor) -> bool {
    matches!(
        actor.role,
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager
    )
}

fn can_see(actor: &Actor, row: &TicketRow) -> bool {
    if is_writer(actor) || row.reported_by == actor.user_id {
        return true;
    }
    actor.role != MemberRole::Support && row.assignee_user_id == Some(actor.user_id)
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: TicketQuery,
) -> Result<Page<TicketView>, AppError> {
    let limit = clamp_limit(query.limit);
    let (assignee, unassigned) = match query.assignee.as_deref() {
        None => (None, false),
        Some("me") => (Some(actor.user_id), false),
        Some("unassigned") => (None, true),
        Some(raw) => (
            Some(Uuid::parse_str(raw).map_err(|_| assignee_error())?),
            false,
        ),
    };
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<(i32, OffsetDateTime), Uuid> = decode_cursor(raw)?;
            Some((key.t.0, key.t.1, key.i))
        }
    };
    let filter = TicketFilter {
        status: query.status,
        priority: query.priority,
        property_id: query.property_id,
        assignee,
        unassigned,
        open_only: query.open.unwrap_or(false),
        viewer: if is_writer(actor) {
            None
        } else {
            Some(actor.user_id)
        },
        viewer_reported_only: actor.role == MemberRole::Support,
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |r: &TicketRow| SortKey {
        t: (r.priority_rank, r.created_at),
        i: r.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(view).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get(db: &PgPool, actor: &Actor, id: Uuid) -> Result<TicketDetail, AppError> {
    let row = repo::get(db, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    if !can_see(actor, &row) {
        return Err(not_found());
    }
    let comments = repo::comments(db, actor.org_id, id).await?;
    Ok(TicketDetail {
        ticket: view(row),
        comments: comments.into_iter().map(comment_view).collect(),
    })
}

pub async fn create(
    db: &PgPool,
    actor: &Actor,
    input: TicketCreate,
) -> Result<TicketView, AppError> {
    let org = actor.org_id;
    if input.assignee_user_id.is_some() && !is_writer(actor) {
        return Err(ApiError::forbidden().into());
    }
    let title = check_title(&input.title)?;
    let description = check_description(input.description.as_deref().unwrap_or(""))?;
    let vendor = check_vendor(input.vendor_name.as_deref().unwrap_or(""))?;
    let cost = validate_cost(input.cost_minor, input.cost_currency.as_deref())?;
    let priority = input.priority.unwrap_or(TicketPriority::Medium);

    let mut tx = db.begin().await?;
    properties::service::ensure_exists(&mut tx, org, input.property_id).await?;
    if let Some(assignee) = input.assignee_user_id {
        ensure_member(&mut tx, org, assignee).await?;
    }
    if let Some(task) = input.cleaning_task_id {
        ensure_cleaning_task(&mut tx, org, task).await?;
    }
    let write = TicketWrite {
        property_id: input.property_id,
        title: &title,
        description: &description,
        priority,
        status: TicketStatus::Open,
        assignee: input.assignee_user_id,
        vendor_name: &vendor,
        cost: cost.as_ref().map(|(minor, cur)| (*minor, cur.as_str())),
        cleaning_task_id: input.cleaning_task_id,
        resolved_at: None,
    };
    let id = repo::insert(&mut *tx, org, actor.user_id, &write).await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "ticket.create",
            entity_type: "maintenance_ticket",
            entity_id: Some(id),
            before: None,
            after: Some(snapshot(&row)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(row))
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    patch: TicketPatch,
) -> Result<TicketView, AppError> {
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, id)
        .await?
        .ok_or_else(not_found)?;
    if !can_see(actor, &before) {
        return Err(not_found());
    }
    if !is_writer(actor) {
        let assigned_maintenance =
            actor.role == MemberRole::Maintenance && before.assignee_user_id == Some(actor.user_id);
        if !assigned_maintenance || patch.touches_beyond_assignee_scope() {
            return Err(ApiError::forbidden().into());
        }
    }

    let title = match &patch.title {
        Some(raw) => check_title(raw)?,
        None => before.title.clone(),
    };
    let description = match &patch.description {
        Some(raw) => check_description(raw)?,
        None => before.description.clone(),
    };
    let vendor = match &patch.vendor_name {
        Some(raw) => check_vendor(raw)?,
        None => before.vendor_name.clone(),
    };
    let minor = patch.cost_minor.unwrap_or(before.cost_minor);
    let currency = patch
        .cost_currency
        .clone()
        .unwrap_or_else(|| before.cost_currency.clone());
    let cost = validate_cost(minor, currency.as_deref())?;
    let assignee = match patch.assignee_user_id {
        None => before.assignee_user_id,
        Some(None) => None,
        Some(Some(user)) => {
            ensure_member(&mut tx, org, user).await?;
            Some(user)
        }
    };
    let cleaning_task_id = match patch.cleaning_task_id {
        None => before.cleaning_task_id,
        Some(None) => None,
        Some(Some(task)) => {
            ensure_cleaning_task(&mut tx, org, task).await?;
            Some(task)
        }
    };
    let status = patch.status.unwrap_or(before.status);
    let resolved_at = match status {
        TicketStatus::Resolved => before.resolved_at.or(Some(now_utc())),
        _ => None,
    };
    let write = TicketWrite {
        property_id: before.property_id,
        title: &title,
        description: &description,
        priority: patch.priority.unwrap_or(before.priority),
        status,
        assignee,
        vendor_name: &vendor,
        cost: cost.as_ref().map(|(amount, cur)| (*amount, cur.as_str())),
        cleaning_task_id,
        resolved_at,
    };
    repo::update(&mut *tx, org, id, &write).await?;
    let after = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "ticket.update",
            entity_type: "maintenance_ticket",
            entity_id: Some(id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(after))
}

pub async fn comment(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    input: CommentInput,
) -> Result<CommentView, AppError> {
    let org = actor.org_id;
    let body = check_body(&input.body)?;
    let mut tx = db.begin().await?;
    let row = repo::get(&mut *tx, org, id).await?.ok_or_else(not_found)?;
    if !can_see(actor, &row) {
        return Err(not_found());
    }
    let comment_id = repo::insert_comment(&mut *tx, org, id, actor.user_id, &body).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "ticket.comment",
            entity_type: "maintenance_ticket",
            entity_id: Some(id),
            before: None,
            after: Some(json!({ "commentId": comment_id })),
        },
    )
    .await?;
    let saved = repo::comments(&mut *tx, org, id)
        .await?
        .into_iter()
        .find(|c| c.id == comment_id)
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(comment_view(saved))
}

pub async fn unassign_user(
    conn: &mut PgConnection,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<u64, AppError> {
    Ok(repo::unassign_open_tickets(conn, org_id, user_id).await?)
}

async fn ensure_member(
    conn: &mut PgConnection,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<(), AppError> {
    if auth_repo::membership_role(&mut *conn, org_id, user_id)
        .await?
        .is_some()
    {
        Ok(())
    } else {
        Err(error::invalid_assignee())
    }
}

async fn ensure_cleaning_task(
    conn: &mut PgConnection,
    org_id: Uuid,
    task_id: Uuid,
) -> Result<(), AppError> {
    if repo::cleaning_task_exists(&mut *conn, org_id, task_id).await? {
        Ok(())
    } else {
        Err(error::invalid_cleaning_task())
    }
}

fn assignee_error() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("assignee", "must be me, unassigned, or a user id");
    ApiError::fields(fields).into()
}

fn snapshot(row: &TicketRow) -> serde_json::Value {
    json!({
        "title": row.title,
        "description": row.description,
        "priority": row.priority,
        "status": row.status,
        "assigneeUserId": row.assignee_user_id,
        "vendorName": row.vendor_name,
        "costMinor": row.cost_minor,
        "costCurrency": row.cost_currency,
        "cleaningTaskId": row.cleaning_task_id,
        "resolvedAt": row.resolved_at.map(superhost_domain::dates::format_instant),
    })
}

fn view(row: TicketRow) -> TicketView {
    TicketView {
        id: row.id,
        property: PropertyRef {
            id: row.property_id,
            name: row.property_name,
        },
        title: row.title,
        description: row.description,
        priority: row.priority,
        status: row.status,
        assignee: match (row.assignee_user_id, row.assignee_name) {
            (Some(user_id), Some(name)) => Some(UserRef { user_id, name }),
            _ => None,
        },
        vendor_name: row.vendor_name,
        cost_minor: row.cost_minor,
        cost_currency: row.cost_currency,
        reported_by: UserRef {
            user_id: row.reported_by,
            name: row.reported_by_name,
        },
        cleaning_task_id: row.cleaning_task_id,
        comment_count: row.comment_count,
        photo_count: row.photo_count,
        resolved_at: row.resolved_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn comment_view(row: CommentRow) -> CommentView {
    CommentView {
        id: row.id,
        author: UserRef {
            user_id: row.author_user_id,
            name: row.author_name,
        },
        body: row.body,
        created_at: row.created_at,
    }
}

pub async fn dashboard_open(
    db: &PgPool,
    actor: &Actor,
) -> Result<(i64, i64, Vec<TicketView>), AppError> {
    let viewer = if is_writer(actor) {
        None
    } else {
        Some(actor.user_id)
    };
    let (count, urgent) = repo::open_summary(db, actor.org_id, viewer).await?;
    let rows = repo::open_top(db, actor.org_id, viewer, 5).await?;
    Ok((count, urgent, rows.into_iter().map(view).collect()))
}
