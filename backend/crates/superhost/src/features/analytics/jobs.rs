use tokio::time::Instant;

use super::repo;
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub struct PurgeJob;

impl Job for PurgeJob {
    fn name(&self) -> &'static str {
        "analytics.purge"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            // Analytics is storefront-only (`data-model.md` §10.9); without a storefront there is
            // nothing to purge and no org to audit against.
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|err| {
                    tracing::error!(error = %err, "analytics purge could not read the storefront");
                    JobError::failed("could not read the storefront")
                })?
            else {
                return Ok(0);
            };
            let (events, salts) = repo::purge(ctx.pool, org_id).await.map_err(|err| {
                tracing::error!(error = %err, "analytics purge failed");
                JobError::failed("could not purge analytics")
            })?;
            let processed = events.saturating_add(salts);
            Ok(u32::try_from(processed).unwrap_or(u32::MAX))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_has_the_contract_name_and_runs_daily() {
        assert_eq!(PurgeJob.name(), "analytics.purge");
        assert_eq!(PurgeJob.cadence(), Cadence::Daily);
    }
}
