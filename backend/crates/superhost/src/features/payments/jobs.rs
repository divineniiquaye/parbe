use std::time::Duration;

use serde_json::json;
use tokio::time::Instant;

use super::service;
use crate::audit::{self, Change};
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub const ABANDON_JOB: &str = "payments.abandon";
pub const RECONCILE_JOB: &str = "payments.refund_reconcile";
pub const RECONCILE_BATCH: i64 = 10;

pub struct AbandonJob;

impl Job for AbandonJob {
    fn name(&self) -> &'static str {
        ABANDON_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| JobError::failed(format!("{ABANDON_JOB}: {error}")))?
            else {
                return Ok(0);
            };
            let mut tx = ctx
                .pool
                .begin()
                .await
                .map_err(|error| JobError::failed(format!("{ABANDON_JOB}: {error}")))?;
            let abandoned = super::repo::abandon_stale_attempts(&mut *tx, org_id)
                .await
                .map_err(|error| JobError::failed(format!("{ABANDON_JOB}: {error}")))?;
            let count = u32::try_from(abandoned.len()).unwrap_or(u32::MAX);
            audit::write(
                &mut tx,
                org_id,
                None,
                Change {
                    action: "payment_attempt.abandon",
                    entity_type: "payment_attempt",
                    entity_id: None,
                    before: None,
                    after: Some(json!({ "count": count })),
                },
            )
            .await
            .map_err(|error| JobError::failed(format!("{ABANDON_JOB}: {error}")))?;
            tx.commit()
                .await
                .map_err(|error| JobError::failed(format!("{ABANDON_JOB}: {error}")))?;
            Ok(count)
        })
    }
}

pub struct RefundReconcileJob;

impl Job for RefundReconcileJob {
    fn name(&self) -> &'static str {
        RECONCILE_JOB
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?
            else {
                return Ok(0);
            };
            let Some(paystack) = service::resolve_client(
                &ctx.state.providers,
                &ctx.state.provider_endpoints,
                ctx.pool,
                org_id,
            )
            .await
            else {
                // Not configured (or only the log sender): nothing changes and the run is ok with 0.
                return Ok(0);
            };
            let rows = super::repo::due_pending_refunds(ctx.pool, org_id, RECONCILE_BATCH)
                .await
                .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
            let mut checked: u32 = 0;
            for row in rows {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining < Duration::from_millis(200) {
                    break;
                }
                let Some(attempt) = super::repo::attempt_by_id(ctx.pool, org_id, row.attempt_id)
                    .await
                    .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?
                else {
                    // The attempt vanished (reservation deleted); the refund cascades with it.
                    continue;
                };
                let lookup = tokio::time::timeout(
                    remaining,
                    service::paystack_client(&paystack).fetch_refund(row.provider_refund_id),
                )
                .await;
                let outcome = match lookup {
                    Ok(Ok(record)) if service::refund_matches(&record, &attempt) => {
                        service::record_refund(ctx.pool, org_id, &attempt, &record).await
                    }
                    Ok(Ok(_)) => {
                        tracing::warn!(refund_id = %row.id, "a refund lookup did not match its payment attempt");
                        Ok(false)
                    }
                    Ok(Err(_)) => {
                        tracing::warn!(refund_id = %row.id, "a refund re-check failed");
                        Ok(false)
                    }
                    Err(_) => {
                        tracing::warn!(refund_id = %row.id, "a refund re-check ran out of the tick budget");
                        break;
                    }
                };
                if let Err(error) = outcome {
                    tracing::warn!(refund_id = %row.id, error = %error, "a refund re-check could not be recorded");
                }
                // Every due row, matched or not, records that it was seen: only `last_checked_at`
                // moves on a mismatch or an error (`data-model.md` §10.6 rule 6).
                super::repo::touch_refund_checked(ctx.pool, org_id, row.id)
                    .await
                    .map_err(|error| JobError::failed(format!("{RECONCILE_JOB}: {error}")))?;
                checked = checked.saturating_add(1);
            }
            Ok(checked)
        })
    }
}
