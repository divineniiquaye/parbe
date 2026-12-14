use serde_json::json;
use tokio::time::Instant;

use super::repo;
use crate::audit::{self, Change};
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub const JOB_NAME: &str = "guests.purge";

pub struct PurgeJob;

impl Job for PurgeJob {
    fn name(&self) -> &'static str {
        JOB_NAME
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(|error| JobError::failed(format!("guests.purge: {error}")))?
            else {
                // No storefront yet: there is nothing to purge and no org to audit against.
                return Ok(0);
            };
            let mut tx = ctx
                .pool
                .begin()
                .await
                .map_err(|error| JobError::failed(format!("guests.purge: {error}")))?;
            let deleted = repo::purge_lifted(&mut *tx, org_id)
                .await
                .map_err(|error| JobError::failed(format!("guests.purge: {error}")))?;
            audit::write(
                &mut tx,
                org_id,
                None,
                Change {
                    action: "retention.purge",
                    entity_type: "guest_restriction",
                    entity_id: None,
                    before: None,
                    after: Some(json!({ "deleted": deleted })),
                },
            )
            .await
            .map_err(|error| JobError::failed(format!("guests.purge: {error}")))?;
            tx.commit()
                .await
                .map_err(|error| JobError::failed(format!("guests.purge: {error}")))?;
            Ok(u32::try_from(deleted).unwrap_or(u32::MAX))
        })
    }
}
