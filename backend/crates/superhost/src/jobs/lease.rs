use sqlx::PgPool;

use super::JobStatus;
use crate::error::AppError;

pub const MAX_ERROR_CHARS: usize = 300;

pub async fn acquire(pool: &PgPool, job: &str) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO app.job_leases (job) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(job)
        .execute(&mut *tx)
        .await?;
    let held = sqlx::query_scalar::<_, String>(
        "UPDATE app.job_leases
            SET leased_until = now() + interval '60 seconds',
                last_started_at = now()
          WHERE job = $1
            AND (leased_until IS NULL OR leased_until < now())
          RETURNING job",
    )
    .bind(job)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(held.is_some())
}

pub async fn daily_due(pool: &PgPool, job: &str) -> Result<bool, AppError> {
    let due = sqlx::query_scalar::<_, bool>(
        "SELECT last_finished_at IS NULL OR last_finished_at <= now() - interval '23 hours'
           FROM app.job_leases
          WHERE job = $1",
    )
    .bind(job)
    .fetch_optional(pool)
    .await?;
    // No row yet: the job has never run.
    Ok(due.unwrap_or(true))
}

pub async fn finish(
    pool: &PgPool,
    job: &str,
    status: JobStatus,
    processed: u32,
    error: Option<&str>,
) -> Result<(), AppError> {
    let Some(status) = status.stored() else {
        return Err(AppError::internal("a skipped job never holds a lease"));
    };
    sqlx::query(
        "UPDATE app.job_leases
            SET last_finished_at = now(),
                last_status = $2,
                last_processed = $3,
                last_error = $4,
                leased_until = NULL
          WHERE job = $1",
    )
    .bind(job)
    .bind(status)
    .bind(i32::try_from(processed).unwrap_or(i32::MAX))
    .bind(error.map(truncate))
    .execute(pool)
    .await?;
    Ok(())
}

// Trims operator detail to the schema's 300 characters (never a secret, never PII).
#[must_use]
pub fn truncate(detail: &str) -> String {
    detail.chars().take(MAX_ERROR_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_detail_is_capped_at_three_hundred_characters() {
        assert_eq!(truncate(""), "");
        assert_eq!(
            truncate(&"x".repeat(MAX_ERROR_CHARS)).len(),
            MAX_ERROR_CHARS
        );
        assert_eq!(
            truncate(&"x".repeat(MAX_ERROR_CHARS + 50)).len(),
            MAX_ERROR_CHARS
        );
        // Counting characters, as the schema does, never bytes.
        assert_eq!(
            truncate(&"é".repeat(MAX_ERROR_CHARS + 1)).chars().count(),
            MAX_ERROR_CHARS
        );
    }

    #[test]
    fn a_skipped_job_cannot_finish_a_lease_it_never_held() {
        assert_eq!(JobStatus::Skipped.stored(), None);
        assert_eq!(JobStatus::Ok.stored(), Some("ok"));
        assert_eq!(JobStatus::Partial.stored(), Some("partial"));
        assert_eq!(JobStatus::Error.stored(), Some("error"));
    }
}
