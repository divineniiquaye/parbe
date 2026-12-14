use sqlx::PgPool;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use time::OffsetDateTime;

use super::dto::{ActorRef, AuditQuery, AuditView};
use super::repo::{self, AuditFilter, AuditRow};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: AuditQuery,
) -> Result<Page<AuditView>, AppError> {
    require_role(
        actor,
        &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager],
    )?;
    let limit = clamp_limit(query.limit);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, i64> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let filter = AuditFilter {
        entity_type: query.entity_type,
        entity_id: query.entity_id,
        actor_user_id: query.actor_user_id,
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |r: &AuditRow| SortKey {
        t: r.created_at,
        i: r.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(view).collect(),
        next_cursor: page.next_cursor,
    })
}

fn view(row: AuditRow) -> AuditView {
    AuditView {
        id: row.id,
        action: row.action,
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        actor: match (row.actor_user_id, row.actor_name) {
            (Some(user_id), Some(name)) => Some(ActorRef { user_id, name }),
            _ => None,
        },
        changes: row.changes,
        created_at: row.created_at,
    }
}
