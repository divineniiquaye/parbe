use serde_json::{Value, json};
use sqlx::PgPool;
use superhost_connectors::appstract_sms::AppstractSmsClient;
use superhost_connectors::onesignal::{
    EmailSend, OneSignalClient, OneSignalError, PushSend, SmsSend,
};
use superhost_connectors::paystack::{Environment, PaystackClient};
use superhost_connectors::plunk::{Email, PlunkClient};
use uuid::Uuid;

use super::dto::{
    self, OneSignalTest, PROVIDERS, ProviderSettingView, READERS, TestResult, UpsertInput, WRITERS,
    config_view, label,
};
use super::error;
use super::registry::{ProviderEndpoints, ProviderRegistry, stored_seal};
use super::repo::{self, SettingRow, SettingWrite};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::crypto::{Aad, KEY_VERSION, SecretMap};
use crate::enums::{NotificationStatus, Provider, ProviderStatus};
use crate::error::AppError;
use crate::features::notifications;
use crate::state::AppState;

const ACTION_UPDATE: &str = "integration.update";
const ACTION_DISABLE: &str = "integration.disable";
const ACTION_TEST: &str = "integration.test";
const ENTITY_TYPE: &str = "provider_setting";
pub const TESTS_PER_HOUR: i64 = 5;
const MAX_TEST_ERROR_CHARS: usize = 300;

const TEST_SUBJECT: &str = "Ebaar Homes test email";
const TEST_HTML: &str = "<p>This is a test message from Ebaar Homes. No action is needed.</p>";
const TEST_TEXT: &str = "Ebaar Homes test message. No action is needed.";
const TEST_REFERENCE: &str = "integration-test";
const ONESIGNAL_TEST_SUBJECT: &str = "Ebaar Homes test";
const ONESIGNAL_TEST_HTML: &str = "<p>Ebaar Homes test message. No action is needed.</p>";
const ONESIGNAL_PUSH_HEADING: &str = "Ebaar Homes test";

pub async fn list(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
) -> Result<Vec<ProviderSettingView>, AppError> {
    require_role(actor, READERS)?;
    let rows = repo::list(db, actor.org_id).await?;
    let mut views = Vec::with_capacity(PROVIDERS.len());
    for provider in PROVIDERS {
        let row = rows.iter().find(|row| row.provider == provider);
        let live = registry
            .resolve(db, actor.org_id, provider)
            .await?
            .is_live();
        let mut shown = view(provider, row, live);
        shown.webhook = webhook_view(db, provider, row).await?;
        views.push(shown);
    }
    Ok(views)
}

async fn webhook_view(
    db: &PgPool,
    provider: Provider,
    row: Option<&SettingRow>,
) -> Result<Option<dto::WebhookView>, AppError> {
    let (Some(url), Some(field)) = (
        dto::webhook_url(provider),
        dto::webhook_secret_field(provider),
    ) else {
        return Ok(None);
    };
    let secret_set = row.is_some_and(|row| row.secret_last4.get(field).is_some());
    let (last_received_at, last_result) = match repo::last_webhook_event(db, provider).await? {
        Some((at, status)) => (
            Some(at),
            match status.as_str() {
                "processed" => Some("processed"),
                "ignored" => Some("ignored"),
                _ => None,
            },
        ),
        None => (None, None),
    };
    Ok(Some(dto::WebhookView {
        url,
        secret_set,
        last_received_at,
        last_result,
    }))
}

fn config_text<'a>(config: &'a Value, field: &str) -> Option<&'a str> {
    config
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

pub async fn upsert(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
    raw_provider: &str,
    body: &[u8],
) -> Result<ProviderSettingView, AppError> {
    require_role(actor, WRITERS)?;
    let provider = dto::parse_provider(raw_provider)?;
    let input = UpsertInput::parse(provider, body)?;
    let key = registry.key().ok_or_else(error::key_missing)?;
    let org = actor.org_id;
    let aad = Aad::provider_settings(org, label(provider));

    let mut tx = db.begin().await?;
    let current = repo::find_for_update(&mut *tx, org, provider).await?;

    let supplied = input.secrets.unwrap_or_default();
    let mut current_secrets = SecretMap::from_pairs(Vec::<(String, String)>::new());
    if let Some(row) = current.as_ref()
        && row.secret_ciphertext.is_some()
    {
        let sealed = stored_seal(row).ok_or_else(error::secret_unreadable)?;
        current_secrets = key
            .open_secrets(&sealed, &aad)
            .map_err(|_| error::secret_unreadable())?;
    }

    let mut pairs: Vec<(String, String)> = current_secrets
        .fields()
        .map(|(field, value)| (field.to_owned(), value.to_owned()))
        .collect();
    if provider == Provider::Paystack {
        pairs = normalise_paystack_keys(pairs);
    }
    for (field, value) in &supplied {
        pairs.retain(|(existing, _)| existing != field);
        pairs.push((field.clone(), value.clone()));
    }
    let merged = SecretMap::from_pairs(pairs);
    // An admin app id needs its own key, saved already or sent now (`providers.md` §11.1).
    if provider == Provider::Onesignal
        && config_text(&input.config, "adminAppId").is_some()
        && merged.get("adminApiKey").is_none()
    {
        return Err(error::secret_required());
    }
    let selected = selected_secret_field(provider, &input.config);
    if input.enabled && merged.get(selected).is_none() {
        return Err(error::secret_required());
    }
    let (sealed, last4, key_version) = if merged.is_empty() {
        (None, json!({}), KEY_VERSION)
    } else {
        let sealed = key.seal_secrets(&merged, &aad).map_err(error::crypto)?;
        (Some(sealed), merged.last4_json(), KEY_VERSION)
    };

    let status = if input.enabled {
        ProviderStatus::Active
    } else {
        ProviderStatus::Disabled
    };
    let supplied_fields: Vec<String> = supplied.keys().cloned().collect();
    let changed = changed_fields(current.as_ref(), &input.config, &supplied_fields, status);
    let id = repo::upsert(
        &mut *tx,
        org,
        provider,
        &SettingWrite {
            status,
            config: &input.config,
            ciphertext: sealed.as_ref().map(|s| s.ciphertext()),
            nonce: sealed.as_ref().map(|s| s.nonce().as_slice()),
            last4: &last4,
            key_version,
            actor: actor.user_id,
        },
    )
    .await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: ACTION_UPDATE,
            entity_type: ENTITY_TYPE,
            entity_id: Some(id),
            before: None,
            after: Some(json!({ "provider": label(provider), "changed": changed })),
        },
    )
    .await?;
    tx.commit().await?;
    registry.invalidate(org, provider);

    let row = repo::find(db, org, provider).await?;
    let live = registry.resolve(db, org, provider).await?.is_live();
    let mut shown = view(provider, row.as_ref(), live);
    shown.webhook = webhook_view(db, provider, row.as_ref()).await?;
    Ok(shown)
}

pub async fn disable(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
    raw_provider: &str,
) -> Result<(), AppError> {
    require_role(actor, WRITERS)?;
    let provider = dto::parse_provider(raw_provider)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let Some(current) = repo::find_for_update(&mut *tx, org, provider).await? else {
        return Ok(());
    };
    repo::wipe_secret(&mut *tx, org, provider, actor.user_id).await?;
    let mut changed = Vec::new();
    if current.status != ProviderStatus::Disabled {
        changed.push("enabled");
    }
    if current.secret_ciphertext.is_some() {
        changed.push("secrets.apiKey");
    }
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: ACTION_DISABLE,
            entity_type: ENTITY_TYPE,
            entity_id: Some(current.id),
            before: None,
            after: Some(json!({ "provider": label(provider), "changed": changed })),
        },
    )
    .await?;
    tx.commit().await?;
    registry.invalidate(org, provider);
    Ok(())
}

pub async fn test(
    state: &AppState,
    actor: &Actor,
    raw_provider: &str,
    body: &[u8],
) -> Result<TestResult, AppError> {
    require_role(actor, WRITERS)?;
    let provider = dto::parse_provider(raw_provider)?;
    if provider == Provider::Onesignal {
        return test_onesignal(state, actor, body).await;
    }
    let db = state.pool()?;
    let registry = &state.providers;
    let endpoints = &state.provider_endpoints;
    let pepper = state
        .internal_token
        .as_ref()
        .map_or("", crate::config::Secret::expose);
    let to = if provider == Provider::Paystack {
        String::new()
    } else {
        dto::parse_test_recipient(provider, body)?
    };
    let key = registry.key().ok_or_else(error::key_missing)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let row = repo::find_for_update(&mut *tx, org, provider)
        .await?
        .ok_or_else(error::secret_required)?;
    let sealed = stored_seal(&row).ok_or_else(error::secret_required)?;
    let (sent_in_hour, retry_at) = repo::tests_in_last_hour(&mut *tx, org, row.id).await?;
    if sent_in_hour >= TESTS_PER_HOUR {
        return Err(error::rate_limited(retry_seconds(retry_at)));
    }
    let secrets = key
        .open_secrets(&sealed, &Aad::provider_settings(org, label(provider)))
        .map_err(|_| error::secret_unreadable())?;
    let api_key =
        selected_secret(provider, &row.config, &secrets).ok_or_else(error::secret_required)?;

    let (result, provider_message_id) =
        send_test(provider, endpoints, &row.config, api_key, &to).await?;
    repo::record_test(&mut *tx, org, row.id, result.error.as_deref()).await?;
    if provider != Provider::Paystack {
        notifications::service::record_test(
            &mut tx,
            org,
            pepper,
            &notifications::service::TestRecord {
                provider,
                to: &to,
                status: result.status,
                provider_message_id: provider_message_id.as_deref(),
                error: result.error.as_deref(),
            },
        )
        .await?;
    }
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: ACTION_TEST,
            entity_type: ENTITY_TYPE,
            entity_id: Some(row.id),
            before: None,
            after: Some(json!({ "provider": label(provider), "ok": result.ok })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(result)
}

async fn test_onesignal(
    state: &AppState,
    actor: &Actor,
    body: &[u8],
) -> Result<TestResult, AppError> {
    let db = state.pool()?;
    let registry = &state.providers;
    let endpoints = &state.provider_endpoints;
    let pepper = state
        .internal_token
        .as_ref()
        .map_or("", crate::config::Secret::expose);
    let probe = dto::parse_onesignal_test(body)?;
    let key = registry.key().ok_or_else(error::key_missing)?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let row = repo::find_for_update(&mut *tx, org, Provider::Onesignal)
        .await?
        .ok_or_else(error::secret_required)?;
    let sealed = stored_seal(&row).ok_or_else(error::secret_required)?;
    let (sent_in_hour, retry_at) = repo::tests_in_last_hour(&mut *tx, org, row.id).await?;
    if sent_in_hour >= TESTS_PER_HOUR {
        return Err(error::rate_limited(retry_seconds(retry_at)));
    }
    let secrets = key
        .open_secrets(
            &sealed,
            &Aad::provider_settings(org, label(Provider::Onesignal)),
        )
        .map_err(|_| error::secret_unreadable())?;

    // A push test goes to the caller's own admin subscriptions. The user id is the recipient for the hash
    // and the log row carries only a fixed label for it.
    let user_id = actor.user_id.to_string();
    let (channel, to, subscriptions): (notifications::settings::TestChannel, &str, Vec<String>) =
        match &probe {
            OneSignalTest::Email(to) => (
                notifications::settings::TestChannel::Email,
                to.as_str(),
                Vec::new(),
            ),
            OneSignalTest::Sms(to) => (
                notifications::settings::TestChannel::Sms,
                to.as_str(),
                Vec::new(),
            ),
            OneSignalTest::Push => (
                notifications::settings::TestChannel::Push,
                user_id.as_str(),
                repo::admin_push_subscriptions(&mut *tx, org, actor.user_id).await?,
            ),
        };
    if probe == OneSignalTest::Push && subscriptions.is_empty() {
        return Err(error::no_push_subscription());
    }

    let idempotency_key = Uuid::new_v4().to_string();
    let (result, provider_message_id, error_code) = send_onesignal(
        endpoints,
        &row.config,
        &secrets,
        &probe,
        &subscriptions,
        &idempotency_key,
    )
    .await?;
    repo::record_test(&mut *tx, org, row.id, result.error.as_deref()).await?;
    let log_id = notifications::settings::record_onesignal_test(
        &mut tx,
        org,
        pepper,
        &notifications::settings::OneSignalTestRecord {
            channel,
            to,
            status: result.status,
            provider_message_id: provider_message_id.as_deref(),
            error: result.error.as_deref(),
            error_code: error_code.as_deref(),
        },
    )
    .await?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: ACTION_TEST,
            entity_type: ENTITY_TYPE,
            entity_id: Some(row.id),
            before: None,
            after: Some(json!({ "provider": label(Provider::Onesignal), "ok": result.ok })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(TestResult {
        log_id: Some(log_id),
        ..result
    })
}

async fn send_onesignal(
    endpoints: &ProviderEndpoints,
    config: &Value,
    secrets: &SecretMap,
    probe: &OneSignalTest,
    subscriptions: &[String],
    idempotency_key: &str,
) -> Result<(TestResult, Option<String>, Option<String>), AppError> {
    let (app_id, api_key) = match probe {
        OneSignalTest::Push => (
            config_text(config, "adminAppId"),
            secrets.get("adminApiKey"),
        ),
        OneSignalTest::Email(_) | OneSignalTest::Sms(_) => {
            (config_text(config, "appId"), secrets.get("apiKey"))
        }
    };
    let app_id = app_id.ok_or_else(error::config_required)?;
    let api_key = api_key.ok_or_else(error::secret_required)?;
    let client = OneSignalClient::with_base_url(api_key, &endpoints.onesignal)
        .map_err(|_| error::secret_unreadable())?;
    let sent = match probe {
        OneSignalTest::Email(to) => {
            let from_address =
                config_text(config, "emailFromAddress").ok_or_else(error::config_required)?;
            let from_name = config_text(config, "emailFromName").unwrap_or(dto::DEFAULT_FROM_NAME);
            client
                .send_email(
                    app_id,
                    EmailSend {
                        to: to.as_str(),
                        subject: ONESIGNAL_TEST_SUBJECT,
                        html: ONESIGNAL_TEST_HTML,
                        from_name,
                        from_address,
                        reply_to: None,
                        include_unsubscribed: true,
                        idempotency_key,
                        name: TEST_REFERENCE,
                    },
                )
                .await
                .map(|accepted| (NotificationStatus::Sent, accepted.id))
        }
        OneSignalTest::Sms(to) => {
            let sms_from = config_text(config, "smsFrom").ok_or_else(error::config_required)?;
            client
                .send_sms(
                    app_id,
                    SmsSend {
                        to_e164: to.as_str(),
                        text: TEST_TEXT,
                        sms_from,
                        idempotency_key,
                        name: TEST_REFERENCE,
                    },
                )
                .await
                .map(|accepted| (NotificationStatus::Queued, accepted.id))
        }
        OneSignalTest::Push => client
            .send_push(
                app_id,
                PushSend {
                    subscription_ids: subscriptions,
                    heading: ONESIGNAL_PUSH_HEADING,
                    content: TEST_TEXT,
                    url: dto::ADMIN_ORIGIN,
                    idempotency_key,
                    name: TEST_REFERENCE,
                },
            )
            .await
            .map(|accepted| (NotificationStatus::Sent, accepted.id)),
    };
    Ok(match sent {
        Ok((status, id)) => (outcome(status, None), Some(id), None),
        Err(err) => {
            let status = if matches!(err, OneSignalError::NotSubscribed) {
                NotificationStatus::Suppressed
            } else {
                NotificationStatus::Failed
            };
            let code = onesignal_error_code(&err);
            (outcome(status, Some(err.stored_text())), None, Some(code))
        }
    })
}

fn onesignal_error_code(err: &OneSignalError) -> String {
    match err {
        OneSignalError::Server(_) | OneSignalError::Timeout | OneSignalError::Network => {
            "onesignal.ambiguous".to_owned()
        }
        other => format!("onesignal.{}", other.kind()),
    }
}

async fn send_test(
    provider: Provider,
    endpoints: &ProviderEndpoints,
    config: &Value,
    api_key: &str,
    to: &str,
) -> Result<(TestResult, Option<String>), AppError> {
    let stored = |field: &str| {
        config
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    match provider {
        Provider::Onesignal => Err(error::unknown_provider()),
        Provider::Plunk => {
            let from = stored("fromEmail").ok_or_else(error::config_required)?;
            let from_name = stored("fromName").unwrap_or(dto::DEFAULT_FROM_NAME);
            let client = PlunkClient::with_base_url(api_key, &endpoints.plunk)
                .map_err(|_| error::secret_unreadable())?;
            let email = Email {
                to,
                from,
                from_name,
                subject: TEST_SUBJECT,
                html: TEST_HTML,
            };
            Ok(match client.send(email).await {
                Ok(sent) => (
                    outcome(NotificationStatus::Sent, None),
                    sent.event.or(sent.contact),
                ),
                Err(err) => (
                    outcome(NotificationStatus::Failed, Some(err.to_string())),
                    None,
                ),
            })
        }
        Provider::AppstractSms => {
            let sender = stored("senderId").ok_or_else(error::config_required)?;
            let client = AppstractSmsClient::with_base_url(api_key, &endpoints.appstract_sms)
                .map_err(|_| error::secret_unreadable())?;
            let idempotency_key = Uuid::new_v4().to_string();
            Ok(
                match client
                    .send(to, sender, TEST_TEXT, TEST_REFERENCE, &idempotency_key)
                    .await
                {
                    Ok(accepted) => (outcome(NotificationStatus::Queued, None), Some(accepted.id)),
                    Err(err) => (
                        outcome(NotificationStatus::Failed, Some(err.to_string())),
                        None,
                    ),
                },
            )
        }
        Provider::Paystack => {
            let environment = if stored("mode") == Some("live") {
                Environment::Live
            } else {
                Environment::Test
            };
            let client = PaystackClient::with_base_url(environment, api_key, &endpoints.paystack)
                .map_err(|_| error::secret_unreadable())?;
            Ok(match client.check_connection().await {
                Ok(()) => (outcome(NotificationStatus::Sent, None), None),
                Err(err) => (
                    outcome(NotificationStatus::Failed, Some(err.to_string())),
                    None,
                ),
            })
        }
    }
}

fn outcome(status: NotificationStatus, error: Option<String>) -> TestResult {
    TestResult {
        ok: error.is_none(),
        status,
        error: error.map(|text| text.chars().take(MAX_TEST_ERROR_CHARS).collect()),
        log_id: None,
    }
}

fn retry_seconds(oldest_expires_in: Option<f64>) -> i64 {
    oldest_expires_in
        .map(|seconds| seconds.ceil().clamp(1.0, 3600.0))
        .map_or(3600, |seconds| seconds as i64)
}

fn changed_fields(
    current: Option<&SettingRow>,
    config: &Value,
    secret_fields: &[String],
    status: ProviderStatus,
) -> Vec<String> {
    let mut changed = Vec::new();
    if let Some(object) = config.as_object() {
        for (field, value) in object {
            let before = current
                .and_then(|row| row.config.get(field))
                .unwrap_or(&Value::Null);
            if before != value {
                changed.push(format!("config.{field}"));
            }
        }
    }
    for field in secret_fields {
        changed.push(format!("secrets.{field}"));
    }
    if current.map(|row| row.status) != Some(status) {
        changed.push("enabled".to_owned());
    }
    changed
}

fn view(provider: Provider, row: Option<&SettingRow>, live: bool) -> ProviderSettingView {
    let mode = if live { "live" } else { "log" };
    match row {
        None => ProviderSettingView {
            provider: label(provider),
            status: "not_configured",
            mode,
            config: config_view(provider, None),
            secret_last4: json!({}),
            last_tested_at: None,
            last_test_error: None,
            updated_at: None,
            updated_by: None,
            webhook: None,
        },
        Some(row) => ProviderSettingView {
            provider: label(provider),
            status: status_label(row.status),
            mode,
            config: config_view(provider, Some(&row.config)),
            secret_last4: row.secret_last4.clone(),
            last_tested_at: row.last_tested_at,
            last_test_error: row.last_test_error.clone(),
            updated_at: Some(row.updated_at),
            updated_by: row.updated_by_id.map(|user_id| dto::UpdatedBy {
                user_id,
                name: row.updated_by_name.clone(),
            }),
            webhook: None,
        },
    }
}

fn status_label(status: ProviderStatus) -> &'static str {
    match status {
        ProviderStatus::Active => "active",
        ProviderStatus::Disabled => "disabled",
        ProviderStatus::Error => "error",
    }
}

fn selected_secret<'a>(
    provider: Provider,
    config: &Value,
    secrets: &'a SecretMap,
) -> Option<&'a str> {
    let field = selected_secret_field(provider, config);
    secrets.get(field).or_else(|| {
        if provider != Provider::Paystack {
            return None;
        }
        let legacy = secrets.get("apiKey")?;
        let prefix = if field == "liveApiKey" {
            "sk_live_"
        } else {
            "sk_test_"
        };
        legacy.starts_with(prefix).then_some(legacy)
    })
}

fn selected_secret_field(provider: Provider, config: &Value) -> &'static str {
    if provider != Provider::Paystack {
        return "apiKey";
    }
    match config.get("mode").and_then(Value::as_str) {
        Some("live") => "liveApiKey",
        _ => "testApiKey",
    }
}

fn normalise_paystack_keys(pairs: Vec<(String, String)>) -> Vec<(String, String)> {
    pairs
        .into_iter()
        .map(|(field, value)| {
            if field != "apiKey" {
                return (field, value);
            }
            if value.starts_with("sk_live_") {
                ("liveApiKey".to_owned(), value)
            } else if value.starts_with("sk_test_") {
                ("testApiKey".to_owned(), value)
            } else {
                (field, value)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_retry_hint_is_at_least_one_second_and_at_most_an_hour() {
        assert_eq!(retry_seconds(None), 3600);
        assert_eq!(retry_seconds(Some(-5.0)), 1);
        assert_eq!(retry_seconds(Some(120.2)), 121);
        assert_eq!(retry_seconds(Some(99_999.0)), 3600);
    }

    #[test]
    fn a_failed_outcome_is_truncated_and_a_clean_one_has_no_error() {
        let long = outcome(NotificationStatus::Failed, Some("x".repeat(900)));
        assert!(!long.ok);
        assert_eq!(long.error.as_deref().map(str::len), Some(300));

        let clean = outcome(NotificationStatus::Sent, None);
        assert!(clean.ok);
        assert!(clean.error.is_none());
    }

    #[test]
    fn an_unconfigured_provider_shows_every_config_key_as_null() {
        let shown = view(Provider::Plunk, None, false);

        assert_eq!(shown.status, "not_configured");
        assert_eq!(shown.mode, "log");
        assert_eq!(shown.config["fromEmail"], Value::Null);
        assert_eq!(shown.config["replyTo"], Value::Null);
        assert_eq!(shown.secret_last4, json!({}));
    }
}
