use std::collections::HashMap;
use std::fmt;
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::repo::{self, SettingRow};
use crate::crypto::{Aad, CryptoError, EncryptionKey, KEY_VERSION, Sealed, SecretMap};
use crate::enums::{Provider, ProviderStatus};
use crate::error::AppError;

pub const CACHE_TTL: Duration = Duration::from_secs(5 * 60);

#[must_use]
pub fn label(provider: Provider) -> &'static str {
    match provider {
        Provider::Plunk => "plunk",
        Provider::AppstractSms => "appstract_sms",
        Provider::Paystack => "paystack",
        Provider::Onesignal => "onesignal",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogReason {
    NoSettings,
    Disabled,
    KeyMissing,
    Unreadable,
    Incomplete,
}

#[derive(Clone)]
pub struct LiveProvider {
    provider: Provider,
    config: Value,
    secrets: SecretMap,
}

impl LiveProvider {
    #[must_use]
    pub fn provider(&self) -> Provider {
        self.provider
    }

    #[must_use]
    pub fn config_str(&self, field: &str) -> Option<&str> {
        self.config.get(field).and_then(Value::as_str)
    }

    #[must_use]
    pub fn api_key(&self) -> Option<&str> {
        if self.provider == Provider::Paystack {
            selected_paystack_key(&self.secrets, paystack_mode(&self.config))
        } else {
            self.secrets.get("apiKey")
        }
    }

    #[must_use]
    pub fn paystack_mode(&self) -> &'static str {
        paystack_mode(&self.config)
    }

    #[must_use]
    pub fn secret(&self, field: &str) -> Option<&str> {
        self.secrets.get(field)
    }
}

impl fmt::Debug for LiveProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveProvider")
            .field("provider", &self.provider)
            .field("secrets", &self.secrets)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub enum Resolved {
    Live(LiveProvider),
    Log(LogReason),
}

impl Resolved {
    #[must_use]
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Live(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEndpoints {
    pub plunk: String,
    pub appstract_sms: String,
    pub onesignal: String,
    pub paystack: String,
}

impl Default for ProviderEndpoints {
    fn default() -> Self {
        Self {
            plunk: superhost_connectors::plunk::DEFAULT_BASE_URL.to_owned(),
            appstract_sms: superhost_connectors::appstract_sms::DEFAULT_BASE_URL.to_owned(),
            onesignal: superhost_connectors::onesignal::DEFAULT_BASE_URL.to_owned(),
            paystack: superhost_connectors::paystack::DEFAULT_BASE_URL.to_owned(),
        }
    }
}

struct Cached {
    loaded: Instant,
    resolved: Resolved,
}

pub struct ProviderRegistry {
    key: Option<EncryptionKey>,
    cache: RwLock<HashMap<(Uuid, &'static str), Cached>>,
}

impl fmt::Debug for ProviderRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderRegistry")
            .field("key_configured", &self.key.is_some())
            .finish_non_exhaustive()
    }
}

impl ProviderRegistry {
    #[must_use]
    pub fn new(key: Option<EncryptionKey>) -> Self {
        Self {
            key,
            cache: RwLock::new(HashMap::new()),
        }
    }

    #[must_use]
    pub fn key(&self) -> Option<&EncryptionKey> {
        self.key.as_ref()
    }

    #[must_use]
    pub fn key_check(&self) -> Option<String> {
        self.key.as_ref().and_then(|key| key.key_check().ok())
    }

    pub async fn resolve(
        &self,
        db: &PgPool,
        org_id: Uuid,
        provider: Provider,
    ) -> Result<Resolved, AppError> {
        let key = (org_id, label(provider));
        if let Some(hit) = self.cached(&key) {
            return Ok(hit);
        }
        let row = repo::find(db, org_id, provider).await?;
        let resolved = self.decide(org_id, provider, row.as_ref());
        self.store(key, resolved.clone());
        Ok(resolved)
    }

    // Only `features::notifications` (the webhook routes, `providers.md` §11.6 and §12.2) may call
    // this; it is never returned on the wire.
    pub async fn webhook_secret(
        &self,
        db: &PgPool,
        org_id: Uuid,
        provider: Provider,
        field: &str,
    ) -> Result<Option<String>, AppError> {
        let Some(key) = self.key.as_ref() else {
            return Ok(None);
        };
        let Some(row) = repo::find(db, org_id, provider).await? else {
            return Ok(None);
        };
        let Ok(secrets) = open_row(key, org_id, provider, &row) else {
            return Ok(None);
        };
        Ok(secrets.get(field).map(str::to_owned))
    }

    pub fn invalidate(&self, org_id: Uuid, provider: Provider) {
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(&(org_id, label(provider)));
        }
    }

    fn cached(&self, key: &(Uuid, &'static str)) -> Option<Resolved> {
        let cache = self.cache.read().unwrap_or_else(PoisonError::into_inner);
        cache
            .get(key)
            .filter(|entry| entry.loaded.elapsed() < CACHE_TTL)
            .map(|entry| entry.resolved.clone())
    }

    fn store(&self, key: (Uuid, &'static str), resolved: Resolved) {
        let mut cache = self.cache.write().unwrap_or_else(PoisonError::into_inner);
        cache.insert(
            key,
            Cached {
                loaded: Instant::now(),
                resolved,
            },
        );
    }

    fn decide(&self, org_id: Uuid, provider: Provider, row: Option<&SettingRow>) -> Resolved {
        let Some(row) = row else {
            return Resolved::Log(LogReason::NoSettings);
        };
        if row.status != ProviderStatus::Active {
            return Resolved::Log(LogReason::Disabled);
        }
        let Some(key) = self.key.as_ref() else {
            return Resolved::Log(LogReason::KeyMissing);
        };
        if row.key_version != KEY_VERSION {
            return Resolved::Log(LogReason::Unreadable);
        }
        let secrets = match open_row(key, org_id, provider, row) {
            Ok(secrets) => secrets,
            Err(_) => {
                tracing::error!(
                    provider = label(provider),
                    "a stored provider secret cannot be decrypted; the log sender takes its messages"
                );
                return Resolved::Log(LogReason::Unreadable);
            }
        };
        if !has_required_fields(provider, &row.config, &secrets) {
            return Resolved::Log(LogReason::Incomplete);
        }
        Resolved::Live(LiveProvider {
            provider,
            config: row.config.clone(),
            secrets,
        })
    }
}

fn open_row(
    key: &EncryptionKey,
    org_id: Uuid,
    provider: Provider,
    row: &SettingRow,
) -> Result<SecretMap, CryptoError> {
    let sealed = stored_seal(row).ok_or(CryptoError::Malformed)?;
    key.open_secrets(&sealed, &Aad::provider_settings(org_id, label(provider)))
}

pub(super) fn stored_seal(row: &SettingRow) -> Option<Sealed> {
    let ciphertext = row.secret_ciphertext.clone()?;
    let nonce = row.secret_nonce.as_deref()?;
    Sealed::from_parts(ciphertext, nonce).ok()
}

fn has_required_fields(provider: Provider, config: &Value, secrets: &SecretMap) -> bool {
    let text = |field: &str| {
        config
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|v| !v.trim().is_empty())
    };
    let has_key = secrets.get("apiKey").is_some_and(|v| !v.is_empty());
    match provider {
        Provider::Plunk => has_key && text("fromEmail"),
        Provider::AppstractSms => has_key && text("senderId"),
        Provider::Paystack => selected_paystack_key(secrets, paystack_mode(config)).is_some(),
        // The website app: its App ID and API key. The admin app and the senders are checked where
        // they are used (routing problems, push and the test route), so a missing sender never makes
        // the whole provider look dead.
        Provider::Onesignal => has_key && text("appId"),
    }
}

fn paystack_mode(config: &Value) -> &'static str {
    match config.get("mode").and_then(Value::as_str) {
        Some("live") => "live",
        _ => "test",
    }
}

fn selected_paystack_key<'a>(secrets: &'a SecretMap, mode: &str) -> Option<&'a str> {
    let field = if mode == "live" {
        "liveApiKey"
    } else {
        "testApiKey"
    };
    let prefix = if mode == "live" {
        "sk_live_"
    } else {
        "sk_test_"
    };
    let key = secrets.get(field).or_else(|| {
        let legacy = secrets.get("apiKey")?;
        legacy.starts_with(prefix).then_some(legacy)
    })?;
    (!key.is_empty() && key.starts_with(prefix) && key.len() > prefix.len()).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_the_database_enum() {
        assert_eq!(label(Provider::Plunk), "plunk");
        assert_eq!(label(Provider::AppstractSms), "appstract_sms");
    }

    #[test]
    fn a_plunk_row_needs_a_key_and_a_from_address() {
        let secrets = SecretMap::from_pairs([("apiKey", "plunk_key_example")]);
        let full = serde_json::json!({ "fromEmail": "bookings@ebaarhomes.com" });
        let no_from = serde_json::json!({ "fromEmail": null });

        assert!(has_required_fields(Provider::Plunk, &full, &secrets));
        assert!(!has_required_fields(Provider::Plunk, &no_from, &secrets));
        assert!(!has_required_fields(
            Provider::Plunk,
            &full,
            &SecretMap::from_pairs([("other", "x")])
        ));
    }

    #[test]
    fn an_sms_row_needs_a_key_and_a_sender_id() {
        let secrets = SecretMap::from_pairs([("apiKey", "appstract_key_example")]);

        assert!(has_required_fields(
            Provider::AppstractSms,
            &serde_json::json!({ "senderId": "EbaarHomes" }),
            &secrets
        ));
        assert!(!has_required_fields(
            Provider::AppstractSms,
            &serde_json::json!({ "senderId": "  " }),
            &secrets
        ));
    }

    #[test]
    fn a_missing_key_resolves_every_provider_to_log() {
        let registry = ProviderRegistry::new(None);
        let row = SettingRow {
            id: Uuid::nil(),
            provider: Provider::Plunk,
            status: ProviderStatus::Active,
            config: serde_json::json!({ "fromEmail": "bookings@ebaarhomes.com" }),
            secret_ciphertext: Some(vec![0; 32]),
            secret_nonce: Some(vec![0; 12]),
            secret_last4: serde_json::json!({ "apiKey": "_key" }),
            key_version: KEY_VERSION,
            last_tested_at: None,
            last_test_error: None,
            updated_at: time::OffsetDateTime::UNIX_EPOCH,
            updated_by_id: None,
            updated_by_name: None,
        };

        assert!(matches!(
            registry.decide(Uuid::nil(), Provider::Plunk, Some(&row)),
            Resolved::Log(LogReason::KeyMissing)
        ));
        assert!(matches!(
            registry.decide(Uuid::nil(), Provider::Plunk, None),
            Resolved::Log(LogReason::NoSettings)
        ));
    }

    #[test]
    fn a_paystack_row_uses_the_key_for_its_saved_mode() {
        let secrets = SecretMap::from_pairs([
            ("testApiKey", "sk_test_1234567890"),
            ("liveApiKey", "sk_live_1234567890"),
        ]);
        let test = serde_json::json!({ "mode": "test" });
        let live = serde_json::json!({ "mode": "live" });
        let missing_live = serde_json::json!({ "mode": "live" });
        let only_test = SecretMap::from_pairs([("testApiKey", "sk_test_1234567890")]);

        assert!(has_required_fields(Provider::Paystack, &test, &secrets));
        assert!(has_required_fields(Provider::Paystack, &live, &secrets));
        assert!(!has_required_fields(
            Provider::Paystack,
            &missing_live,
            &only_test
        ));
    }

    #[test]
    fn debug_of_a_live_provider_hides_the_key() {
        let live = LiveProvider {
            provider: Provider::Plunk,
            config: serde_json::json!({ "fromEmail": "a@example.com" }),
            secrets: SecretMap::from_pairs([("apiKey", "plunk_secret_value_here")]),
        };

        let shown = format!("{live:?}");
        assert!(!shown.contains("plunk_secret_value_here"), "{shown}");
        assert!(shown.contains("apiKey"));
    }
}
