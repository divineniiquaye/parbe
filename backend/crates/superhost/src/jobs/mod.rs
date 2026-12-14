pub mod lease;
pub mod registry;
pub mod tick;

use std::future::Future;
use std::pin::Pin;

use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cadence {
    EveryTick,
    Daily,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Ok,
    Skipped,
    Partial,
    Error,
}

impl JobStatus {
    #[must_use]
    pub fn stored(self) -> Option<&'static str> {
        match self {
            Self::Ok => Some("ok"),
            Self::Partial => Some("partial"),
            Self::Error => Some("error"),
            Self::Skipped => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct JobContext<'a> {
    pub state: &'a AppState,
    pub pool: &'a PgPool,
    pub started_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct JobError {
    pub processed: u32,
    pub partial: bool,
    // Operator detail for the logs and `job_leases.last_error` (truncated to 300 characters).
    // Never PII, never a secret.
    pub detail: String,
}

impl JobError {
    #[must_use]
    pub fn failed(detail: impl Into<String>) -> Self {
        Self {
            processed: 0,
            partial: false,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn partial(processed: u32, detail: impl Into<String>) -> Self {
        Self {
            processed,
            partial: true,
            detail: detail.into(),
        }
    }
}

pub type JobFuture<'a> = Pin<Box<dyn Future<Output = Result<u32, JobError>> + Send + 'a>>;

pub trait Job: Send + Sync {
    fn name(&self) -> &'static str;
    fn cadence(&self) -> Cadence;
    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a>;
}
