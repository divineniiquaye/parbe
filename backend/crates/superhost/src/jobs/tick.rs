use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::time::Instant;

use super::lease;
use super::{Cadence, Job, JobContext, JobStatus};
use crate::error::AppError;
use crate::state::AppState;

pub const BUDGET: Duration = Duration::from_secs(10);
pub const MIN_START: Duration = Duration::from_secs(3);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TickReport {
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub started_at: OffsetDateTime,
    pub budget_ms: u64,
    pub deadline_hit: bool,
    pub jobs: Vec<JobReport>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobReport {
    pub job: &'static str,
    pub status: JobStatus,
    pub processed: u32,
    pub duration_ms: u64,
    pub note: Option<&'static str>,
}

impl JobReport {
    fn skipped(job: &'static str, note: Option<&'static str>) -> Self {
        Self {
            job,
            status: JobStatus::Skipped,
            processed: 0,
            duration_ms: 0,
            note,
        }
    }

    fn failed(job: &'static str) -> Self {
        Self {
            job,
            status: JobStatus::Error,
            processed: 0,
            duration_ms: 0,
            note: None,
        }
    }
}

pub async fn run(
    state: &AppState,
    jobs: &[Arc<dyn Job>],
    budget: Duration,
) -> Result<TickReport, AppError> {
    let pool = state.pool()?;
    let started_at = OffsetDateTime::now_utc();
    let deadline = Instant::now() + budget;
    let context = JobContext {
        state,
        pool,
        started_at,
    };
    let mut reports = Vec::with_capacity(jobs.len());
    let mut deadline_hit = false;

    for job in jobs {
        let name = job.name();
        if deadline.saturating_duration_since(Instant::now()) < MIN_START {
            deadline_hit = true;
            reports.push(JobReport::skipped(name, None));
            continue;
        }
        if job.cadence() == Cadence::Daily && !due_daily(pool, name).await {
            reports.push(JobReport::skipped(name, None));
            continue;
        }
        match lease::acquire(pool, name).await {
            Ok(true) => {}
            Ok(false) => {
                reports.push(JobReport::skipped(name, Some("lease held")));
                continue;
            }
            Err(err) => {
                tracing::error!(job = name, error = %err, "the tick could not take the job lease");
                reports.push(JobReport::failed(name));
                continue;
            }
        }
        let started = Instant::now();
        let outcome = tokio::time::timeout_at(deadline, job.run(context, deadline)).await;
        let duration_ms = millis(started.elapsed());
        let (status, processed, error) = match outcome {
            Ok(Ok(processed)) => (JobStatus::Ok, processed, None),
            Ok(Err(err)) => {
                tracing::warn!(job = name, processed = err.processed, detail = %err.detail, "the job failed");
                let status = if err.partial {
                    JobStatus::Partial
                } else {
                    JobStatus::Error
                };
                (status, err.processed, Some(err.detail))
            }
            Err(_elapsed) => {
                // Jobs bound their own calls, so this is the backstop that keeps the request inside
                // its 15 s timeout. The detail carries no row data.
                deadline_hit = true;
                tracing::warn!(job = name, "the job did not finish inside the tick budget");
                (
                    JobStatus::Error,
                    0,
                    Some("job did not finish inside the tick budget".to_owned()),
                )
            }
        };
        if let Err(err) = lease::finish(pool, name, status, processed, error.as_deref()).await {
            tracing::error!(job = name, error = %err, "the tick could not record the job's finish");
        }
        tracing::info!(
            job = name,
            status = status.stored().unwrap_or("skipped"),
            processed,
            duration_ms,
            "job finished"
        );
        reports.push(JobReport {
            job: name,
            status,
            processed,
            duration_ms,
            note: None,
        });
    }

    Ok(TickReport {
        started_at,
        budget_ms: millis(budget),
        deadline_hit,
        jobs: reports,
    })
}

async fn due_daily(pool: &PgPool, job: &str) -> bool {
    match lease::daily_due(pool, job).await {
        Ok(due) => due,
        Err(err) => {
            tracing::error!(job, error = %err, "the tick could not read the last daily run; the job waits");
            false
        }
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
