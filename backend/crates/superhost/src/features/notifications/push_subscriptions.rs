use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use super::inbox;
use super::settings;
use crate::auth::{Actor, GuestUser};
use crate::enums::Provider;
use crate::error::AppError;
use crate::features::integrations::ProviderRegistry;
use crate::features::integrations::registry::Resolved;

pub const MAX_ACTIVE: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Web,
    Admin,
}

impl Surface {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Admin => "admin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Who {
    org_id: Uuid,
    user_id: Uuid,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushStatusView {
    pub available: bool,
    pub app_id: Option<String>,
    pub active: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushSubscriptionView {
    pub id: Uuid,
    pub subscription_id: String,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub last_seen_at: OffsetDateTime,
}

#[derive(Debug, Serialize)]
pub struct PushListView {
    pub status: PushStatusView,
    pub subscriptions: Vec<PushSubscriptionView>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubscribeInput {
    pub subscription_id: Uuid,
}

pub async fn guest_list(
    db: &PgPool,
    registry: &ProviderRegistry,
    guest: &GuestUser,
) -> Result<PushListView, AppError> {
    let org_id = inbox::storefront(db).await?;
    list(db, registry, who(org_id, guest.user_id), Surface::Web).await
}

pub async fn guest_subscribe(
    db: &PgPool,
    registry: &ProviderRegistry,
    guest: &GuestUser,
    input: SubscribeInput,
) -> Result<PushSubscriptionView, AppError> {
    let org_id = inbox::storefront(db).await?;
    subscribe(
        db,
        registry,
        who(org_id, guest.user_id),
        Surface::Web,
        input.subscription_id,
    )
    .await
}

pub async fn guest_remove(db: &PgPool, guest: &GuestUser, raw: &str) -> Result<(), AppError> {
    let org_id = inbox::storefront(db).await?;
    remove(db, who(org_id, guest.user_id), Surface::Web, raw).await
}

pub async fn staff_list(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
) -> Result<PushListView, AppError> {
    list(db, registry, staff_who(actor), Surface::Admin).await
}

pub async fn staff_subscribe(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
    input: SubscribeInput,
) -> Result<PushSubscriptionView, AppError> {
    subscribe(
        db,
        registry,
        staff_who(actor),
        Surface::Admin,
        input.subscription_id,
    )
    .await
}

pub async fn staff_remove(db: &PgPool, actor: &Actor, raw: &str) -> Result<(), AppError> {
    remove(db, staff_who(actor), Surface::Admin, raw).await
}

fn who(org_id: Uuid, user_id: Uuid) -> Who {
    Who { org_id, user_id }
}

fn staff_who(actor: &Actor) -> Who {
    who(actor.org_id, actor.user_id)
}

async fn list(
    db: &PgPool,
    registry: &ProviderRegistry,
    who: Who,
    surface: Surface,
) -> Result<PushListView, AppError> {
    let status = push_status(db, registry, who.org_id, surface).await?;
    let rows = sql::active(db, who, surface).await?;
    let active = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    Ok(PushListView {
        status: PushStatusView { active, ..status },
        subscriptions: rows.into_iter().map(view).collect(),
    })
}

async fn subscribe(
    db: &PgPool,
    registry: &ProviderRegistry,
    who: Who,
    surface: Surface,
    subscription: Uuid,
) -> Result<PushSubscriptionView, AppError> {
    if !push_status(db, registry, who.org_id, surface)
        .await?
        .available
    {
        return Err(ApiError::business_rule(
            "push_unavailable",
            "Push notifications are not available right now.",
        )
        .into());
    }
    let mut tx = db.begin().await?;
    let row = sql::upsert(&mut *tx, who, surface, &subscription.to_string()).await?;
    // The newest row is first by last_seen_at, so the revoke below never takes the row just written.
    sql::revoke_past_cap(&mut *tx, who, surface, MAX_ACTIVE).await?;
    tx.commit().await?;
    Ok(view(row))
}

async fn remove(db: &PgPool, who: Who, surface: Surface, raw: &str) -> Result<(), AppError> {
    let subscription = parse_subscription(raw)?;
    let touched = sql::revoke(db, who, surface, &subscription.to_string()).await?;
    if touched == 0 {
        return Err(ApiError::not_found().into());
    }
    Ok(())
}

async fn push_status(
    db: &PgPool,
    registry: &ProviderRegistry,
    org_id: Uuid,
    surface: Surface,
) -> Result<PushStatusView, AppError> {
    let snapshot = settings::snapshot(db, registry, org_id).await?;
    let app_id = match surface {
        Surface::Web => snapshot.web_app_id.clone(),
        Surface::Admin => match registry.resolve(db, org_id, Provider::Onesignal).await? {
            Resolved::Live(onesignal) => onesignal
                .config_str("adminAppId")
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            Resolved::Log(_) => None,
        },
    };
    let surface_ready = match surface {
        Surface::Web => snapshot.live.onesignal,
        Surface::Admin => snapshot.live.admin_push_app,
    };
    let available = snapshot.settings.push_enabled && surface_ready && app_id.is_some();
    Ok(PushStatusView {
        available,
        app_id: if available { app_id } else { None },
        active: 0,
    })
}

fn parse_subscription(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| {
        let mut fields = FieldErrors::new();
        fields.add("subscriptionId", "must be a uuid");
        ApiError::fields(fields).into()
    })
}

fn view(row: sql::Row) -> PushSubscriptionView {
    PushSubscriptionView {
        id: row.id,
        subscription_id: row.subscription_id,
        created_at: row.created_at,
        last_seen_at: row.last_seen_at,
    }
}

mod sql {
    use super::{OffsetDateTime, PgExecutor, PgPool, Surface, Uuid, Who};

    #[derive(Debug, sqlx::FromRow)]
    pub struct Row {
        pub id: Uuid,
        pub subscription_id: String,
        pub created_at: OffsetDateTime,
        pub last_seen_at: OffsetDateTime,
    }

    pub async fn active(db: &PgPool, who: Who, surface: Surface) -> sqlx::Result<Vec<Row>> {
        sqlx::query_as::<_, Row>(
            "SELECT id, subscription_id, created_at, last_seen_at FROM app.push_subscriptions
              WHERE org_id = $1 AND user_id = $2 AND surface = $3 AND revoked_at IS NULL
              ORDER BY last_seen_at DESC, id DESC",
        )
        .bind(who.org_id)
        .bind(who.user_id)
        .bind(surface.as_str())
        .fetch_all(db)
        .await
    }

    pub async fn upsert<'e>(
        ex: impl PgExecutor<'e>,
        who: Who,
        surface: Surface,
        subscription: &str,
    ) -> sqlx::Result<Row> {
        sqlx::query_as::<_, Row>(
            "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id, last_seen_at)
             VALUES ($1, $2, $3, $4, now())
             ON CONFLICT (surface, subscription_id) DO UPDATE
               SET org_id = EXCLUDED.org_id, user_id = EXCLUDED.user_id,
                   revoked_at = NULL, last_seen_at = now()
             RETURNING id, subscription_id, created_at, last_seen_at",
        )
        .bind(who.org_id)
        .bind(who.user_id)
        .bind(surface.as_str())
        .bind(subscription)
        .fetch_one(ex)
        .await
    }

    pub async fn revoke_past_cap<'e>(
        ex: impl PgExecutor<'e>,
        who: Who,
        surface: Surface,
        keep: i64,
    ) -> sqlx::Result<u64> {
        sqlx::query(
            "UPDATE app.push_subscriptions SET revoked_at = now()
              WHERE id IN (
                SELECT id FROM app.push_subscriptions
                 WHERE org_id = $1 AND user_id = $2 AND surface = $3 AND revoked_at IS NULL
                 ORDER BY last_seen_at DESC, id DESC
                 OFFSET $4)",
        )
        .bind(who.org_id)
        .bind(who.user_id)
        .bind(surface.as_str())
        .bind(keep)
        .execute(ex)
        .await
        .map(|done| done.rows_affected())
    }

    pub async fn revoke<'e>(
        ex: impl PgExecutor<'e>,
        who: Who,
        surface: Surface,
        subscription: &str,
    ) -> sqlx::Result<u64> {
        sqlx::query(
            "UPDATE app.push_subscriptions SET revoked_at = COALESCE(revoked_at, now())
              WHERE org_id = $1 AND user_id = $2 AND surface = $3 AND subscription_id = $4",
        )
        .bind(who.org_id)
        .bind(who.user_id)
        .bind(surface.as_str())
        .bind(subscription)
        .execute(ex)
        .await
        .map(|done| done.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_id_must_be_a_uuid() {
        let id = Uuid::new_v4();
        assert_eq!(parse_subscription(&id.to_string()).ok(), Some(id));
        assert!(parse_subscription("abc").is_err());
        assert!(parse_subscription("").is_err());
    }

    #[test]
    fn the_surfaces_have_their_wire_names() {
        assert_eq!(Surface::Web.as_str(), "web");
        assert_eq!(Surface::Admin.as_str(), "admin");
    }
}
