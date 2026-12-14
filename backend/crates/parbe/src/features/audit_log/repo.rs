use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub changes: Value,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Default, Clone)]
pub struct AuditFilter {
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub after: Option<(OffsetDateTime, i64)>,
    pub fetch: i64,
}

pub async fn list(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    f: &AuditFilter,
) -> sqlx::Result<Vec<AuditRow>> {
    let (after_at, after_id) = match f.after {
        Some((at, id)) => (Some(at), Some(id)),
        None => (None, None),
    };
    sqlx::query_as(
        "SELECT a.id, a.action, a.entity_type, a.entity_id, a.actor_user_id, u.name AS actor_name,
                a.changes, a.created_at
           FROM app.audit_log a
           LEFT JOIN app.users u ON u.id = a.actor_user_id
          WHERE a.org_id = $1
            AND ($2::text IS NULL OR a.entity_type = $2)
            AND ($3::uuid IS NULL OR a.entity_id = $3)
            AND ($4::uuid IS NULL OR a.actor_user_id = $4)
            AND ($5::timestamptz IS NULL OR (a.created_at, a.id) < ($5, $6::bigint))
          ORDER BY a.created_at DESC, a.id DESC
          LIMIT $7",
    )
    .bind(org_id)
    .bind(&f.entity_type)
    .bind(f.entity_id)
    .bind(f.actor_user_id)
    .bind(after_at)
    .bind(after_id)
    .bind(f.fetch)
    .fetch_all(ex)
    .await
}
