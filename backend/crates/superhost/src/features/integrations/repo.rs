use std::fmt;

use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{Provider, ProviderStatus};

// One `app.provider_settings` row with its last editor's name.
// `Debug` never prints the ciphertext.
#[derive(Clone, sqlx::FromRow)]
pub struct SettingRow {
    pub id: Uuid,
    pub provider: Provider,
    pub status: ProviderStatus,
    pub config: Value,
    pub secret_ciphertext: Option<Vec<u8>>,
    pub secret_nonce: Option<Vec<u8>>,
    pub secret_last4: Value,
    pub key_version: i16,
    pub last_tested_at: Option<OffsetDateTime>,
    pub last_test_error: Option<String>,
    pub updated_at: OffsetDateTime,
    pub updated_by_id: Option<Uuid>,
    pub updated_by_name: Option<String>,
}

impl fmt::Debug for SettingRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingRow")
            .field("id", &self.id)
            .field("provider", &self.provider)
            .field("status", &self.status)
            .field("key_version", &self.key_version)
            .finish_non_exhaustive()
    }
}

pub struct SettingWrite<'a> {
    pub status: ProviderStatus,
    pub config: &'a Value,
    pub ciphertext: Option<&'a [u8]>,
    pub nonce: Option<&'a [u8]>,
    pub last4: &'a Value,
    pub key_version: i16,
    pub actor: Uuid,
}

pub async fn list(ex: impl PgExecutor<'_>, org_id: Uuid) -> sqlx::Result<Vec<SettingRow>> {
    sqlx::query_as(
        "SELECT ps.id, ps.provider, ps.status, ps.config, ps.secret_ciphertext, ps.secret_nonce,
                ps.secret_last4, ps.key_version, ps.last_tested_at, ps.last_test_error,
                ps.updated_at, u.id AS updated_by_id, u.name AS updated_by_name
           FROM app.provider_settings ps
           LEFT JOIN app.users u ON u.id = ps.updated_by
          WHERE ps.org_id = $1
          ORDER BY ps.provider",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn find(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: Provider,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as(
        "SELECT ps.id, ps.provider, ps.status, ps.config, ps.secret_ciphertext, ps.secret_nonce,
                ps.secret_last4, ps.key_version, ps.last_tested_at, ps.last_test_error,
                ps.updated_at, u.id AS updated_by_id, u.name AS updated_by_name
           FROM app.provider_settings ps
           LEFT JOIN app.users u ON u.id = ps.updated_by
          WHERE ps.org_id = $1 AND ps.provider = $2",
    )
    .bind(org_id)
    .bind(provider)
    .fetch_optional(ex)
    .await
}

pub async fn find_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: Provider,
) -> sqlx::Result<Option<SettingRow>> {
    sqlx::query_as(
        "SELECT ps.id, ps.provider, ps.status, ps.config, ps.secret_ciphertext, ps.secret_nonce,
                ps.secret_last4, ps.key_version, ps.last_tested_at, ps.last_test_error,
                ps.updated_at, u.id AS updated_by_id, u.name AS updated_by_name
           FROM app.provider_settings ps
           LEFT JOIN app.users u ON u.id = ps.updated_by
          WHERE ps.org_id = $1 AND ps.provider = $2
            FOR UPDATE OF ps",
    )
    .bind(org_id)
    .bind(provider)
    .fetch_optional(ex)
    .await
}

pub async fn upsert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: Provider,
    write: &SettingWrite<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.provider_settings
             (org_id, provider, status, config, secret_ciphertext, secret_nonce, secret_last4,
              key_version, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (org_id, provider) DO UPDATE SET
             status = EXCLUDED.status,
             config = EXCLUDED.config,
             secret_ciphertext = EXCLUDED.secret_ciphertext,
             secret_nonce = EXCLUDED.secret_nonce,
             secret_last4 = EXCLUDED.secret_last4,
             key_version = EXCLUDED.key_version,
             updated_by = EXCLUDED.updated_by
         RETURNING id",
    )
    .bind(org_id)
    .bind(provider)
    .bind(write.status)
    .bind(write.config.clone())
    .bind(write.ciphertext)
    .bind(write.nonce)
    .bind(write.last4.clone())
    .bind(write.key_version)
    .bind(write.actor)
    .fetch_one(ex)
    .await
}

pub async fn record_test(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    error: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.provider_settings
            SET last_tested_at = now(), last_test_error = $3
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(error)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn wipe_secret(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: Provider,
    actor: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.provider_settings
            SET status = 'disabled', secret_ciphertext = NULL, secret_nonce = NULL,
                secret_last4 = '{}'::jsonb, updated_by = $3
          WHERE org_id = $1 AND provider = $2",
    )
    .bind(org_id)
    .bind(provider)
    .bind(actor)
    .execute(ex)
    .await?;
    Ok(())
}

pub async fn tests_in_last_hour(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    setting_id: Uuid,
) -> sqlx::Result<(i64, Option<f64>)> {
    sqlx::query_as(
        "SELECT count(*),
                EXTRACT(EPOCH FROM (min(created_at) + interval '1 hour' - now()))::float8
           FROM app.audit_log
          WHERE org_id = $1
            AND entity_type = 'provider_setting'
            AND entity_id = $2
            AND action = 'integration.test'
            AND created_at > now() - interval '1 hour'",
    )
    .bind(org_id)
    .bind(setting_id)
    .fetch_one(ex)
    .await
}

pub async fn last_webhook_event(
    ex: impl PgExecutor<'_>,
    provider: Provider,
) -> sqlx::Result<Option<(OffsetDateTime, String)>> {
    sqlx::query_as(
        "SELECT created_at, status FROM app.provider_events
          WHERE provider = $1
          ORDER BY created_at DESC, id DESC
          LIMIT 1",
    )
    .bind(provider)
    .fetch_optional(ex)
    .await
}

pub async fn admin_push_subscriptions(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT subscription_id FROM app.push_subscriptions
          WHERE org_id = $1 AND user_id = $2 AND surface = 'admin' AND revoked_at IS NULL
          ORDER BY last_seen_at DESC, id DESC
          LIMIT 10",
    )
    .bind(org_id)
    .bind(user_id)
    .fetch_all(ex)
    .await
}
