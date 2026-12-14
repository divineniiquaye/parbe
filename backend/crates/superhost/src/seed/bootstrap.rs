use sqlx::PgPool;
use uuid::Uuid;

use super::spec;
use super::{ProviderKeys, SeedError, Tx, write_providers};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BootstrapOutcome {
    pub org_created: bool,
    pub invitation_created: bool,
    pub providers_created: usize,
}

pub async fn bootstrap(
    pool: &PgPool,
    owner_email: &str,
    keys: &ProviderKeys,
) -> Result<BootstrapOutcome, SeedError> {
    let mut tx = pool.begin().await?;
    let system = system_user(&mut tx).await?;

    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.organizations WHERE is_storefront LIMIT 1")
            .fetch_optional(&mut *tx)
            .await?;
    let (org, org_created) = match existing {
        Some(org) => (org, false),
        None => {
            let org: Uuid = sqlx::query_scalar(
                "INSERT INTO app.organizations
                     (name, is_storefront, default_currency, timezone, created_by)
                 VALUES ($1, true, $2, $3, $4)
                 RETURNING id",
            )
            .bind(spec::ORG_NAME)
            .bind(spec::CURRENCY)
            .bind(spec::TIMEZONE)
            .bind(system)
            .fetch_one(&mut *tx)
            .await?;
            (org, true)
        }
    };

    let invitation: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO app.invitations (org_id, email, role, invited_by)
         SELECT $1, $2, 'owner'::app.member_role, $3
          WHERE NOT EXISTS (
                SELECT 1 FROM app.invitations
                 WHERE org_id = $1 AND email = $2 AND status = 'pending')
         RETURNING id",
    )
    .bind(org)
    .bind(owner_email)
    .bind(system)
    .fetch_optional(&mut *tx)
    .await?;

    let providers_created = if keys.has_any() {
        write_providers(&mut tx, org, system, keys).await?
    } else {
        0
    };
    tx.commit().await?;

    Ok(BootstrapOutcome {
        org_created,
        invitation_created: invitation.is_some(),
        providers_created,
    })
}

async fn system_user(tx: &mut Tx<'_>) -> Result<Uuid, SeedError> {
    let inserted: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name)
         VALUES ($1, $2, $3)
         ON CONFLICT (auth_user_id) DO NOTHING
         RETURNING id",
    )
    .bind(spec::SYSTEM_AUTH_ID)
    .bind(spec::SYSTEM_EMAIL)
    .bind(spec::SYSTEM_NAME)
    .fetch_optional(&mut **tx)
    .await?;
    match inserted {
        Some(id) => Ok(id),
        None => Ok(
            sqlx::query_scalar("SELECT id FROM app.users WHERE auth_user_id = $1")
                .bind(spec::SYSTEM_AUTH_ID)
                .fetch_one(&mut **tx)
                .await?,
        ),
    }
}

pub async fn remove_legacy_demo(pool: &PgPool) -> Result<(), SeedError> {
    let mut tx = pool.begin().await?;
    let seed_ids = seed_user_ids(&mut tx).await?;

    let orgs: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM app.organizations
          WHERE name = $1 AND created_by = ANY($2::uuid[])
          ORDER BY created_at",
    )
    .bind(spec::LEGACY_ORG_NAME)
    .bind(&seed_ids)
    .fetch_all(&mut *tx)
    .await?;

    if orgs.is_empty() {
        println!(
            "seed: no \"{}\" org created by a seed user; nothing to remove",
            spec::LEGACY_ORG_NAME
        );
    }
    for (org, name) in &orgs {
        let urls: Vec<String> =
            sqlx::query_scalar("SELECT url FROM app.uploads WHERE org_id = $1 ORDER BY created_at")
                .bind(org)
                .fetch_all(&mut *tx)
                .await?;
        println!("seed: deleting \"{name}\" ({org})");
        for url in urls {
            println!("seed: blob to delete with del(): {url}");
        }
        sqlx::query("DELETE FROM app.organizations WHERE id = $1")
            .bind(org)
            .execute(&mut *tx)
            .await?;
    }

    let legacy: Vec<(String, Uuid, String)> = sqlx::query_as(
        "SELECT email, id, auth_user_id FROM app.users
          WHERE lower(email) = ANY($1::text[])
          ORDER BY email",
    )
    .bind(legacy_emails())
    .fetch_all(&mut *tx)
    .await?;
    for (email, app_id, auth_id) in legacy {
        println!("seed: legacy user {email}: app.users {app_id}, auth user {auth_id}");
    }

    tx.commit().await?;
    Ok(())
}

pub async fn remove_legacy_users_mirror(pool: &PgPool) -> Result<u64, SeedError> {
    let mut tx = pool.begin().await?;
    let removed = sqlx::query("DELETE FROM app.users WHERE lower(email) = ANY($1::text[])")
        .bind(legacy_emails())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(removed)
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

fn legacy_emails() -> Vec<String> {
    spec::LEGACY_EMAILS
        .iter()
        .map(|email| (*email).to_owned())
        .collect()
}
