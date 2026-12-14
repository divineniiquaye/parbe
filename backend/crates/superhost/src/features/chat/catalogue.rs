use serde_json::{Value, json};
use sqlx::PgPool;
use superhost_domain::pagination::Page;
use uuid::Uuid;

use super::dto::{
    BotAnswerInput, BotAnswerPatch, BotAnswerView, CannedInput, CannedPatch, CannedView,
};
use super::error;
use super::repo::{self, BotRow, CannedRow};
use super::service::STAFF_ROLES;
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::error::AppError;

const MAX_ACTIVE_ANSWERS: i64 = 20;
const MAX_CANNED_REPLIES: i64 = 50;
const POSITION_MAX: i64 = 999;

const BOT_TABLE: &str = "chat_bot_answers";
const CANNED_TABLE: &str = "chat_canned_replies";

fn text(raw: &str, field: &str, min: usize, max: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if trimmed.contains('\0') || !(min..=max).contains(&len) {
        return Err(error::invalid(field, &format!("{min}-{max} characters")));
    }
    Ok(trimmed.to_owned())
}

fn position(raw: i64) -> Result<i32, AppError> {
    if (0..=POSITION_MAX).contains(&raw) {
        Ok(i32::try_from(raw).unwrap_or(0))
    } else {
        Err(error::invalid("position", "0-999"))
    }
}

fn bot_view(row: BotRow) -> BotAnswerView {
    BotAnswerView {
        id: row.id,
        question: row.question,
        answer: row.answer,
        position: row.position,
        active: row.active,
        updated_at: row.updated_at,
    }
}

fn canned_view(row: CannedRow) -> CannedView {
    CannedView {
        id: row.id,
        title: row.title,
        body: row.body,
        position: row.position,
        updated_at: row.updated_at,
    }
}

pub async fn list_bot_answers(db: &PgPool, actor: &Actor) -> Result<Page<BotAnswerView>, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let rows = repo::bot_list(db, actor.org_id).await?;
    Ok(Page::unpaged(rows.into_iter().map(bot_view).collect()))
}

pub async fn create_bot_answer(
    db: &PgPool,
    actor: &Actor,
    input: BotAnswerInput,
) -> Result<BotAnswerView, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let question = text(&input.question, "question", 1, 120)?;
    let answer = text(&input.answer, "answer", 1, 1000)?;
    let active = input.active.unwrap_or(true);
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, BOT_TABLE).await?;
    if active && repo::bot_active_count(&mut *tx, org, None).await? >= MAX_ACTIVE_ANSWERS {
        return Err(error::too_many_answers());
    }
    let next = repo::bot_next_position(&mut *tx, org).await?;
    let row = repo::bot_insert(
        &mut *tx,
        org,
        &question,
        &answer,
        next,
        active,
        actor.user_id,
    )
    .await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_bot_answer.create",
            entity_type: "chat_bot_answer",
            entity_id: Some(row.id),
            before: None,
            after: Some(json!({
                "question": row.question,
                "answer": row.answer,
                "position": row.position,
                "active": row.active,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(bot_view(row))
}

pub async fn update_bot_answer(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    patch: BotAnswerPatch,
) -> Result<BotAnswerView, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let question = patch
        .question
        .as_deref()
        .map(|raw| text(raw, "question", 1, 120))
        .transpose()?;
    let answer = patch
        .answer
        .as_deref()
        .map(|raw| text(raw, "answer", 1, 1000))
        .transpose()?;
    let position = patch.position.map(position).transpose()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, BOT_TABLE).await?;
    let current = repo::bot_get(&mut *tx, org, id, true)
        .await?
        .ok_or_else(error::not_found)?;
    let mut next = current.clone();
    let mut changed: Vec<&str> = Vec::new();
    if let Some(value) = question.filter(|value| *value != current.question) {
        next.question = value;
        changed.push("question");
    }
    if let Some(value) = answer.filter(|value| *value != current.answer) {
        next.answer = value;
        changed.push("answer");
    }
    if let Some(value) = position.filter(|value| *value != current.position) {
        next.position = value;
        changed.push("position");
    }
    if let Some(value) = patch.active.filter(|value| *value != current.active) {
        if value && repo::bot_active_count(&mut *tx, org, Some(id)).await? >= MAX_ACTIVE_ANSWERS {
            return Err(error::too_many_answers());
        }
        next.active = value;
        changed.push("active");
    }
    if changed.is_empty() {
        tx.commit().await?;
        return Ok(bot_view(current));
    }
    let row = repo::bot_update(&mut *tx, org, id, &next, actor.user_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_bot_answer.update",
            entity_type: "chat_bot_answer",
            entity_id: Some(id),
            before: None,
            after: Some(changed_fields(&changed)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(bot_view(row))
}

pub async fn delete_bot_answer(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, STAFF_ROLES)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, BOT_TABLE).await?;
    let current = repo::bot_get(&mut *tx, org, id, true)
        .await?
        .ok_or_else(error::not_found)?;
    repo::bot_delete(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_bot_answer.delete",
            entity_type: "chat_bot_answer",
            entity_id: Some(id),
            before: Some(json!({
                "question": current.question,
                "answer": current.answer,
                "position": current.position,
                "active": current.active,
            })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_canned(db: &PgPool, actor: &Actor) -> Result<Page<CannedView>, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let rows = repo::canned_list(db, actor.org_id).await?;
    Ok(Page::unpaged(rows.into_iter().map(canned_view).collect()))
}

pub async fn create_canned(
    db: &PgPool,
    actor: &Actor,
    input: CannedInput,
) -> Result<CannedView, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let title = text(&input.title, "title", 1, 80)?;
    let body = text(&input.body, "body", 1, 2000)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, CANNED_TABLE).await?;
    if repo::canned_count(&mut *tx, org).await? >= MAX_CANNED_REPLIES {
        return Err(error::too_many_replies());
    }
    let at = match input.position {
        Some(raw) => position(raw)?,
        None => repo::canned_next_position(&mut *tx, org).await?,
    };
    let row = repo::canned_insert(&mut *tx, org, &title, &body, at, actor.user_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_canned_reply.create",
            entity_type: "chat_canned_reply",
            entity_id: Some(row.id),
            before: None,
            after: Some(json!({ "title": row.title, "body": row.body, "position": row.position })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(canned_view(row))
}

pub async fn update_canned(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    patch: CannedPatch,
) -> Result<CannedView, AppError> {
    require_role(actor, STAFF_ROLES)?;
    let title = patch
        .title
        .as_deref()
        .map(|raw| text(raw, "title", 1, 80))
        .transpose()?;
    let body = patch
        .body
        .as_deref()
        .map(|raw| text(raw, "body", 1, 2000))
        .transpose()?;
    let at = patch.position.map(position).transpose()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, CANNED_TABLE).await?;
    let current = repo::canned_get(&mut *tx, org, id, true)
        .await?
        .ok_or_else(error::not_found)?;
    let mut next = current.clone();
    let mut changed: Vec<&str> = Vec::new();
    if let Some(value) = title.filter(|value| *value != current.title) {
        next.title = value;
        changed.push("title");
    }
    if let Some(value) = body.filter(|value| *value != current.body) {
        next.body = value;
        changed.push("body");
    }
    if let Some(value) = at.filter(|value| *value != current.position) {
        next.position = value;
        changed.push("position");
    }
    if changed.is_empty() {
        tx.commit().await?;
        return Ok(canned_view(current));
    }
    let row = repo::canned_update(&mut *tx, org, id, &next, actor.user_id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_canned_reply.update",
            entity_type: "chat_canned_reply",
            entity_id: Some(id),
            before: None,
            after: Some(changed_fields(&changed)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(canned_view(row))
}

pub async fn delete_canned(db: &PgPool, actor: &Actor, id: Uuid) -> Result<(), AppError> {
    require_role(actor, STAFF_ROLES)?;
    let org = actor.org_id;
    let mut tx = db.begin().await?;
    repo::lock_catalogue(&mut tx, org, CANNED_TABLE).await?;
    let current = repo::canned_get(&mut *tx, org, id, true)
        .await?
        .ok_or_else(error::not_found)?;
    repo::canned_delete(&mut *tx, org, id).await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "chat_canned_reply.delete",
            entity_type: "chat_canned_reply",
            entity_id: Some(id),
            before: Some(json!({
                "title": current.title,
                "body": current.body,
                "position": current.position,
            })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn changed_fields(changed: &[&str]) -> Value {
    json!({ "changed": changed })
}
