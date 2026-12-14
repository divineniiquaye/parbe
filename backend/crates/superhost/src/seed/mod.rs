// CLI binary and tests: stdout is the interface, not stray debug output.
#![allow(clippy::print_stdout)]

mod bootstrap;
mod build;
mod engagement;
mod expenses;
pub mod notifications;
pub mod spec;

use std::fmt;

use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use thiserror::Error;
use uuid::Uuid;

use superhost::audit::{self, Change};
use superhost::config::app_env_or_production;
use superhost::crypto::{Aad, CryptoError, EncryptionKey, SecretMap};
use superhost::enums::Provider;

pub use bootstrap::{bootstrap, remove_legacy_demo, remove_legacy_users_mirror};

pub(super) type Tx<'a> = Transaction<'a, Postgres>;

#[derive(Debug, Error)]
pub enum SeedError {
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Usage(String),
    #[error(
        "Better Auth user {0} is missing; run `pnpm --filter @superhost/admin seed:auth` first"
    )]
    MissingAuthUser(String),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("audit error: {0}")]
    App(#[from] superhost::error::AppError),
    #[error("encryption key: {0}")]
    Crypto(#[from] CryptoError),
}

impl SeedError {
    pub(super) fn refused(message: impl Into<String>) -> Self {
        Self::Refused(message.into())
    }

    pub(super) fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Local,
    StorefrontBootstrap,
    RemoveLegacyDemo,
    RemoveLegacyUsersMirror,
}

impl Mode {
    fn is_orchestrator_only(self) -> bool {
        !matches!(self, Self::Local)
    }

    fn flag(self) -> &'static str {
        match self {
            Self::Local => "seed",
            Self::StorefrontBootstrap => "--storefront-bootstrap",
            Self::RemoveLegacyDemo => "--remove-legacy-demo",
            Self::RemoveLegacyUsersMirror => "--remove-legacy-users-mirror",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub mode: Mode,
    pub owner_email: Option<String>,
    pub expect_key_check: Option<String>,
}

impl Options {
    pub fn parse<I>(args: I) -> Result<Self, SeedError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut options = Self::default();
        let mut mode_set = false;
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
                None => (arg, None),
            };
            match flag.as_str() {
                "--storefront-bootstrap" => {
                    set_mode(&mut options, &mut mode_set, Mode::StorefrontBootstrap)?;
                    no_value(&flag, inline)?;
                }
                "--remove-legacy-demo" => {
                    set_mode(&mut options, &mut mode_set, Mode::RemoveLegacyDemo)?;
                    no_value(&flag, inline)?;
                }
                "--remove-legacy-users-mirror" => {
                    set_mode(&mut options, &mut mode_set, Mode::RemoveLegacyUsersMirror)?;
                    no_value(&flag, inline)?;
                }
                "--owner-email" => {
                    let value = value_for(&flag, inline, &mut args)?;
                    options.owner_email = Some(value);
                }
                "--expect-key-check" => {
                    let value = value_for(&flag, inline, &mut args)?;
                    options.expect_key_check = Some(value);
                }
                other => {
                    return Err(SeedError::usage(format!(
                        "unknown argument {other}; use --storefront-bootstrap, --remove-legacy-demo or --remove-legacy-users-mirror"
                    )));
                }
            }
        }

        if options.mode == Mode::StorefrontBootstrap {
            let Some(email) = options.owner_email.as_deref() else {
                return Err(SeedError::usage(
                    "--storefront-bootstrap requires --owner-email <email>",
                ));
            };
            options.owner_email = Some(normalize_owner_email(email)?);
        } else if options.owner_email.is_some() {
            return Err(SeedError::usage(
                "--owner-email is only used with --storefront-bootstrap",
            ));
        }

        Ok(options)
    }
}

fn set_mode(options: &mut Options, mode_set: &mut bool, mode: Mode) -> Result<(), SeedError> {
    if *mode_set {
        return Err(SeedError::usage(
            "choose one of --storefront-bootstrap, --remove-legacy-demo or --remove-legacy-users-mirror",
        ));
    }
    options.mode = mode;
    *mode_set = true;
    Ok(())
}

fn no_value(flag: &str, inline: Option<String>) -> Result<(), SeedError> {
    if inline.is_some() {
        return Err(SeedError::usage(format!("{flag} takes no value")));
    }
    Ok(())
}

fn value_for(
    flag: &str,
    inline: Option<String>,
    args: &mut impl Iterator<Item = String>,
) -> Result<String, SeedError> {
    inline
        .or_else(|| args.next())
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim().to_owned())
        .ok_or_else(|| SeedError::usage(format!("{flag} needs a value")))
}

fn normalize_owner_email(raw: &str) -> Result<String, SeedError> {
    let email = raw.trim().to_ascii_lowercase();
    let valid = email.len() >= 3
        && email.len() <= 254
        && !email.chars().any(char::is_whitespace)
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.')
        });
    if !valid {
        return Err(SeedError::usage(
            "--owner-email must be one email address without spaces",
        ));
    }
    Ok(email)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guards {
    pub app_env: String,
    pub orchestrator: bool,
    // `APP_ENCRYPTION_KEY`, kept as the raw shell value and never printed.
    pub encryption_key: Option<String>,
    // `SEED_PLUNK_API_KEY`, never printed.
    pub plunk_key: Option<String>,
    // `SEED_APPSTRACT_API_KEY`, never printed.
    pub appstract_key: Option<String>,
}

impl Guards {
    #[allow(dead_code)] // the test crate compiles this module without the binary, so `main` is the only caller
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    // Reads through a lookup.
    // `APP_ENV` fails closed, exactly like [`app_env_or_production`].
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let get = |key: &str| {
            lookup(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            app_env: app_env_or_production(get("APP_ENV").as_deref()),
            orchestrator: get("SUPERHOST_ORCHESTRATOR").as_deref() == Some("1"),
            encryption_key: get("APP_ENCRYPTION_KEY"),
            plunk_key: get("SEED_PLUNK_API_KEY"),
            appstract_key: get("SEED_APPSTRACT_API_KEY"),
        }
    }

    pub fn has_provider_keys(&self) -> bool {
        self.plunk_key.is_some() || self.appstract_key.is_some()
    }
}

pub fn check_guards(options: &Options, guards: &Guards) -> Result<(), SeedError> {
    if options.mode == Mode::Local && guards.app_env == "production" {
        return Err(SeedError::refused(
            "refuses to run with APP_ENV=production; use --storefront-bootstrap or --remove-legacy-demo (EB-16)",
        ));
    }
    if options.mode.is_orchestrator_only() && !guards.orchestrator {
        return Err(SeedError::refused(format!(
            "{} is orchestrator only; set SUPERHOST_ORCHESTRATOR=1",
            options.mode.flag()
        )));
    }
    if options.mode == Mode::StorefrontBootstrap && options.owner_email.is_none() {
        return Err(SeedError::usage(
            "--storefront-bootstrap requires --owner-email <email>",
        ));
    }

    let writes_providers = matches!(options.mode, Mode::Local | Mode::StorefrontBootstrap);
    if writes_providers && guards.has_provider_keys() {
        if options.mode == Mode::StorefrontBootstrap && options.expect_key_check.is_none() {
            return Err(SeedError::usage(
                "--storefront-bootstrap with SEED_PLUNK_API_KEY or SEED_APPSTRACT_API_KEY requires --expect-key-check <hex from /health>",
            ));
        }
        if guards.encryption_key.is_none() {
            return Err(SeedError::refused(
                "SEED_PLUNK_API_KEY/SEED_APPSTRACT_API_KEY require APP_ENCRYPTION_KEY in the same shell",
            ));
        }
    }

    if let Some(expected) = options.expect_key_check.as_deref() {
        let Some(raw) = guards.encryption_key.as_deref() else {
            return Err(SeedError::refused(
                "--expect-key-check needs APP_ENCRYPTION_KEY in the same shell",
            ));
        };
        let key = EncryptionKey::from_base64(raw)?;
        let actual = key.key_check()?;
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(SeedError::refused(
                "APP_ENCRYPTION_KEY does not match --expect-key-check; refusing to write provider rows",
            ));
        }
    }

    Ok(())
}

#[derive(Default)]
pub struct ProviderKeys {
    pub encryption: Option<EncryptionKey>,
    pub plunk: Option<String>,
    pub appstract: Option<String>,
}

impl fmt::Debug for ProviderKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderKeys")
            .field("encryption", &self.encryption.is_some())
            .field("plunk", &self.plunk.as_ref().map(|_| "<redacted>"))
            .field("appstract", &self.appstract.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl ProviderKeys {
    pub fn from_guards(guards: &Guards) -> Result<Self, SeedError> {
        let encryption = if guards.has_provider_keys() {
            guards
                .encryption_key
                .as_deref()
                .map(EncryptionKey::from_base64)
                .transpose()?
        } else {
            None
        };
        Ok(Self {
            encryption,
            plunk: guards.plunk_key.clone(),
            appstract: guards.appstract_key.clone(),
        })
    }

    pub fn has_any(&self) -> bool {
        self.plunk.is_some() || self.appstract.is_some()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SeedSummary {
    pub(super) org_id: Uuid,
    pub deleted_orgs: u64,
    pub properties: usize,
    pub listings: usize,
    pub reservations: usize,
    pub blocks: usize,
    pub turnovers: usize,
    pub tickets: usize,
    pub expenses: usize,
    pub bot_answers: usize,
    pub canned_replies: usize,
    pub chats: usize,
    pub reviews: usize,
    pub restrictions: usize,
    pub payment_attempts: usize,
    pub refunds: usize,
    pub analytics_events: usize,
    pub providers: usize,
    pub notification_logs: usize,
    pub notification_attempts: usize,
    pub notification_events: usize,
    pub notifications: usize,
}

pub async fn execute(pool: &PgPool, options: &Options, guards: &Guards) -> Result<(), SeedError> {
    check_guards(options, guards)?;
    match options.mode {
        Mode::Local => {
            let keys = ProviderKeys::from_guards(guards)?;
            let summary = seed_demo(pool, &keys).await?;
            println!(
                "seed: \"{}\" recreated for {} demo users ({} deleted org(s), {} properties, {} listings, {} reservations, {} blocks, {} turnovers, {} tickets, {} expenses, {} bot answers, {} canned replies, {} chats, {} reviews, {} restrictions, {} payment attempts, {} refunds, {} analytics events, {} provider row(s), {} notification log row(s), {} in-app notification(s))",
                spec::ORG_NAME,
                spec::DEMO_USERS.len(),
                summary.deleted_orgs,
                summary.properties,
                summary.listings,
                summary.reservations,
                summary.blocks,
                summary.turnovers,
                summary.tickets,
                summary.expenses,
                summary.bot_answers,
                summary.canned_replies,
                summary.chats,
                summary.reviews,
                summary.restrictions,
                summary.payment_attempts,
                summary.refunds,
                summary.analytics_events,
                summary.providers,
                summary.notification_logs,
                summary.notifications
            );
            println!(
                "seed: demo notes (accounts, SQL for the hourly-gate and auto-request demos): backend/crates/superhost/src/seed/DEMO.md"
            );
        }
        Mode::StorefrontBootstrap => {
            let keys = ProviderKeys::from_guards(guards)?;
            let Some(owner_email) = options.owner_email.as_deref() else {
                return Err(SeedError::usage(
                    "--storefront-bootstrap requires --owner-email <email>",
                ));
            };
            let outcome = bootstrap(pool, owner_email, &keys).await?;
            println!(
                "seed: storefront bootstrap: org {}, invitation {}, {} provider row(s) created",
                if outcome.org_created {
                    "created"
                } else {
                    "kept"
                },
                if outcome.invitation_created {
                    "created"
                } else {
                    "kept"
                },
                outcome.providers_created
            );
        }
        Mode::RemoveLegacyDemo => remove_legacy_demo(pool).await?,
        Mode::RemoveLegacyUsersMirror => {
            let removed = remove_legacy_users_mirror(pool).await?;
            println!("seed: removed {removed} legacy app.users row(s)");
        }
    }
    Ok(())
}

type AuthUserRow = (
    String,
    String,
    String,
    Option<bool>,
    Option<String>,
    Option<bool>,
);

pub(super) struct AuthUser {
    pub id: String,
    pub email: String,
    pub name: String,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
}

async fn auth_users(pool: &PgPool) -> Result<Vec<AuthUser>, SeedError> {
    let emails: Vec<String> = spec::DEMO_USERS
        .iter()
        .map(|user| user.email.to_owned())
        .collect();
    let rows: Vec<AuthUserRow> = sqlx::query_as(
        r#"SELECT id, lower(email), name, "emailVerified", "phoneNumber", "phoneNumberVerified"
             FROM public."user"
            WHERE lower(email) = ANY($1::text[])"#,
    )
    .bind(emails)
    .fetch_all(pool)
    .await?;

    spec::DEMO_USERS
        .iter()
        .map(|expected| {
            rows.iter()
                .find(|row| row.1 == expected.email)
                .map(
                    |(id, email, name, email_verified, phone, phone_verified)| AuthUser {
                        id: id.clone(),
                        email: email.clone(),
                        name: if name.is_empty() {
                            expected.name.to_owned()
                        } else {
                            name.clone()
                        },
                        email_verified: email_verified.unwrap_or(false),
                        phone: phone.clone().or_else(|| expected.phone.map(str::to_owned)),
                        phone_verified: phone_verified.unwrap_or(false),
                    },
                )
                .ok_or_else(|| SeedError::MissingAuthUser(expected.email.to_owned()))
        })
        .collect()
}

pub(super) struct Team {
    pub owner: Uuid,
    pub manager: Uuid,
    pub cleaner: Uuid,
    pub fixit: Uuid,
    pub guest: Uuid,
    pub support: Uuid,
}

async fn upsert_users(tx: &mut Tx<'_>, users: &[AuthUser]) -> Result<Team, SeedError> {
    let mut ids = Vec::with_capacity(users.len());
    for user in users {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO app.users (auth_user_id, email, name, email_verified, phone, phone_verified)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (auth_user_id) DO UPDATE SET
                 email = EXCLUDED.email,
                 name = EXCLUDED.name,
                 email_verified = EXCLUDED.email_verified,
                 phone = EXCLUDED.phone,
                 phone_verified = EXCLUDED.phone_verified
             RETURNING id",
        )
        .bind(&user.id)
        .bind(&user.email)
        .bind(&user.name)
        .bind(user.email_verified)
        .bind(user.phone.as_deref())
        .bind(user.phone_verified)
        .fetch_one(&mut **tx)
        .await?;
        ids.push(id);
    }
    Ok(Team {
        owner: ids[0],
        manager: ids[1],
        cleaner: ids[2],
        fixit: ids[3],
        guest: ids[4],
        support: ids[5],
    })
}

pub async fn seed_demo(pool: &PgPool, keys: &ProviderKeys) -> Result<SeedSummary, SeedError> {
    let users = auth_users(pool).await?;

    let mut tx = pool.begin().await?;
    let team = upsert_users(&mut tx, &users).await?;
    let seed_ids = seed_user_ids(&mut tx).await?;
    let deleted_orgs = delete_demo_orgs(&mut tx, &seed_ids).await?;
    let mut summary = build::demo_org(&mut tx, &team).await?;
    summary.deleted_orgs = deleted_orgs;
    summary.providers = if keys.has_any() {
        write_providers(&mut tx, summary.org_id, team.owner, keys).await?
    } else {
        0
    };
    tx.commit().await?;
    Ok(summary)
}

async fn seed_user_ids(tx: &mut Tx<'_>) -> Result<Vec<Uuid>, SeedError> {
    let mut emails: Vec<String> = spec::DEMO_USERS
        .iter()
        .map(|user| user.email.to_owned())
        .collect();
    emails.extend(spec::LEGACY_EMAILS.iter().map(|email| (*email).to_owned()));
    Ok(
        sqlx::query_scalar("SELECT id FROM app.users WHERE lower(email) = ANY($1::text[])")
            .bind(emails)
            .fetch_all(&mut **tx)
            .await?,
    )
}

async fn delete_demo_orgs(tx: &mut Tx<'_>, seed_ids: &[Uuid]) -> Result<u64, SeedError> {
    if seed_ids.is_empty() {
        return Ok(0);
    }
    let deleted = sqlx::query(
        "DELETE FROM app.organizations
          WHERE name = ANY($1::text[]) AND created_by = ANY($2::uuid[])",
    )
    .bind(vec![
        spec::ORG_NAME.to_owned(),
        spec::LEGACY_ORG_NAME.to_owned(),
    ])
    .bind(seed_ids.to_vec())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(deleted)
}

// Writes active provider rows for the org, keeping existing rows untouched (bootstrap idempotency).
// The keys are sealed under `provider_settings|<org>|<provider>` and never printed or audited.
pub(super) async fn write_providers(
    tx: &mut Tx<'_>,
    org: Uuid,
    actor: Uuid,
    keys: &ProviderKeys,
) -> Result<usize, SeedError> {
    let Some(encryption) = keys.encryption.as_ref() else {
        return Err(SeedError::refused(
            "provider keys need APP_ENCRYPTION_KEY in the same shell",
        ));
    };
    let mut created = 0;
    for (provider, label, api_key) in [
        (Provider::Plunk, "plunk", keys.plunk.as_deref()),
        (
            Provider::AppstractSms,
            "appstract_sms",
            keys.appstract.as_deref(),
        ),
    ] {
        let Some(api_key) = api_key else {
            continue;
        };
        let config = json!({
            "fromEmail": spec::FROM_EMAIL,
            "fromName": spec::FROM_NAME,
            "senderId": spec::SENDER_ID,
        });
        let secrets = SecretMap::from_pairs([("apiKey", api_key)]);
        let sealed = encryption.seal_secrets(&secrets, &Aad::provider_settings(org, label))?;
        let id: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO app.provider_settings
                 (org_id, provider, status, config, secret_ciphertext, secret_nonce, secret_last4,
                  key_version, updated_by)
             VALUES ($1, $2, 'active', $3, $4, $5, $6, 1, $7)
             ON CONFLICT (org_id, provider) DO NOTHING
             RETURNING id",
        )
        .bind(org)
        .bind(provider)
        .bind(config.clone())
        .bind(sealed.ciphertext())
        .bind(sealed.nonce().as_slice())
        .bind(secrets.last4_json())
        .bind(actor)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = id {
            audit::write(
                tx,
                org,
                Some(actor),
                Change {
                    action: "integration.update",
                    entity_type: "provider_setting",
                    entity_id: Some(id),
                    before: None,
                    after: Some(json!({
                        "provider": label,
                        "status": "active",
                        "config": config,
                    })),
                },
            )
            .await?;
            created += 1;
        }
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guards(app_env: &str) -> Guards {
        Guards {
            app_env: app_env.to_owned(),
            ..Guards::default()
        }
    }

    #[test]
    fn local_seed_refuses_production_but_bootstrap_and_removal_are_orchestrator_only() {
        assert!(
            check_guards(&Options::default(), &guards("production")).is_err(),
            "the demo seed never touches production"
        );
        let bootstrap = Options {
            mode: Mode::StorefrontBootstrap,
            owner_email: Some("owner@ebaar.example".into()),
            expect_key_check: None,
        };
        assert!(check_guards(&bootstrap, &guards("production")).is_err());
        let orchestrator = Guards {
            app_env: "production".into(),
            orchestrator: true,
            ..Guards::default()
        };
        assert!(check_guards(&bootstrap, &orchestrator).is_ok());
        assert!(
            check_guards(&Options::default(), &guards("development")).is_ok(),
            "the local seed runs in development"
        );
    }

    #[test]
    fn provider_keys_need_the_master_key_and_bootstrap_needs_the_key_check() {
        let options = Options {
            mode: Mode::StorefrontBootstrap,
            owner_email: Some("owner@ebaar.example".into()),
            expect_key_check: Some("00".repeat(16)),
        };
        let mut env = Guards {
            app_env: "production".into(),
            orchestrator: true,
            plunk_key: Some("sk_test_plunk_12345678".into()),
            ..Guards::default()
        };
        assert!(
            check_guards(&options, &env).is_err(),
            "no APP_ENCRYPTION_KEY"
        );
        env.encryption_key = Some("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into());
        assert!(
            check_guards(&options, &env).is_err(),
            "a wrong key check must refuse"
        );
        let expected = EncryptionKey::from_bytes([0; 32]).key_check().unwrap();
        let options = Options {
            expect_key_check: Some(expected),
            ..options
        };
        assert!(check_guards(&options, &env).is_ok());
        let no_expect = Options {
            expect_key_check: None,
            ..options
        };
        assert!(check_guards(&no_expect, &env).is_err());
    }

    #[test]
    fn flags_parse_and_unknown_or_duplicate_modes_are_refused() {
        let parsed = Options::parse([
            "--storefront-bootstrap".to_owned(),
            "--owner-email=Owner@Ebaar.Example".to_owned(),
            "--expect-key-check".to_owned(),
            "abcd".to_owned(),
        ])
        .unwrap();
        assert_eq!(parsed.mode, Mode::StorefrontBootstrap);
        assert_eq!(parsed.owner_email.as_deref(), Some("owner@ebaar.example"));
        assert_eq!(parsed.expect_key_check.as_deref(), Some("abcd"));

        assert!(Options::parse(["--nope".to_owned()]).is_err());
        assert!(
            Options::parse([
                "--remove-legacy-demo".to_owned(),
                "--storefront-bootstrap".to_owned()
            ])
            .is_err()
        );
        assert!(Options::parse(["--storefront-bootstrap".to_owned()]).is_err());
    }
}
