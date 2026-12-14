use std::time::Duration;

use sqlx::PgConnection;
use superhost_connectors::appstract_sms::{self, AppstractSmsClient, MessageRecord};
use superhost_connectors::onesignal::{MessageReport, OneSignalClient};
use time::OffsetDateTime;
use tokio::time::{Instant, timeout};
use uuid::Uuid;

use super::repo;
use super::status_repo::{self, Due, Transition};
use super::webhooks;
use crate::audit;
use crate::enums::{NotificationStatus, Provider};
use crate::features::integrations::Resolved;
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub const RECONCILE_JOB: &str = "notifications.reconcile";
pub const PURGE_JOB: &str = "notifications.purge";

const RECONCILE_BATCH: i64 = 10;
const ONESIGNAL_BATCH: i64 = 4;
const PURGE_BATCH: i64 = 5_000;
const LAST_CHECK: i16 = 5;
const MIN_CHECK_BUDGET: Duration = Duration::from_millis(200);

pub struct ReconcileJob;

impl Job for ReconcileJob {
    fn name(&self) -> &'static str {
        RECONCILE_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a> {
        Box::pin(reconcile(ctx, deadline))
    }
}

pub struct PurgeJob;

impl Job for PurgeJob {
    fn name(&self) -> &'static str {
        PURGE_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        Box::pin(purge(ctx))
    }
}

async fn reconcile(ctx: JobContext<'_>, deadline: Instant) -> Result<u32, JobError> {
    let Some(org) = orgs::service::storefront_org_id(ctx.pool)
        .await
        .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?
    else {
        return Ok(0);
    };
    let due = claim(ctx, org).await?;
    let mut checked: u32 = 0;
    let mut index = 0;
    while index < due.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining < MIN_CHECK_BUDGET {
            break;
        }
        check(&ctx, org, &due[index], remaining).await;
        checked = checked.saturating_add(1);
        index += 1;
    }
    if index < due.len() {
        // The tick ran out of budget: the claimed checks that never ran are due again at the next tick.
        let left: Vec<Uuid> = due[index..].iter().map(|row| row.id).collect();
        let mut conn = ctx
            .pool
            .acquire()
            .await
            .map_err(|error| JobError::partial(checked, format!("{RECONCILE_JOB}: {error}")))?;
        status_repo::restore_due(&mut conn, org, &left, ctx.started_at)
            .await
            .map_err(|error| JobError::partial(checked, format!("{RECONCILE_JOB}: {error}")))?;
        return Err(JobError::partial(
            checked,
            "the tick budget ended before every due check",
        ));
    }
    Ok(checked)
}

async fn claim(ctx: JobContext<'_>, org: Uuid) -> Result<Vec<Due>, JobError> {
    let mut conn = ctx
        .pool
        .begin()
        .await
        .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
    let mut due = status_repo::claim_due(&mut conn, org, ctx.started_at, true, ONESIGNAL_BATCH)
        .await
        .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
    let room = RECONCILE_BATCH - i64::try_from(due.len()).unwrap_or(i64::MAX);
    let others = status_repo::claim_due(&mut conn, org, ctx.started_at, false, room.max(0))
        .await
        .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
    due.extend(others);
    conn.commit()
        .await
        .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
    Ok(due)
}

async fn check(ctx: &JobContext<'_>, org: Uuid, due: &Due, budget: Duration) {
    let result = if due.provider == "onesignal" {
        check_onesignal(ctx, org, due, budget).await
    } else {
        check_appstract(ctx, org, due, budget).await
    };
    if let Err(error) = result {
        tracing::warn!(attempt = %due.id, error = %error, "a reconcile check could not be recorded");
    }
    if due.check_count == LAST_CHECK {
        // After the 25 h check a non-final attempt expires, whatever the provider answered (`data-model.md` §12.4).
        if let Err(error) = expire(ctx, org, due).await {
            tracing::warn!(attempt = %due.id, error = %error, "a reconcile expiry could not be recorded");
        }
    }
}

async fn check_appstract(
    ctx: &JobContext<'_>,
    org: Uuid,
    due: &Due,
    budget: Duration,
) -> Result<(), sqlx::Error> {
    let Some(message) = due.provider_message_id.as_deref() else {
        return Ok(());
    };
    let Some(record) = appstract_record(ctx, org, message, budget).await else {
        return Ok(());
    };
    let Some((status, delivered_via)) = appstract_status(&record.status) else {
        return Ok(());
    };
    let error_code = matches!(
        status,
        NotificationStatus::Undelivered | NotificationStatus::Failed | NotificationStatus::Expired
    )
    .then(|| webhooks::appstract_error_code(record.error_code.as_deref()));
    let cost = record.cost.as_ref().and_then(|cost| {
        let minor = appstract_sms::parse_cost_minor(&cost.amount)?;
        let currency = cost.currency.as_str();
        let well_formed =
            currency.len() == 3 && currency.bytes().all(|byte| byte.is_ascii_uppercase());
        well_formed.then_some((minor, currency.to_owned()))
    });
    let transition = Transition {
        org_id: org,
        attempt_id: due.id,
        log_id: due.log_id,
        source: "reconcile",
        status,
        provider_event_id: None,
        error_code: error_code.as_deref(),
        delivered_via,
        at: ctx.started_at,
        segments: record.segments.and_then(|value| i16::try_from(value).ok()),
        refunded: None,
        cost: cost
            .as_ref()
            .map(|(minor, currency)| (*minor, currency.as_str())),
    };
    let mut tx = ctx.pool.begin().await?;
    status_repo::transition(&mut tx, &transition)
        .await
        .map_err(|error| {
            tracing::warn!(error = %error, "a reconcile answer was not recorded");
            error
        })?;
    tx.commit().await
}

async fn check_onesignal(
    ctx: &JobContext<'_>,
    org: Uuid,
    due: &Due,
    budget: Duration,
) -> Result<(), sqlx::Error> {
    let Some(message) = due.provider_message_id.as_deref() else {
        return Ok(());
    };
    let Some(report) = onesignal_report(ctx, org, message, budget).await else {
        return Ok(());
    };
    // Counts are whole numbers; RCS wins over SMS when both are present (`providers.md` §11.4).
    let Some(sms) = report.sms else {
        return Ok(());
    };
    let via = if sms.rcs_delivered >= 1 {
        "rcs"
    } else if sms.sms_delivered >= 1 {
        "sms"
    } else {
        return Ok(());
    };
    let mut tx = ctx.pool.begin().await?;
    if due.final_before {
        // A delivered SMS with no channel yet: learn it, once (`data-model.md` §12.3).
        status_repo::learn_channel(&mut tx, org, due.id, due.log_id, via, ctx.started_at).await?;
    } else {
        let transition = Transition {
            org_id: org,
            attempt_id: due.id,
            log_id: due.log_id,
            source: "reconcile",
            status: NotificationStatus::Delivered,
            provider_event_id: None,
            error_code: None,
            delivered_via: Some(via),
            at: ctx.started_at,
            segments: None,
            refunded: None,
            cost: None,
        };
        status_repo::transition(&mut tx, &transition).await?;
    }
    tx.commit().await
}

async fn expire(ctx: &JobContext<'_>, org: Uuid, due: &Due) -> Result<(), sqlx::Error> {
    let mut tx = ctx.pool.begin().await?;
    status_repo::expire_if_pending(&mut tx, org, due.id, due.log_id, ctx.started_at).await?;
    tx.commit().await
}

async fn appstract_record(
    ctx: &JobContext<'_>,
    org: Uuid,
    message: &str,
    budget: Duration,
) -> Option<MessageRecord> {
    let Ok(Resolved::Live(live)) = ctx
        .state
        .providers
        .resolve(ctx.pool, org, Provider::AppstractSms)
        .await
    else {
        return None;
    };
    let key = live.api_key()?;
    let client =
        AppstractSmsClient::with_base_url(key, &ctx.state.provider_endpoints.appstract_sms).ok()?;
    timeout(budget, client.get_message(message))
        .await
        .ok()?
        .ok()
}

async fn onesignal_report(
    ctx: &JobContext<'_>,
    org: Uuid,
    message: &str,
    budget: Duration,
) -> Option<MessageReport> {
    let Ok(Resolved::Live(live)) = ctx
        .state
        .providers
        .resolve(ctx.pool, org, Provider::Onesignal)
        .await
    else {
        return None;
    };
    let key = live.api_key()?;
    let app_id = live.config_str("appId")?;
    let client =
        OneSignalClient::with_base_url(key, &ctx.state.provider_endpoints.onesignal).ok()?;
    timeout(budget, client.view_message(app_id, message))
        .await
        .ok()?
        .ok()
}

fn appstract_status(status: &str) -> Option<(NotificationStatus, Option<&'static str>)> {
    match status {
        "queued" => Some((NotificationStatus::Queued, None)),
        "sent" => Some((NotificationStatus::Sent, None)),
        "delivered" => Some((NotificationStatus::Delivered, Some("sms"))),
        "undelivered" => Some((NotificationStatus::Undelivered, None)),
        "failed" => Some((NotificationStatus::Failed, None)),
        "expired" => Some((NotificationStatus::Expired, None)),
        _ => None,
    }
}

async fn purge(ctx: JobContext<'_>) -> Result<u32, JobError> {
    let Some(org) = orgs::service::storefront_org_id(ctx.pool)
        .await
        .map_err(|error| JobError::failed(format!("{PURGE_JOB}: {error}")))?
    else {
        return Ok(0);
    };
    let mut tx = ctx
        .pool
        .begin()
        .await
        .map_err(|error| JobError::failed(format!("{PURGE_JOB}: {error}")))?;
    let removed = purge_in(&mut tx, org, ctx.started_at)
        .await
        .map_err(|error| JobError::failed(format!("{PURGE_JOB}: {error}")))?;
    let total = removed.total();
    if total > 0 {
        // One audit row per run that deleted something (`data-model.md` §10.7).
        audit::write(
            &mut tx,
            org,
            None,
            audit::Change {
                action: "retention.purge",
                entity_type: "notifications",
                entity_id: None,
                before: None,
                after: Some(serde_json::json!({
                    "inApp": removed.in_app,
                    "pushSubscriptions": removed.push_subscriptions,
                    "providerEvents": removed.provider_events,
                })),
            },
        )
        .await
        .map_err(|error| JobError::failed(format!("{PURGE_JOB}: {error}")))?;
    }
    tx.commit()
        .await
        .map_err(|error| JobError::failed(format!("{PURGE_JOB}: {error}")))?;
    Ok(u32::try_from(total).unwrap_or(u32::MAX))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Removed {
    pub in_app: u64,
    pub push_subscriptions: u64,
    pub provider_events: u64,
}

impl Removed {
    #[must_use]
    pub fn total(self) -> u64 {
        self.in_app
            .saturating_add(self.push_subscriptions)
            .saturating_add(self.provider_events)
    }
}

async fn purge_in(
    conn: &mut PgConnection,
    org: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Removed> {
    Ok(Removed {
        in_app: repo::purge_inbox(conn, org, now, PURGE_BATCH).await?,
        push_subscriptions: repo::purge_revoked_push(conn, org, now, PURGE_BATCH).await?,
        provider_events: repo::purge_provider_events(conn, now, PURGE_BATCH).await?,
    })
}
