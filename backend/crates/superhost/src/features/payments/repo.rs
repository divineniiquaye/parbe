use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{PaymentStatus, ReservationStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PaymentBooking {
    pub id: Uuid,
    pub booking_ref: String,
    pub status: ReservationStatus,
    pub payment_status: PaymentStatus,
    pub total_minor: Option<i64>,
    pub currency: Option<String>,
    pub guest_email: Option<String>,
    pub guest_phone: Option<String>,
    pub guest_name: String,
    pub guest_user_id: Option<Uuid>,
    pub check_in: Date,
    pub check_out: Date,
    pub payment_reference: Option<String>,
    pub paid_at: Option<OffsetDateTime>,
}

pub async fn booking_for_guest(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    booking_ref: &str,
    guest_user_id: Uuid,
) -> sqlx::Result<Option<PaymentBooking>> {
    sqlx::query_as(
        "SELECT id, booking_ref, status, payment_status, total_minor, currency,
                guest_email, guest_phone, guest_name, guest_user_id, check_in, check_out,
                payment_reference, paid_at
           FROM app.reservations
          WHERE org_id = $1 AND booking_ref = $2 AND guest_user_id = $3",
    )
    .bind(org_id)
    .bind(booking_ref)
    .bind(guest_user_id)
    .fetch_optional(ex)
    .await
}

pub async fn booking_for_update(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<PaymentBooking>> {
    sqlx::query_as(
        "SELECT id, booking_ref, status, payment_status, total_minor, currency,
                guest_email, guest_phone, guest_name, guest_user_id, check_in, check_out,
                payment_reference, paid_at
           FROM app.reservations
          WHERE org_id = $1 AND id = $2
            FOR UPDATE",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttemptRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub reference: String,
    pub mode: String,
    pub amount_minor: i64,
    pub currency: String,
    pub status: String,
    pub authorization_url: Option<String>,
    pub provider_transaction_id: Option<i64>,
    pub paid_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

pub async fn attempt_by_reference(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reference: &str,
) -> sqlx::Result<Option<AttemptRow>> {
    sqlx::query_as(
        "SELECT id, org_id, reservation_id, reference, mode, amount_minor, currency, status,
                authorization_url, provider_transaction_id, paid_at, created_at
           FROM app.payment_attempts
          WHERE org_id = $1 AND reference = $2",
    )
    .bind(org_id)
    .bind(reference)
    .fetch_optional(ex)
    .await
}

pub async fn paid_attempt_by_reference(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reference: &str,
    mode: &str,
) -> sqlx::Result<Option<AttemptRow>> {
    sqlx::query_as(
        "SELECT id, org_id, reservation_id, reference, mode, amount_minor, currency, status,
                authorization_url, provider_transaction_id, paid_at, created_at
           FROM app.payment_attempts
          WHERE org_id = $1 AND reference = $2 AND mode = $3 AND status = 'paid'",
    )
    .bind(org_id)
    .bind(reference)
    .bind(mode)
    .fetch_optional(ex)
    .await
}

pub async fn current_attempt(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
    mode: &str,
) -> sqlx::Result<Option<AttemptRow>> {
    sqlx::query_as(
        "SELECT id, org_id, reservation_id, reference, mode, amount_minor, currency, status,
                authorization_url, provider_transaction_id, paid_at, created_at
           FROM app.payment_attempts
          WHERE org_id = $1 AND reservation_id = $2 AND mode = $3 AND status = 'initialized'
            AND authorization_url IS NOT NULL
            AND created_at > now() - interval '30 minutes'
          ORDER BY created_at DESC
          LIMIT 1",
    )
    .bind(org_id)
    .bind(reservation_id)
    .bind(mode)
    .fetch_optional(ex)
    .await
}

pub struct NewAttempt<'a> {
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub reference: &'a str,
    pub mode: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub authorization_url: &'a str,
    pub access_code: &'a str,
}

pub async fn insert_attempt(ex: impl PgExecutor<'_>, input: &NewAttempt<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.payment_attempts
             (org_id, reservation_id, reference, mode, amount_minor, currency, authorization_url, access_code)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(input.org_id)
    .bind(input.reservation_id)
    .bind(input.reference)
    .bind(input.mode)
    .bind(input.amount_minor)
    .bind(input.currency)
    .bind(input.authorization_url)
    .bind(input.access_code)
    .fetch_one(ex)
    .await
}

pub async fn mark_attempt_paid(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reference: &str,
    provider_transaction_id: i64,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.payment_attempts
            SET status = 'paid', paid_at = now(), provider_transaction_id = $3
          WHERE org_id = $1 AND reference = $2 AND status <> 'paid'",
    )
    .bind(org_id)
    .bind(reference)
    .bind(provider_transaction_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn mark_attempt_failed(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reference: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.payment_attempts SET status = 'failed'
          WHERE org_id = $1 AND reference = $2 AND status = 'initialized'",
    )
    .bind(org_id)
    .bind(reference)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn mark_attempt_abandoned(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reference: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.payment_attempts SET status = 'abandoned'
          WHERE org_id = $1 AND reference = $2 AND status = 'initialized'",
    )
    .bind(org_id)
    .bind(reference)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn mark_reservation_paid(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
    reference: &str,
    amount_minor: i64,
    currency: &str,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET payment_status = 'paid', payment_reference = $3,
                payment_amount_minor = $4, payment_currency = $5, paid_at = now()
          WHERE org_id = $1 AND id = $2 AND payment_status = 'awaiting_payment'",
    )
    .bind(org_id)
    .bind(reservation_id)
    .bind(reference)
    .bind(amount_minor)
    .bind(currency)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn claim_event(
    ex: impl PgExecutor<'_>,
    provider_event_id: &str,
    reference: Option<&str>,
    payload: &serde_json::Value,
) -> sqlx::Result<bool> {
    let claimed: Option<i32> = sqlx::query_scalar(
        "INSERT INTO app.provider_events
             (provider, provider_event_id, provider_reference, payload, status)
         VALUES ('paystack', $1, $2, $3, 'received')
         ON CONFLICT (provider, provider_event_id) DO UPDATE
           SET status = 'received'
           WHERE app.provider_events.status NOT IN ('processed', 'ignored')
         RETURNING 1",
    )
    .bind(provider_event_id)
    .bind(reference)
    .bind(payload)
    .fetch_optional(ex)
    .await?;
    Ok(claimed.is_some())
}

pub async fn mark_event(
    ex: impl PgExecutor<'_>,
    provider_event_id: &str,
    status: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.provider_events
            SET status = $2,
                processed_at = CASE WHEN $2 IN ('processed', 'ignored') THEN now() ELSE processed_at END
          WHERE provider = 'paystack' AND provider_event_id = $1",
    )
    .bind(provider_event_id)
    .bind(status)
    .execute(ex)
    .await
    .map(|_| ())
}

// ---------------------------------------------------------------------------------------------
// Recorded refunds (`data-model.md` §10.6).
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefundRow {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub attempt_id: Uuid,
    pub provider_refund_id: i64,
    pub amount_minor: i64,
    pub currency: String,
    pub status: String,
    pub processed_at: Option<OffsetDateTime>,
    pub last_checked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

pub async fn refund_by_provider_id(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    provider_refund_id: i64,
) -> sqlx::Result<Option<RefundRow>> {
    sqlx::query_as(
        "SELECT id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
                status, processed_at, last_checked_at, created_at
           FROM app.payment_refunds
          WHERE org_id = $1 AND provider_refund_id = $2",
    )
    .bind(org_id)
    .bind(provider_refund_id)
    .fetch_optional(ex)
    .await
}

pub struct NewRefund<'a> {
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub attempt_id: Uuid,
    pub provider_refund_id: i64,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub status: &'a str,
}

pub async fn insert_refund(ex: impl PgExecutor<'_>, input: &NewRefund<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.payment_refunds
             (org_id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
              status, processed_at, last_checked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7,
                 CASE WHEN $7 = 'processed' THEN now() ELSE NULL END, now())
         RETURNING id",
    )
    .bind(input.org_id)
    .bind(input.reservation_id)
    .bind(input.attempt_id)
    .bind(input.provider_refund_id)
    .bind(input.amount_minor)
    .bind(input.currency)
    .bind(input.status)
    .fetch_one(ex)
    .await
}

pub async fn update_refund(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    amount_minor: i64,
    currency: &str,
    status: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.payment_refunds
            SET status = $3,
                amount_minor = $4,
                currency = $5,
                processed_at = CASE WHEN $3 = 'processed' THEN COALESCE(processed_at, now()) ELSE NULL END,
                last_checked_at = now()
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(status)
    .bind(amount_minor)
    .bind(currency)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn touch_refund_checked(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.payment_refunds SET last_checked_at = now()
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn processed_refund_total(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COALESCE(sum(amount_minor), 0)::bigint
           FROM app.payment_refunds
          WHERE org_id = $1 AND reservation_id = $2 AND status = 'processed'",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_one(ex)
    .await
}

pub async fn mark_reservation_refunded(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE app.reservations
            SET payment_status = 'refunded'
          WHERE org_id = $1 AND id = $2 AND payment_status = 'paid'
            AND payment_amount_minor IS NOT NULL
            AND payment_amount_minor = (
                SELECT COALESCE(sum(amount_minor), 0)
                  FROM app.payment_refunds
                 WHERE org_id = $1 AND reservation_id = $2 AND status = 'processed')",
    )
    .bind(org_id)
    .bind(reservation_id)
    .execute(ex)
    .await?;
    Ok(result.rows_affected() == 1)
}

// ---------------------------------------------------------------------------------------------
// The read-only staff view (`api.md` §29).
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReservationPaymentRow {
    pub payment_status: PaymentStatus,
    pub payment_amount_minor: Option<i64>,
    pub payment_currency: Option<String>,
    pub currency: Option<String>,
}

pub async fn reservation_payment_row(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Option<ReservationPaymentRow>> {
    sqlx::query_as(
        "SELECT payment_status, payment_amount_minor, payment_currency, currency
           FROM app.reservations
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttemptViewRow {
    pub reference: String,
    pub amount_minor: i64,
    pub currency: String,
    pub mode: String,
    pub status: String,
    pub created_at: OffsetDateTime,
    pub paid_at: Option<OffsetDateTime>,
}

pub async fn list_attempts(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Vec<AttemptViewRow>> {
    sqlx::query_as(
        "SELECT reference, amount_minor, currency, mode, status, created_at, paid_at
           FROM app.payment_attempts
          WHERE org_id = $1 AND reservation_id = $2
          ORDER BY created_at, id",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefundViewRow {
    pub id: Uuid,
    pub amount_minor: i64,
    pub currency: String,
    pub status: String,
    pub created_at: OffsetDateTime,
    pub processed_at: Option<OffsetDateTime>,
}

pub async fn list_refunds(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    reservation_id: Uuid,
) -> sqlx::Result<Vec<RefundViewRow>> {
    sqlx::query_as(
        "SELECT id, amount_minor, currency, status, created_at, processed_at
           FROM app.payment_refunds
          WHERE org_id = $1 AND reservation_id = $2
          ORDER BY created_at, id",
    )
    .bind(org_id)
    .bind(reservation_id)
    .fetch_all(ex)
    .await
}

// ---------------------------------------------------------------------------------------------
// Jobs (`data-model.md` §10.6, §10.7).
// ---------------------------------------------------------------------------------------------

pub async fn abandon_stale_attempts(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "UPDATE app.payment_attempts
            SET status = 'abandoned'
          WHERE org_id = $1 AND status = 'initialized'
            AND created_at < now() - interval '60 minutes'
          RETURNING id",
    )
    .bind(org_id)
    .fetch_all(ex)
    .await
}

pub async fn due_pending_refunds(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<RefundRow>> {
    sqlx::query_as(
        "SELECT id, reservation_id, attempt_id, provider_refund_id, amount_minor, currency,
                status, processed_at, last_checked_at, created_at
           FROM app.payment_refunds
          WHERE org_id = $1 AND status = 'pending'
            AND created_at < now() - interval '10 minutes'
            AND (last_checked_at IS NULL OR last_checked_at < now() - interval '30 minutes')
          ORDER BY created_at, id
          LIMIT $2",
    )
    .bind(org_id)
    .bind(limit)
    .fetch_all(ex)
    .await
}

pub async fn attempt_by_id(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<AttemptRow>> {
    sqlx::query_as(
        "SELECT id, org_id, reservation_id, reference, mode, amount_minor, currency, status,
                authorization_url, provider_transaction_id, paid_at, created_at
           FROM app.payment_attempts
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}
