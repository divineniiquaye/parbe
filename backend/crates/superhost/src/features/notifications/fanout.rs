use sqlx::{Acquire, PgConnection, PgPool};
use uuid::Uuid;

use super::dispatch::{self, PushMessage};
use super::events::{self, Event, Rendered, Vars};
use super::inbox::{self, Audience};
use super::preferences::{Caller, Topic, is_locked};
use super::repo;
use super::routing::{self, Surface};
use super::service::Context;
use super::settings;
use crate::enums::NotificationChannel;
use crate::error::AppError;

const PUSH_HEADING_CHARS: usize = 60;
const PUSH_SUBSCRIPTIONS: i64 = 10;
const BALANCE_WINDOW: &str = "6 hours";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipients {
    Guest(Uuid),
    Staff,
}

#[derive(Debug, Clone)]
pub struct Emit {
    pub org_id: Uuid,
    pub event: Event,
    pub entity: Uuid,
    pub reservation_id: Option<Uuid>,
    pub vars: Vars,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub reference: String,
    pub property_name: String,
    pub guest_user_id: Option<Uuid>,
}

pub async fn emit(ctx: &Context<'_>, recipients: Recipients, emit: &Emit) {
    let event = emit.event;
    let users = match (recipients, event.audience()) {
        (Recipients::Guest(user), Audience::Guest) => vec![user],
        (Recipients::Staff, Audience::Staff) => {
            match repo::staff_recipients_with_phone(ctx.db, emit.org_id, event.staff_roles()).await
            {
                Ok(staff) => staff.into_iter().map(|member| member.user_id).collect(),
                Err(err) => {
                    tracing::error!(error = %err, event = event.name(), "could not read the event recipients");
                    return;
                }
            }
        }
        _ => {
            // A guest never gets a staff event, and staff never get a guest event (`data-model.md` §12.5).
            tracing::error!(
                event = event.name(),
                "an event was addressed to the wrong audience"
            );
            return;
        }
    };
    let rendered = match events::render(event, &emit.vars) {
        Ok(rendered) => rendered,
        Err(err) => {
            tracing::error!(event = event.name(), error = ?err, "a notification text was refused");
            return;
        }
    };
    let added = match in_app(ctx, emit, &users, &rendered).await {
        Ok(added) => added,
        Err(err) => {
            tracing::error!(error = %err, event = event.name(), "the in-app rows could not be written");
            return;
        }
    };
    if added.is_empty() {
        return;
    }
    let snapshot = match settings::snapshot(ctx.db, ctx.registry, emit.org_id).await {
        Ok(snapshot) => snapshot,
        Err(err) => {
            tracing::error!(error = %err, event = event.name(), "the push settings could not be read");
            return;
        }
    };
    for user in added {
        push_for(ctx, emit, user, &rendered, &snapshot).await;
    }
}

async fn in_app(
    ctx: &Context<'_>,
    emit: &Emit,
    users: &[Uuid],
    rendered: &Rendered,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let event = emit.event;
    let mut tx = ctx.db.begin().await?;
    if event == Event::StaffSmsBalanceLow {
        // The lock and the check run in the same transaction as the rows, so two warnings cannot both pass.
        sql::lock_balance_window(&mut tx, emit.org_id).await?;
        if sql::balance_warned_recently(&mut tx, emit.org_id).await? {
            tx.rollback().await?;
            return Ok(Vec::new());
        }
    }
    let reservation = emit.reservation_id;
    let mut added = Vec::new();
    for user in users {
        let dedupe = format!("{}:{}:{user}", event.name(), emit.entity);
        let mut savepoint = Acquire::begin(&mut tx).await?;
        let written = inbox::insert(
            &mut *savepoint,
            emit.org_id,
            *user,
            event.audience(),
            event.name(),
            &rendered.title,
            &rendered.body,
            Some(&rendered.link_path),
            reservation,
            Some(&dedupe),
        )
        .await;
        match written {
            Ok(true) => {
                savepoint.commit().await?;
                added.push(*user);
            }
            Ok(false) => savepoint.commit().await?,
            Err(err) => {
                savepoint.rollback().await?;
                tracing::error!(error = %err, event = event.name(), "one in-app row was not written");
            }
        }
    }
    tx.commit().await?;
    Ok(added)
}

async fn push_for(
    ctx: &Context<'_>,
    emit: &Emit,
    user: Uuid,
    rendered: &Rendered,
    snapshot: &settings::Snapshot,
) {
    let event = emit.event;
    let (surface, surface_name, base, audience) = match event.audience() {
        Audience::Guest => (Surface::Web, "web", ctx.web_url, Audience::Guest),
        Audience::Staff => (Surface::Admin, "admin", ctx.admin_url, Audience::Staff),
    };
    if !routing::push_available(&snapshot.settings, &snapshot.live, surface) {
        return;
    }
    if surface == Surface::Web && snapshot.web_app_id.is_none() {
        return;
    }
    let Some(body) = rendered.push_body.as_deref() else {
        return;
    };
    let Some(base) = base
        .map(|url| url.trim_end_matches('/'))
        .filter(|url| !url.is_empty())
    else {
        tracing::error!(
            event = event.name(),
            "the public URL is not set: the push is skipped"
        );
        return;
    };
    if !channel_on(
        ctx.db,
        emit.org_id,
        user,
        audience,
        event.topic(),
        NotificationChannel::Push,
    )
    .await
    {
        return;
    }
    let subscriptions =
        match sql::active_subscriptions(ctx.db, emit.org_id, user, surface_name).await {
            Ok(subscriptions) if !subscriptions.is_empty() => subscriptions,
            Ok(_) => return,
            Err(err) => {
                tracing::error!(error = %err, "the push subscriptions could not be read");
                return;
            }
        };
    let heading = events::cut(&rendered.title, PUSH_HEADING_CHARS);
    let url = format!("{base}{}", rendered.link_path);
    let message = PushMessage {
        org_id: emit.org_id,
        reservation_id: emit.reservation_id,
        template: event.name(),
        surface,
        user_id: user,
        subscriptions: &subscriptions,
        heading: &heading,
        content: body,
        url: &url,
    };
    let Some(outcome) = dispatch::deliver_push(ctx, &message).await else {
        return;
    };
    if outcome.not_subscribed {
        // OneSignal says these subscriptions are gone (`providers.md` §11.5): they are revoked, never re-used.
        if let Err(err) =
            sql::revoke_subscriptions(ctx.db, emit.org_id, user, surface_name, &subscriptions).await
        {
            tracing::error!(error = %err, "the unsubscribed push subscriptions could not be revoked");
        }
    }
}

pub async fn channel_on(
    db: &PgPool,
    org_id: Uuid,
    user: Uuid,
    audience: Audience,
    topic: Topic,
    channel: NotificationChannel,
) -> bool {
    if audience == Audience::Guest && is_locked(Caller::Guest, topic, channel) {
        return true;
    }
    match sql::preference(db, org_id, user, audience, topic, channel).await {
        Ok(enabled) => enabled.unwrap_or(true),
        Err(err) => {
            tracing::error!(error = %err, "a notification preference could not be read; the channel is off");
            false
        }
    }
}

pub async fn reservation_facts(
    db: &PgPool,
    org_id: Uuid,
    reservation_id: Uuid,
) -> Result<Option<Facts>, AppError> {
    Ok(sql::facts(db, org_id, reservation_id)
        .await?
        .map(|row| Facts {
            reference: row.reference.unwrap_or_default(),
            property_name: row.property_name,
            guest_user_id: row.guest_user_id,
        }))
}

mod sql {
    use super::{Audience, NotificationChannel, PgConnection, PgPool, Topic, Uuid};

    #[derive(Debug, sqlx::FromRow)]
    pub struct FactsRow {
        pub reference: Option<String>,
        pub property_name: String,
        pub guest_user_id: Option<Uuid>,
    }

    pub async fn facts(
        db: &PgPool,
        org_id: Uuid,
        reservation_id: Uuid,
    ) -> sqlx::Result<Option<FactsRow>> {
        sqlx::query_as::<_, FactsRow>(
            "SELECT r.booking_ref AS reference, p.name AS property_name, r.guest_user_id
               FROM app.reservations r
               JOIN app.properties p ON p.id = r.property_id AND p.org_id = r.org_id
              WHERE r.org_id = $1 AND r.id = $2",
        )
        .bind(org_id)
        .bind(reservation_id)
        .fetch_optional(db)
        .await
    }

    pub async fn preference(
        db: &PgPool,
        org_id: Uuid,
        user: Uuid,
        audience: Audience,
        topic: Topic,
        channel: NotificationChannel,
    ) -> sqlx::Result<Option<bool>> {
        sqlx::query_scalar(
            "SELECT enabled FROM app.notification_preferences
              WHERE user_id = $1 AND org_id = $2 AND audience = $3 AND topic = $4 AND channel = $5",
        )
        .bind(user)
        .bind(org_id)
        .bind(audience.as_str())
        .bind(topic.as_str())
        .bind(channel)
        .fetch_optional(db)
        .await
    }

    pub async fn active_subscriptions(
        db: &PgPool,
        org_id: Uuid,
        user: Uuid,
        surface: &str,
    ) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar(
            "SELECT subscription_id FROM app.push_subscriptions
              WHERE org_id = $1 AND user_id = $2 AND surface = $3 AND revoked_at IS NULL
              ORDER BY last_seen_at DESC, id DESC
              LIMIT $4",
        )
        .bind(org_id)
        .bind(user)
        .bind(surface)
        .bind(super::PUSH_SUBSCRIPTIONS)
        .fetch_all(db)
        .await
    }

    pub async fn revoke_subscriptions(
        db: &PgPool,
        org_id: Uuid,
        user: Uuid,
        surface: &str,
        subscriptions: &[String],
    ) -> sqlx::Result<u64> {
        sqlx::query(
            "UPDATE app.push_subscriptions SET revoked_at = now()
              WHERE org_id = $1 AND user_id = $2 AND surface = $3
                AND subscription_id = ANY($4) AND revoked_at IS NULL",
        )
        .bind(org_id)
        .bind(user)
        .bind(surface)
        .bind(subscriptions)
        .execute(db)
        .await
        .map(|done| done.rows_affected())
    }

    pub async fn lock_balance_window(conn: &mut PgConnection, org_id: Uuid) -> sqlx::Result<()> {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("staff.sms_balance_low:{org_id}"))
            .execute(conn)
            .await
            .map(|_| ())
    }

    pub async fn balance_warned_recently(
        conn: &mut PgConnection,
        org_id: Uuid,
    ) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM app.notifications
                  WHERE org_id = $1 AND event = 'staff.sms_balance_low'
                    AND created_at > now() - $2::interval)",
        )
        .bind(org_id)
        .bind(super::BALANCE_WINDOW)
        .fetch_one(conn)
        .await
    }
}
