use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost_connectors::paystack::{
    Environment, PaystackClient, PaystackError, RefundRecord, RefundStatus, TransactionStatus,
    parse_minor_units, parse_provider_id, verify_webhook_signature,
};
use superhost_domain::ApiError;
use superhost_domain::dates::format_instant;
use uuid::Uuid;

use super::dto::{
    PaymentAttemptView, PaymentReceived, PaymentStart, PaymentVerifyInput, RefundView,
    ReservationPayments, WebhookAck,
};
use super::error;
use super::repo::{self, AttemptRow, NewAttempt, NewRefund};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{MemberRole, PaymentStatus, Provider, ReservationStatus};
use crate::error::AppError;
use crate::features::experiences::service as experiences;
use crate::features::guests::{
    RestrictionKind, error as guest_error, service as guests, service::ContactMatch,
};
use crate::features::integrations::{ProviderEndpoints, ProviderRegistry, Resolved};
use crate::features::notifications::events::{self, Event, Vars};
use crate::features::notifications::fanout::{self, Emit, Recipients};
use crate::features::notifications::service::Context;
use crate::features::orgs;

const REFERENCE_PREFIX: &str = "PAY";
const MAX_REFUND_PAGES: u32 = 10;
const PAYMENT_READERS: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];

pub(crate) struct Paystack {
    client: PaystackClient,
    key: String,
    mode: &'static str,
}

pub(crate) async fn resolve_client(
    registry: &ProviderRegistry,
    endpoints: &ProviderEndpoints,
    db: &PgPool,
    org_id: Uuid,
) -> Option<Paystack> {
    let resolved = registry
        .resolve(db, org_id, Provider::Paystack)
        .await
        .ok()?;
    let Resolved::Live(live) = resolved else {
        return None;
    };
    let key = live.api_key()?.to_owned();
    let mode = live.paystack_mode();
    let environment = if mode == "live" {
        Environment::Live
    } else {
        Environment::Test
    };
    let client = PaystackClient::with_base_url(environment, &key, &endpoints.paystack).ok()?;
    Some(Paystack { client, key, mode })
}

async fn resolve(
    registry: &ProviderRegistry,
    endpoints: &ProviderEndpoints,
    db: &PgPool,
    org_id: Uuid,
) -> Result<Paystack, AppError> {
    resolve_client(registry, endpoints, db, org_id)
        .await
        .ok_or_else(error::provider_not_configured)
}

pub(crate) fn paystack_client(paystack: &Paystack) -> &PaystackClient {
    &paystack.client
}

pub async fn start(
    db: &PgPool,
    registry: &ProviderRegistry,
    endpoints: &ProviderEndpoints,
    web_url: Option<&str>,
    guest: &crate::auth::GuestUser,
    booking_ref: &str,
) -> Result<PaymentStart, AppError> {
    let org = storefront(db).await?;
    let booking = repo::booking_for_guest(db, org, booking_ref, guest.user_id)
        .await?
        .ok_or_else(ApiError::not_found)?;

    if booking.payment_status == PaymentStatus::Paid {
        return Err(error::already_paid());
    }
    if booking.status != ReservationStatus::Confirmed
        || booking.payment_status != PaymentStatus::AwaitingPayment
    {
        return Err(error::not_due());
    }
    // A ban blocks paying an existing booking; a suspension does not (`data-model.md` §10.3). The
    // caller's contacts and the booking's email are checked, so a new account cannot pay for a
    // banned person under a fresh address.
    let contacts = [
        ContactMatch {
            user_id: Some(guest.user_id),
            email: Some(guest.email.as_str()),
            phone: guest.phone.as_deref(),
        },
        ContactMatch {
            user_id: None,
            email: booking.guest_email.as_deref(),
            phone: booking.guest_phone.as_deref(),
        },
    ];
    let restrictions = guests::active_restriction_kinds(db, org, &contacts).await?;
    if restrictions
        .iter()
        .flatten()
        .any(|kind| *kind == RestrictionKind::Banned)
    {
        return Err(guest_error::payment_restricted());
    }
    // A dynamic add-on still waiting for its price blocks the checkout (`api.md` §31.5): the guest
    // must not pay an amount that a quote will change. This runs before the provider is resolved and
    // before any attempt row is written, so nothing stale is left behind.
    if experiences::pending_experiences(db, org, booking.id).await? {
        return Err(error::experiences_pending());
    }
    let amount_minor = booking.total_minor.unwrap_or(0);
    let currency = booking.currency.clone().unwrap_or_default();
    if amount_minor <= 0 || currency.len() != 3 {
        return Err(error::not_due());
    }
    let email = booking
        .guest_email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty())
        .ok_or_else(error::email_required)?;
    let paystack = resolve(registry, endpoints, db, org).await?;
    if let Some(attempt) = repo::current_attempt(db, org, booking.id, paystack.mode).await?
        && let Some(url) = attempt.authorization_url
    {
        return Ok(PaymentStart {
            authorization_url: url,
            reference: attempt.reference,
        });
    }
    let reference = new_reference(&booking.booking_ref);
    let base = web_url
        .map(|url| url.trim_end_matches('/'))
        .unwrap_or("http://localhost:3000");
    let callback = format!("{base}/bookings/{booking_ref}/payment");
    let initialized = paystack
        .client
        .initialize(&reference, amount_minor, &currency, email, Some(&callback))
        .await
        .map_err(paystack_error)?;

    let mut tx = db.begin().await?;
    repo::insert_attempt(
        &mut *tx,
        &NewAttempt {
            org_id: org,
            reservation_id: booking.id,
            reference: &initialized.reference,
            amount_minor,
            currency: &currency,
            authorization_url: &initialized.authorization_url,
            access_code: &initialized.access_code,
            mode: paystack.mode,
        },
    )
    .await?;
    audit::write(
        &mut tx,
        org,
        Some(guest.user_id),
        Change {
            action: "payment.initialized",
            entity_type: "payment",
            entity_id: Some(booking.id),
            before: None,
            after: Some(json!({
                "reference": initialized.reference,
                "amountMinor": amount_minor,
                "currency": currency,
            })),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(PaymentStart {
        authorization_url: initialized.authorization_url,
        reference: initialized.reference,
    })
}

pub async fn verify(
    ctx: &Context<'_>,
    guest: &crate::auth::GuestUser,
    booking_ref: &str,
    input: PaymentVerifyInput,
) -> Result<PaymentReceived, AppError> {
    let (db, registry, endpoints) = (ctx.db, ctx.registry, ctx.endpoints);
    let org = storefront(db).await?;
    let booking = repo::booking_for_guest(db, org, booking_ref, guest.user_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let attempt = repo::attempt_by_reference(db, org, &input.reference)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if attempt.reservation_id != booking.id {
        return Err(error::payment_mismatch());
    }
    if booking.payment_status == PaymentStatus::Paid {
        return Ok(PaymentReceived {
            paid: true,
            booking_ref: booking.booking_ref,
            reference: input.reference,
        });
    }
    if booking.payment_status != PaymentStatus::AwaitingPayment {
        return Err(error::not_due());
    }
    let paystack = resolve(registry, endpoints, db, org).await?;
    if attempt.mode != paystack.mode {
        return Err(error::payment_mismatch());
    }

    let verified = paystack
        .client
        .verify(&input.reference)
        .await
        .map_err(paystack_error)?;
    match verified.status {
        TransactionStatus::Success => {}
        TransactionStatus::Failed => {
            repo::mark_attempt_failed(db, org, &input.reference).await?;
            return Err(error::payment_failed());
        }
        TransactionStatus::Abandoned => {
            // The payer left the checkout. The attempt is final, but a later success (webhook or a
            // retried callback) still settles it (`data-model.md` §10.6 rule 1).
            repo::mark_attempt_abandoned(db, org, &input.reference).await?;
            return Err(error::payment_failed());
        }
        TransactionStatus::Pending => return Err(error::payment_pending()),
    }
    if verified.amount_minor != attempt.amount_minor || verified.currency != attempt.currency {
        return Err(error::payment_mismatch());
    }
    settle(
        ctx,
        org,
        Some(guest.user_id),
        booking.id,
        &input.reference,
        &verified,
    )
    .await?;
    Ok(PaymentReceived {
        paid: true,
        booking_ref: booking.booking_ref,
        reference: input.reference,
    })
}

pub async fn reservation_payments(
    db: &PgPool,
    actor: &Actor,
    reservation_id: Uuid,
) -> Result<ReservationPayments, AppError> {
    require_role(actor, PAYMENT_READERS)?;
    let summary = repo::reservation_payment_row(db, actor.org_id, reservation_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let attempts = repo::list_attempts(db, actor.org_id, reservation_id).await?;
    let refunds = repo::list_refunds(db, actor.org_id, reservation_id).await?;
    let refunded_minor = repo::processed_refund_total(db, actor.org_id, reservation_id).await?;
    Ok(ReservationPayments {
        attempts: attempts
            .into_iter()
            .map(|row| PaymentAttemptView {
                reference: row.reference,
                amount_minor: row.amount_minor,
                currency: row.currency,
                mode: row.mode,
                status: row.status,
                created_at: row.created_at,
                paid_at: row.paid_at,
            })
            .collect(),
        refunds: refunds
            .into_iter()
            .map(|row| RefundView {
                id: row.id,
                amount_minor: row.amount_minor,
                currency: row.currency,
                status: row.status,
                created_at: row.created_at,
                processed_at: row.processed_at,
            })
            .collect(),
        paid_minor: summary.payment_amount_minor,
        refunded_minor,
        currency: summary.payment_currency.or(summary.currency),
    })
}

#[derive(Debug, Deserialize)]
struct WebhookEnvelope {
    event: String,
    #[serde(default)]
    data: Value,
}

#[derive(Debug, Deserialize)]
struct ChargeData {
    id: i64,
    reference: String,
    amount: i64,
    currency: String,
    status: String,
}

#[derive(Debug, Default)]
struct RefundEvent {
    refund_id: Option<i64>,
    transaction_reference: Option<String>,
    amount_minor: Option<i64>,
}

fn parse_refund_event(data: &Value) -> RefundEvent {
    let transaction_reference = first_text(&[
        data.get("transaction_reference"),
        data.pointer("/transaction/reference"),
        data.get("reference"),
    ]);
    RefundEvent {
        refund_id: data.get("id").and_then(parse_provider_id),
        transaction_reference,
        amount_minor: data.get("amount").and_then(parse_minor_units),
    }
}

fn first_text(values: &[Option<&Value>]) -> Option<String> {
    values.iter().flatten().find_map(|value| {
        value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    })
}

fn refund_event_id(event: &str, data: &RefundEvent) -> String {
    match data.refund_id {
        Some(id) => format!("refund:{event}:{id}"),
        None => format!(
            "refund:{event}:{}:{}",
            data.transaction_reference.as_deref().unwrap_or_default(),
            data.amount_minor.unwrap_or(0)
        ),
    }
}

fn generic_event_id(event: &str, data: &Value) -> String {
    let id = data.get("id").and_then(parse_provider_id);
    let reference = first_text(&[data.get("reference")]);
    match (id, reference) {
        (Some(id), _) => format!("{event}:{id}"),
        (None, Some(reference)) => format!("{event}:{reference}"),
        (None, None) => format!("{event}:unknown"),
    }
}

pub async fn webhook(
    ctx: &Context<'_>,
    raw_body: &[u8],
    signature: Option<&str>,
) -> Result<WebhookAck, AppError> {
    let (db, registry, endpoints) = (ctx.db, ctx.registry, ctx.endpoints);
    let org = storefront(db).await?;
    let paystack = resolve(registry, endpoints, db, org).await?;
    let Some(signature) = signature else {
        return Err(error::webhook_unauthorised());
    };
    if !verify_webhook_signature(paystack.key.as_bytes(), raw_body, signature) {
        return Err(error::webhook_unauthorised());
    }
    let payload: Value = serde_json::from_slice(raw_body)
        .map_err(|_| ApiError::validation("the webhook body is not JSON"))?;
    let envelope: WebhookEnvelope = serde_json::from_value(payload.clone())
        .map_err(|_| ApiError::validation("the webhook body is not understood"))?;

    if envelope.event == "charge.success" {
        return charge_success(ctx, org, &paystack, &envelope).await;
    }
    if envelope.event.starts_with("refund.") {
        return refund_event(db, org, &paystack, &envelope).await;
    }
    // Any other event is stored once as ignored and acknowledged (`api.md` §29).
    let event_id = generic_event_id(&envelope.event, &envelope.data);
    if repo::claim_event(
        db,
        &event_id,
        first_text(&[envelope.data.get("reference")]).as_deref(),
        &stored_payload(&envelope.event, &envelope.data),
    )
    .await?
    {
        repo::mark_event(db, &event_id, "ignored").await?;
    }
    Ok(WebhookAck { received: true })
}

async fn charge_success(
    ctx: &Context<'_>,
    org: Uuid,
    paystack: &Paystack,
    envelope: &WebhookEnvelope,
) -> Result<WebhookAck, AppError> {
    let db = ctx.db;
    let data: ChargeData = serde_json::from_value(envelope.data.clone())
        .map_err(|_| ApiError::validation("the webhook body is not understood"))?;
    let event_id = format!("{}:{}", envelope.event, data.id);
    if !repo::claim_event(
        db,
        &event_id,
        Some(&data.reference),
        &stored_payload(&envelope.event, &envelope.data),
    )
    .await?
    {
        return Ok(WebhookAck { received: true });
    }
    if data.status != "success" {
        repo::mark_event(db, &event_id, "ignored").await?;
        return Ok(WebhookAck { received: true });
    }
    let attempt = match repo::attempt_by_reference(db, org, &data.reference).await? {
        Some(attempt) if attempt.mode == paystack.mode => attempt,
        _ => {
            repo::mark_event(db, &event_id, "ignored").await?;
            return Ok(WebhookAck { received: true });
        }
    };
    let verified = match paystack.client.verify(&data.reference).await {
        Ok(verified) => verified,
        Err(err) => {
            tracing::warn!(error = %err, "Paystack refused a payment verification");
            repo::mark_event(db, &event_id, "failed").await?;
            return Err(error::provider_refused());
        }
    };
    if verified.status != TransactionStatus::Success
        || verified.amount_minor != data.amount
        || verified.currency != data.currency
        || verified.amount_minor != attempt.amount_minor
        || verified.currency != attempt.currency
    {
        repo::mark_event(db, &event_id, "failed").await?;
        return Err(error::payment_mismatch());
    }
    settle(
        ctx,
        org,
        None,
        attempt.reservation_id,
        &data.reference,
        &verified,
    )
    .await?;
    repo::mark_event(db, &event_id, "processed").await?;
    Ok(WebhookAck { received: true })
}

async fn refund_event(
    db: &PgPool,
    org: Uuid,
    paystack: &Paystack,
    envelope: &WebhookEnvelope,
) -> Result<WebhookAck, AppError> {
    let event = parse_refund_event(&envelope.data);
    let event_id = refund_event_id(&envelope.event, &event);
    if !repo::claim_event(
        db,
        &event_id,
        event.transaction_reference.as_deref(),
        &stored_payload(&envelope.event, &envelope.data),
    )
    .await?
    {
        return Ok(WebhookAck { received: true });
    }

    let Some(reference) = event.transaction_reference.as_deref() else {
        repo::mark_event(db, &event_id, "ignored").await?;
        return Ok(WebhookAck { received: true });
    };
    let Some(attempt) = repo::paid_attempt_by_reference(db, org, reference, paystack.mode).await?
    else {
        repo::mark_event(db, &event_id, "ignored").await?;
        return Ok(WebhookAck { received: true });
    };

    let mut stored = false;
    if let Some(refund_id) = event.refund_id {
        match paystack.client.fetch_refund(refund_id).await {
            Ok(record) if refund_matches(&record, &attempt) => {
                stored = record_refund(db, org, &attempt, &record).await?;
            }
            Ok(_) => {}
            Err(PaystackError::Rejected { status: 404, .. }) => {}
            Err(err) => return refund_lookup_failed(db, &event_id, err).await,
        }
    } else {
        let from = format_instant(attempt.created_at);
        for page in 1..=MAX_REFUND_PAGES {
            let records = match paystack.client.list_refunds_page(&from, page).await {
                Ok(records) => records,
                Err(err) => return refund_lookup_failed(db, &event_id, err).await,
            };
            if records.is_empty() {
                break;
            }
            for record in records {
                if refund_matches(&record, &attempt) {
                    stored |= record_refund(db, org, &attempt, &record).await?;
                }
            }
        }
    }

    let status = if stored { "processed" } else { "ignored" };
    repo::mark_event(db, &event_id, status).await?;
    Ok(WebhookAck { received: true })
}

async fn refund_lookup_failed(
    db: &PgPool,
    event_id: &str,
    err: PaystackError,
) -> Result<WebhookAck, AppError> {
    tracing::warn!(error = %err, "Paystack refused a refund lookup");
    repo::mark_event(db, event_id, "failed").await?;
    Err(error::provider_refused())
}

pub(crate) fn refund_matches(record: &RefundRecord, attempt: &AttemptRow) -> bool {
    record.transaction_reference.as_deref() == Some(attempt.reference.as_str())
        || match (record.transaction_id, attempt.provider_transaction_id) {
            (Some(found), Some(known)) => found == known,
            _ => false,
        }
}

fn refund_status(status: RefundStatus) -> &'static str {
    match status {
        RefundStatus::Processed => "processed",
        RefundStatus::Failed => "failed",
        RefundStatus::Pending => "pending",
    }
}

pub(crate) async fn record_refund(
    db: &PgPool,
    org: Uuid,
    attempt: &AttemptRow,
    record: &RefundRecord,
) -> Result<bool, AppError> {
    let status = refund_status(record.status);
    if record.amount_minor <= 0
        || record.currency.len() != 3
        || !record
            .currency
            .bytes()
            .all(|byte| byte.is_ascii_uppercase())
    {
        tracing::warn!(
            provider_refund_id = record.id,
            "Paystack reported a refund this system cannot record"
        );
        return Ok(false);
    }
    let mut tx = db.begin().await?;
    // Locks the reservation, so the `paid → refunded` transition is serialised with `settle`.
    let Some(_booking) = repo::booking_for_update(&mut *tx, org, attempt.reservation_id).await?
    else {
        return Ok(false);
    };

    let existing = repo::refund_by_provider_id(&mut *tx, org, record.id).await?;
    match existing {
        Some(existing) => {
            let status_changed = existing.status != status;
            let changed = status_changed
                || existing.amount_minor != record.amount_minor
                || existing.currency != record.currency.trim();
            if changed {
                repo::update_refund(
                    &mut *tx,
                    org,
                    existing.id,
                    record.amount_minor,
                    &record.currency,
                    status,
                )
                .await?;
            } else {
                repo::touch_refund_checked(&mut *tx, org, existing.id).await?;
            }
            if status_changed {
                audit::write(
                    &mut tx,
                    org,
                    None,
                    Change {
                        action: "refund.update",
                        entity_type: "refund",
                        entity_id: Some(existing.id),
                        before: Some(json!({ "status": existing.status })),
                        after: Some(json!({
                            "status": status,
                            "amountMinor": record.amount_minor,
                            "currency": record.currency,
                        })),
                    },
                )
                .await?;
            }
        }
        None => {
            let id = repo::insert_refund(
                &mut *tx,
                &NewRefund {
                    org_id: org,
                    reservation_id: attempt.reservation_id,
                    attempt_id: attempt.id,
                    provider_refund_id: record.id,
                    amount_minor: record.amount_minor,
                    currency: &record.currency,
                    status,
                },
            )
            .await?;
            audit::write(
                &mut tx,
                org,
                None,
                Change {
                    action: "refund.record",
                    entity_type: "refund",
                    entity_id: Some(id),
                    before: None,
                    after: Some(json!({
                        "providerRefundId": record.id,
                        "reservationId": attempt.reservation_id,
                        "attemptId": attempt.id,
                        "amountMinor": record.amount_minor,
                        "currency": record.currency,
                        "status": status,
                    })),
                },
            )
            .await?;
        }
    }

    if repo::mark_reservation_refunded(&mut *tx, org, attempt.reservation_id).await? {
        let refunded_minor =
            repo::processed_refund_total(&mut *tx, org, attempt.reservation_id).await?;
        audit::write(
            &mut tx,
            org,
            None,
            Change {
                action: "refund.update",
                entity_type: "reservation",
                entity_id: Some(attempt.reservation_id),
                before: Some(json!({ "paymentStatus": "paid" })),
                after: Some(json!({
                    "paymentStatus": "refunded",
                    "refundedMinor": refunded_minor,
                })),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

async fn settle(
    ctx: &Context<'_>,
    org: Uuid,
    actor: Option<Uuid>,
    reservation_id: Uuid,
    reference: &str,
    verified: &superhost_connectors::paystack::Verification,
) -> Result<(), AppError> {
    let db = ctx.db;
    let mut tx = db.begin().await?;
    let booking = repo::booking_for_update(&mut *tx, org, reservation_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if booking.payment_status == PaymentStatus::Paid {
        repo::mark_attempt_paid(&mut *tx, org, reference, verified.provider_id).await?;
        tx.commit().await?;
        return Ok(());
    }
    if booking.payment_status != PaymentStatus::AwaitingPayment {
        return Err(error::not_due());
    }
    if !repo::mark_reservation_paid(
        &mut *tx,
        org,
        reservation_id,
        reference,
        verified.amount_minor,
        &verified.currency,
    )
    .await?
    {
        return Err(error::not_due());
    }
    repo::mark_attempt_paid(&mut *tx, org, reference, verified.provider_id).await?;
    audit::write(
        &mut tx,
        org,
        actor,
        Change {
            action: "payment.paid",
            entity_type: "payment",
            entity_id: Some(reservation_id),
            before: Some(json!({ "paymentStatus": "awaiting_payment" })),
            after: Some(json!({
                "paymentStatus": "paid",
                "reference": reference,
                "amountMinor": verified.amount_minor,
                "currency": verified.currency,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    notify_paid(ctx, org, reservation_id, verified).await;
    Ok(())
}

async fn notify_paid(
    ctx: &Context<'_>,
    org: Uuid,
    reservation_id: Uuid,
    verified: &superhost_connectors::paystack::Verification,
) {
    let facts = match fanout::reservation_facts(ctx.db, org, reservation_id).await {
        Ok(Some(facts)) => facts,
        Ok(None) => return,
        Err(err) => {
            tracing::error!(error = %err, "the reservation of a settled payment could not be read");
            return;
        }
    };
    let vars = Vars {
        reference: facts.reference.clone(),
        reservation_id: reservation_id.to_string(),
        property_name: facts.property_name.clone(),
        amount: events::money(verified.amount_minor, &verified.currency),
        ..Vars::default()
    };
    if let Some(guest) = facts.guest_user_id {
        let emit = Emit {
            org_id: org,
            event: Event::PaymentReceived,
            entity: reservation_id,
            reservation_id: Some(reservation_id),
            vars: vars.clone(),
        };
        fanout::emit(ctx, Recipients::Guest(guest), &emit).await;
    }
    let staff = Emit {
        org_id: org,
        event: Event::StaffPaymentReceived,
        entity: reservation_id,
        reservation_id: Some(reservation_id),
        vars,
    };
    fanout::emit(ctx, Recipients::Staff, &staff).await;
}

pub(crate) async fn storefront(db: &PgPool) -> Result<Uuid, AppError> {
    orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(error::provider_not_configured)
}

fn new_reference(booking_ref: &str) -> String {
    let random = Uuid::new_v4().simple().to_string();
    format!("{REFERENCE_PREFIX}-{booking_ref}-{}", &random[..12]).to_uppercase()
}

fn paystack_error(error: PaystackError) -> AppError {
    tracing::warn!(error = %error, "Paystack refused a payment request");
    match error {
        PaystackError::Invalid(_) => error::payment_mismatch(),
        _ => error::provider_refused(),
    }
}

fn stored_payload(event: &str, data: &Value) -> Value {
    const CHARGE_KEYS: [&str; 8] = [
        "id",
        "reference",
        "amount",
        "currency",
        "status",
        "paid_at",
        "channel",
        "fees",
    ];
    const REFUND_KEYS: [&str; 5] = [
        "id",
        "status",
        "amount",
        "currency",
        "transaction_reference",
    ];
    let kept: &[&str] = if event.starts_with("refund.") {
        &REFUND_KEYS
    } else {
        &CHARGE_KEYS
    };
    let mut stored = serde_json::Map::new();
    stored.insert("event".to_owned(), Value::String(event.to_owned()));
    if let Some(fields) = data.as_object() {
        let allowed: serde_json::Map<String, Value> = fields
            .iter()
            .filter(|(key, _)| kept.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        stored.insert("data".to_owned(), Value::Object(allowed));
    }
    Value::Object(stored)
}
