// Secrets are redacted before anything is stored.

use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::AppError;

pub const REDACTED: &str = "***";

// Keys whose values never reach `audit_log.changes` (in either casing).
pub const SENSITIVE_KEYS: [&str; 10] = [
    "password",
    "passwordHash",
    "password_hash",
    "secret",
    "token",
    "apiKey",
    "api_key",
    "accessToken",
    "access_token",
    "refreshToken",
];

#[derive(Debug, Clone)]
pub struct Change<'a> {
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: Option<Uuid>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

pub async fn write(
    conn: &mut PgConnection,
    org_id: Uuid,
    actor_user_id: Option<Uuid>,
    change: Change<'_>,
) -> Result<(), AppError> {
    let mut changes = json!({
        "before": change.before.unwrap_or(Value::Null),
        "after": change.after.unwrap_or(Value::Null),
    });
    redact(&mut changes);
    sqlx::query(
        "INSERT INTO app.audit_log (org_id, actor_user_id, action, entity_type, entity_id, changes)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(org_id)
    .bind(actor_user_id)
    .bind(change.action)
    .bind(change.entity_type)
    .bind(change.entity_id)
    .bind(changes)
    .execute(conn)
    .await?;
    Ok(())
}

pub fn redact(value: &mut Value) {
    match value {
        Value::Object(map) => redact_object(map),
        Value::Array(items) => items.iter_mut().for_each(redact),
        _ => {}
    }
}

fn redact_object(map: &mut Map<String, Value>) {
    for (key, child) in map.iter_mut() {
        if SENSITIVE_KEYS.contains(&key.as_str()) {
            if !child.is_null() {
                *child = Value::String(REDACTED.to_owned());
            }
        } else {
            redact(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets_in_both_casings() {
        let mut changes = json!({
            "before": { "password_hash": "old-hash", "api_key": "k-1", "name": "Ada" },
            "after": { "passwordHash": "new-hash", "apiKey": "k-2", "name": "Ada" },
        });
        redact(&mut changes);
        assert_eq!(changes["before"]["password_hash"], REDACTED);
        assert_eq!(changes["before"]["api_key"], REDACTED);
        assert_eq!(changes["after"]["passwordHash"], REDACTED);
        assert_eq!(changes["after"]["apiKey"], REDACTED);
        assert_eq!(
            changes["after"]["name"], "Ada",
            "non-secret fields are untouched"
        );
    }

    #[test]
    fn null_secrets_stay_null_so_unset_is_visible() {
        let mut changes = json!({ "before": { "secret": null }, "after": { "secret": "9" } });
        redact(&mut changes);
        assert!(changes["before"]["secret"].is_null());
        assert_eq!(changes["after"]["secret"], REDACTED);
    }

    #[test]
    fn redacts_inside_arrays_and_nested_objects() {
        let mut changes = json!({ "after": [ { "inner": { "accessToken": "x" } } ] });
        redact(&mut changes);
        assert_eq!(changes["after"][0]["inner"]["accessToken"], REDACTED);
    }
}
