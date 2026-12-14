// CLI binary and tests: stdout is the interface, not stray debug output.
#![allow(clippy::print_stdout)]

use sqlx::{PgPool, Postgres, Transaction};
use thiserror::Error;
use uuid::Uuid;

use parbe::audit::{self, Change};
use parbe::config::app_env_or_production;
use serde_json::json;

pub const SYSTEM_AUTH_ID: &str = "system";
pub const SYSTEM_EMAIL: &str = "system@parbe.invalid";
pub const SYSTEM_NAME: &str = "System";
pub const ORG_NAME: &str = "Demo organization";
pub const CURRENCY: &str = "USD";
pub const TIMEZONE: &str = "UTC";

#[derive(Debug, Error)]
pub enum SeedError {
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Usage(String),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("audit error: {0}")]
    App(#[from] parbe::error::AppError),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub owner_email: Option<String>,
}

impl Options {
    pub fn parse<I>(args: I) -> Result<Self, SeedError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
                None => (arg, None),
            };
            match flag.as_str() {
                "--owner-email" => {
                    let value = inline.or_else(|| args.next()).ok_or_else(|| {
                        SeedError::Usage("--owner-email needs an address".to_owned())
                    })?;
                    options.owner_email = Some(normalize_email(&value)?);
                }
                other => {
                    return Err(SeedError::Usage(format!(
                        "unknown argument {other}; use --owner-email <email>"
                    )));
                }
            }
        }
        Ok(options)
    }
}

fn normalize_email(raw: &str) -> Result<String, SeedError> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 254
        && !email.contains(char::is_whitespace)
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if valid {
        Ok(email)
    } else {
        Err(SeedError::Usage(format!("not an email address: {raw}")))
    }
}

// Reads `APP_ENV` fail-closed, exactly like the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guards {
    pub app_env: String,
}

impl Guards {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let get = |key: &str| {
            lookup(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            app_env: app_env_or_production(get("APP_ENV").as_deref()),
        }
    }
}

pub fn check_guards(guards: &Guards) -> Result<(), SeedError> {
    if guards.app_env == "production" {
        return Err(SeedError::Refused(
            "refuses to run with APP_ENV=production or unset; the seed is for local and preview databases only"
                .to_owned(),
        ));
    }
    Ok(())
}

pub async fn execute(pool: &PgPool, options: &Options) -> Result<(), SeedError> {
    let mut tx = pool.begin().await?;
    let system = system_user(&mut tx).await?;
    let org = demo_org(&mut tx, system).await?;

    if let Some(email) = options.owner_email.as_deref() {
        let invited: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO app.invitations (org_id, email, role, invited_by)
             SELECT $1, $2, 'owner'::app.member_role, $3
              WHERE NOT EXISTS (
                    SELECT 1 FROM app.invitations
                     WHERE org_id = $1 AND email = $2 AND status = 'pending')
             RETURNING id",
        )
        .bind(org)
        .bind(email)
        .bind(system)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(invitation) = invited {
            audit::write(
                &mut tx,
                org,
                None,
                Change {
                    action: "invitation.create",
                    entity_type: "invitation",
                    entity_id: Some(invitation),
                    before: None,
                    after: Some(json!({ "email": email, "role": "owner" })),
                },
            )
            .await?;
        }
    }

    tx.commit().await?;
    println!("seeded: organization \"{ORG_NAME}\"");
    if let Some(email) = options.owner_email.as_deref() {
        println!("pending owner invitation for {email}; that user accepts it after signing in");
    }
    Ok(())
}

async fn system_user(tx: &mut Transaction<'_, Postgres>) -> Result<Uuid, SeedError> {
    let inserted: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name)
         VALUES ($1, $2, $3)
         ON CONFLICT (auth_user_id) DO NOTHING
         RETURNING id",
    )
    .bind(SYSTEM_AUTH_ID)
    .bind(SYSTEM_EMAIL)
    .bind(SYSTEM_NAME)
    .fetch_optional(&mut **tx)
    .await?;
    match inserted {
        Some(id) => Ok(id),
        None => Ok(
            sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = $1")
                .bind(SYSTEM_AUTH_ID)
                .fetch_one(&mut **tx)
                .await?,
        ),
    }
}

async fn demo_org(tx: &mut Transaction<'_, Postgres>, system: Uuid) -> Result<Uuid, SeedError> {
    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.organizations WHERE name = $1 LIMIT 1")
            .bind(ORG_NAME)
            .fetch_optional(&mut **tx)
            .await?;
    if let Some(org) = existing {
        return Ok(org);
    }
    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, default_currency, timezone, created_by)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(ORG_NAME)
    .bind(CURRENCY)
    .bind(TIMEZONE)
    .bind(system)
    .fetch_one(&mut **tx)
    .await?;
    audit::write(
        tx,
        org,
        None,
        Change {
            action: "organization.create",
            entity_type: "organization",
            entity_id: Some(org),
            before: None,
            after: Some(json!({ "name": ORG_NAME })),
        },
    )
    .await?;
    Ok(org)
}
