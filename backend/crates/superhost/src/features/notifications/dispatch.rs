use sqlx::PgConnection;
use superhost_domain::{ApiError, FieldErrors};
use uuid::Uuid;

use super::attempts_repo::{self, Answer, NewAttempt};
use super::email::{self, EmailMessage, EmailSender};
use super::error;
use super::onesignal;
use super::otp;
use super::recipient::{mask_email, mask_phone};
use super::repo::{self, DispatchLog, Mirror};
use super::routing::{self, Blocked, Plan, Purpose, RouteKind, Surface};
use super::sent::{Class, SendError, SentMessage, SmsDetails, Via};
use super::service::Context;
use super::settings;
use super::sms::{self, SmsMessage, SmsSender};
use crate::enums::{NotificationChannel, NotificationStatus, Provider};
use crate::error::AppError;

const INTERNATIONAL_CODE_HOUR_CAP: i64 = 20;
const INTERNATIONAL_CODE_PREFIX_HOUR_CAP: i64 = 5;
const FALLBACK_RETRY_SECONDS: f64 = 3600.0;

#[derive(Clone, Copy)]
pub struct Message<'a> {
    pub org_id: Uuid,
    pub reservation_id: Option<Uuid>,
    pub channel: NotificationChannel,
    pub purpose: Purpose,
    pub template: &'a str,
    // An email address or an E.164 number.
    // Never logged in full.
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: &'a str,
    pub reference: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub status: NotificationStatus,
    pub blocked: Option<Blocked>,
}

pub async fn deliver(ctx: &Context<'_>, msg: &Message<'_>) -> Result<Outcome, AppError> {
    let db = ctx.db;
    let org = msg.org_id;
    let code = msg.purpose == Purpose::Otp;
    let (route, _) = routing::classify(msg.to);
    let snapshot = settings::snapshot(db, ctx.registry, org).await?;
    let hash = repo::recipient_hash(db, ctx.pepper, msg.to).await?;
    let masked = masked(msg);

    let mut tx = db.begin().await?;
    repo::lock_recipient(&mut *tx, &hash).await?;
    if code {
        otp::check_recipient(&mut tx, org, &hash, msg.template).await?;
    }
    if route == RouteKind::InternationalSms {
        attempts_repo::lock_international(&mut *tx, org).await?;
    }
    let sent_today = attempts_repo::international_sent_today(&mut *tx, org).await?;
    let plan = routing::plan(
        &snapshot.settings,
        &snapshot.live,
        msg.to,
        msg.purpose,
        sent_today,
    );
    if code && msg.channel == NotificationChannel::Sms {
        otp::check_sms_cap(&mut tx, org).await?;
    }
    if let Some(reason) = plan.blocked {
        skipped_row(&mut tx, msg, &hash, &masked, route, block_code(reason)).await?;
        tx.commit().await?;
        if code {
            return Err(refuse_code(reason));
        }
        return Ok(Outcome {
            status: NotificationStatus::Skipped,
            blocked: Some(reason),
        });
    }
    if code
        && route == RouteKind::InternationalSms
        && let Some(cap) = international_code_cap(
            &mut tx,
            org,
            msg.to,
            &snapshot.settings.sms_country_prefixes,
        )
        .await?
    {
        // The refusal is evidence: its skipped row is written and committed before the 429, as the daily cap's is.
        skipped_row(&mut tx, msg, &hash, &masked, route, cap.reason).await?;
        tx.commit().await?;
        tracing::error!(
            cap_reason = cap.reason,
            count = cap.count,
            limit = cap.limit,
            "an international one-time code was refused by a cap"
        );
        return Err(error::rate_limited(cap.retry_seconds, cap.message));
    }

    // The planned primary, when it is not live, is recorded as a skipped try (`providers.md` §13.2 rule 1).
    let primary = route_row_name(route, msg.purpose).and_then(|name| {
        routing::route_table(&snapshot.settings, &snapshot.live)
            .into_iter()
            .find(|row| row.route == name)
            .and_then(|row| row.primary)
    });
    let skipped_primary = primary.filter(|provider| !plan.attempts.contains(provider));
    let first_seq: i16 = if skipped_primary.is_some() { 2 } else { 1 };
    let (provider_label, status) = match plan.attempts.first() {
        Some(provider) => (Via::Provider(*provider).label(), NotificationStatus::Queued),
        None if ctx.development() => (Via::Log.label(), NotificationStatus::Logged),
        None => (Via::Log.label(), NotificationStatus::Skipped),
    };
    let log_id = repo::insert_dispatch(
        &mut *tx,
        &DispatchLog {
            org_id: org,
            channel: msg.channel,
            provider: provider_label,
            template: msg.template,
            route: Some(route.as_str()),
            recipient_masked: &masked,
            recipient_hash: &hash,
            reservation_id: msg.reservation_id,
            status,
            error: None,
            test: false,
        },
    )
    .await?;
    if let Some(provider) = skipped_primary {
        attempts_repo::insert(
            &mut *tx,
            &NewAttempt {
                id: Uuid::new_v4(),
                org_id: org,
                log_id,
                seq: 1,
                provider: Via::Provider(provider).label(),
                status: NotificationStatus::Skipped,
                test: false,
                error_code: Some("provider.off"),
                error: Some("the provider is not live"),
            },
        )
        .await?;
    }
    if plan.attempts.is_empty() {
        attempts_repo::insert(
            &mut *tx,
            &NewAttempt {
                id: Uuid::new_v4(),
                org_id: org,
                log_id,
                seq: first_seq,
                provider: Via::Log.label(),
                status,
                test: false,
                error_code: None,
                error: None,
            },
        )
        .await?;
    }
    tx.commit().await?;

    if plan.attempts.is_empty() {
        return Ok(Outcome {
            status,
            blocked: None,
        });
    }
    try_providers(ctx, msg, &plan, log_id, first_seq).await
}

async fn try_providers(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    plan: &Plan,
    log_id: Uuid,
    first_seq: i16,
) -> Result<Outcome, AppError> {
    let db = ctx.db;
    let org = msg.org_id;
    let last_index = plan.attempts.len().saturating_sub(1);
    for (index, provider) in plan.attempts.iter().copied().enumerate() {
        let seq = first_seq + i16::try_from(index).unwrap_or(0);
        let attempt_id = Uuid::new_v4();
        attempts_repo::insert(
            db,
            &NewAttempt {
                id: attempt_id,
                org_id: org,
                log_id,
                seq,
                provider: Via::Provider(provider).label(),
                status: NotificationStatus::Queued,
                test: false,
                error_code: None,
                error: None,
            },
        )
        .await?;
        mirror_log(
            db,
            org,
            log_id,
            Mirror {
                provider: Via::Provider(provider).label(),
                status: NotificationStatus::Queued,
                provider_message_id: None,
                error: None,
                test: false,
                attempt_count: seq,
                final_status: false,
            },
        )
        .await;

        match send_one(ctx, msg, provider, attempt_id).await {
            Ok(sent) => {
                record_sent(db, org, log_id, attempt_id, seq, msg.channel, &sent).await;
                return Ok(Outcome {
                    status: sent.status,
                    blocked: None,
                });
            }
            Err(err) => {
                record_failure(db, org, log_id, attempt_id, seq, &err).await;
                if err.class() != Class::Definite || index == last_index {
                    return Ok(Outcome {
                        status: status_of(&err),
                        blocked: None,
                    });
                }
                // A definite refusal: the next planned provider takes the message, once.
            }
        }
    }
    Ok(Outcome {
        status: NotificationStatus::Failed,
        blocked: None,
    })
}

pub async fn route_message(ctx: &Context<'_>, msg: &Message<'_>) -> NotificationStatus {
    match deliver(ctx, msg).await {
        Ok(outcome) => outcome.status,
        Err(err) => {
            tracing::error!(error = %err, "a notification could not be routed");
            NotificationStatus::Failed
        }
    }
}

pub enum NoSender {}

impl EmailSender for NoSender {
    async fn send(&self, _message: &EmailMessage<'_>) -> Result<SentMessage, SendError> {
        match *self {}
    }
}

impl SmsSender for NoSender {
    async fn send(
        &self,
        _message: &SmsMessage<'_>,
        _sender_id: &str,
    ) -> Result<SentMessage, SendError> {
        match *self {}
    }
}

pub async fn send_email_with<E: EmailSender>(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    sender: &E,
) -> NotificationStatus {
    let Some((log_id, attempt_id)) = open_single(ctx, msg, Provider::Plunk).await else {
        return NotificationStatus::Failed;
    };
    let answer = sender.send(&email_message(msg)).await;
    finish_single(ctx.db, msg, log_id, attempt_id, answer).await
}

pub async fn send_sms_with<S: SmsSender>(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    sender: &S,
    sender_id: &str,
) -> NotificationStatus {
    let Some((log_id, attempt_id)) = open_single(ctx, msg, Provider::AppstractSms).await else {
        return NotificationStatus::Failed;
    };
    let answer = match repo::sms_idempotency_key(ctx.db, msg.to, msg.template, msg.reference).await
    {
        Ok(key) => sender.send(&sms_message(msg, &key), sender_id).await,
        Err(_) => Err(SendError::definite(
            "appstract",
            "key",
            "the idempotency key could not be computed",
        )),
    };
    finish_single(ctx.db, msg, log_id, attempt_id, answer).await
}

pub async fn record_unsent(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    status: NotificationStatus,
    error: Option<&str>,
) -> NotificationStatus {
    let (route, _) = routing::classify(msg.to);
    let masked = masked(msg);
    let Ok(hash) = repo::recipient_hash(ctx.db, ctx.pepper, msg.to).await else {
        return NotificationStatus::Failed;
    };
    let written = repo::insert_dispatch(
        ctx.db,
        &DispatchLog {
            org_id: msg.org_id,
            channel: msg.channel,
            provider: Via::Log.label(),
            template: msg.template,
            route: Some(route.as_str()),
            recipient_masked: &masked,
            recipient_hash: &hash,
            reservation_id: msg.reservation_id,
            status,
            error,
            test: false,
        },
    )
    .await;
    match written {
        Ok(_) => status,
        Err(err) => {
            tracing::error!(error = %err, "could not record an unsent notification");
            NotificationStatus::Failed
        }
    }
}

pub async fn record_cut_off(
    ctx: &Context<'_>,
    org_id: Uuid,
    template: &'static str,
    channel: NotificationChannel,
    to: &str,
    error: &str,
) -> NotificationStatus {
    let Ok(hash) = repo::recipient_hash(ctx.db, ctx.pepper, to).await else {
        return NotificationStatus::Failed;
    };
    let Ok(mut tx) = ctx.db.begin().await else {
        return NotificationStatus::Failed;
    };
    let queued = match repo::fail_latest_queued(&mut *tx, org_id, template, &hash, error).await {
        Ok(queued) => queued,
        Err(err) => {
            tracing::error!(error = %err, "could not finish a cut-off notification");
            return NotificationStatus::Failed;
        }
    };
    if let Some((log_id, provider)) = queued {
        let code = format!("{}.ambiguous", error_prefix(&provider));
        if let Err(err) = attempts_repo::fail_queued(&mut *tx, org_id, log_id, &code, error).await {
            tracing::error!(error = %err, "could not finish a cut-off delivery attempt");
        }
        return match tx.commit().await {
            Ok(()) => NotificationStatus::Failed,
            Err(err) => {
                tracing::error!(error = %err, "could not commit a cut-off notification");
                NotificationStatus::Failed
            }
        };
    }
    drop(tx);
    let message = Message {
        org_id,
        reservation_id: None,
        channel,
        purpose: Purpose::Message,
        template,
        to,
        subject: "",
        html: "",
        text: "",
        reference: "",
    };
    record_unsent(ctx, &message, NotificationStatus::Failed, Some(error)).await
}

fn error_prefix(provider: &str) -> &'static str {
    match provider {
        "plunk" => "plunk",
        "appstract_sms" => "appstract",
        "onesignal" => "onesignal",
        _ => "provider",
    }
}

async fn open_single(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    nominal: Provider,
) -> Option<(Uuid, Uuid)> {
    let (route, _) = routing::classify(msg.to);
    let masked = masked(msg);
    let hash = repo::recipient_hash(ctx.db, ctx.pepper, msg.to)
        .await
        .ok()?;
    let log_id = repo::insert_dispatch(
        ctx.db,
        &DispatchLog {
            org_id: msg.org_id,
            channel: msg.channel,
            provider: Via::Provider(nominal).label(),
            template: msg.template,
            route: Some(route.as_str()),
            recipient_masked: &masked,
            recipient_hash: &hash,
            reservation_id: msg.reservation_id,
            status: NotificationStatus::Queued,
            error: None,
            test: false,
        },
    )
    .await
    .ok()?;
    let attempt_id = Uuid::new_v4();
    attempts_repo::insert(
        ctx.db,
        &NewAttempt {
            id: attempt_id,
            org_id: msg.org_id,
            log_id,
            seq: 1,
            provider: Via::Provider(nominal).label(),
            status: NotificationStatus::Queued,
            test: false,
            error_code: None,
            error: None,
        },
    )
    .await
    .ok()?;
    Some((log_id, attempt_id))
}

async fn finish_single(
    db: &sqlx::PgPool,
    msg: &Message<'_>,
    log_id: Uuid,
    attempt_id: Uuid,
    answer: Result<SentMessage, SendError>,
) -> NotificationStatus {
    match answer {
        Ok(sent) => {
            record_sent(db, msg.org_id, log_id, attempt_id, 1, msg.channel, &sent).await;
            sent.status
        }
        Err(err) => {
            record_failure(db, msg.org_id, log_id, attempt_id, 1, &err).await;
            status_of(&err)
        }
    }
}

async fn send_one(
    ctx: &Context<'_>,
    msg: &Message<'_>,
    provider: Provider,
    attempt_id: Uuid,
) -> Result<SentMessage, SendError> {
    let resolved = ctx
        .registry
        .resolve(ctx.db, msg.org_id, provider)
        .await
        .map_err(|_| {
            SendError::definite(
                Via::Provider(provider).label(),
                "registry",
                "the provider settings could not be read",
            )
        })?;
    if !resolved.is_live() {
        return Err(SendError::definite(
            Via::Provider(provider).label(),
            "not_live",
            "the provider is not live",
        ));
    }
    // The idempotency key of this try: the §4.2 key for AppStract, the attempt id for OneSignal (§11.2).
    let key = if provider == Provider::AppstractSms {
        repo::sms_idempotency_key(ctx.db, msg.to, msg.template, msg.reference)
            .await
            .map_err(|_| {
                SendError::definite(
                    "appstract",
                    "key",
                    "the idempotency key could not be computed",
                )
            })?
    } else {
        attempt_id.to_string()
    };
    match (msg.channel, provider) {
        (NotificationChannel::Email, Provider::Plunk) => {
            let transport = email::transport_for(&resolved, ctx.endpoints, ctx.development())?;
            transport.send(&email_message(msg)).await
        }
        (NotificationChannel::Email, Provider::Onesignal) => {
            let sender = onesignal::email_for(&resolved, ctx.endpoints, msg.template, &key)?;
            sender.send(&email_message(msg)).await
        }
        (NotificationChannel::Sms, Provider::AppstractSms) => {
            let (transport, sender) =
                sms::transport_for(&resolved, ctx.endpoints, ctx.development())?;
            transport
                .send(
                    &sms_message(msg, &key),
                    sender.as_deref().unwrap_or_default(),
                )
                .await
        }
        (NotificationChannel::Sms, Provider::Onesignal) => {
            let (sender, from) = onesignal::sms_for(
                &resolved,
                ctx.endpoints,
                msg.template,
                msg.purpose == Purpose::Otp,
            )?;
            sender.send(&sms_message(msg, &key), &from).await
        }
        _ => Err(SendError::definite(
            Via::Provider(provider).label(),
            "not_a_channel",
            "this provider does not carry the channel",
        )),
    }
}

async fn record_sent(
    db: &sqlx::PgPool,
    org: Uuid,
    log_id: Uuid,
    attempt_id: Uuid,
    seq: i16,
    channel: NotificationChannel,
    sent: &SentMessage,
) {
    let id = sent.provider_message_id.as_deref();
    let label = sent.via.label();
    let final_status = is_final(sent.status);
    let next_check = channel == NotificationChannel::Sms
        && sent.status == NotificationStatus::Queued
        && id.is_some();
    let written = attempts_repo::answer(
        db,
        org,
        attempt_id,
        &Answer {
            provider: label,
            status: sent.status,
            provider_message_id: id,
            error_code: None,
            error: None,
            sms: &sent.sms,
            test: sent.test,
            next_check,
            final_status,
        },
    )
    .await;
    if let Err(err) = written {
        tracing::error!(error = %err, "could not record a delivery answer");
    }
    mirror_log(
        db,
        org,
        log_id,
        Mirror {
            provider: label,
            status: sent.status,
            provider_message_id: id,
            error: None,
            test: sent.test,
            attempt_count: seq,
            final_status,
        },
    )
    .await;
}

async fn record_failure(
    db: &sqlx::PgPool,
    org: Uuid,
    log_id: Uuid,
    attempt_id: Uuid,
    seq: i16,
    err: &SendError,
) {
    let status = status_of(err);
    let error = err.for_log();
    let written = attempts_repo::answer(
        db,
        org,
        attempt_id,
        &Answer {
            provider: provider_of(err.code()),
            status,
            provider_message_id: None,
            error_code: Some(err.code()),
            error: Some(&error),
            sms: &SmsDetails::default(),
            test: false,
            next_check: false,
            final_status: true,
        },
    )
    .await;
    if let Err(write) = written {
        tracing::error!(error = %write, "could not record a failed delivery");
    }
    mirror_log(
        db,
        org,
        log_id,
        Mirror {
            provider: provider_of(err.code()),
            status,
            provider_message_id: None,
            error: Some(&error),
            test: false,
            attempt_count: seq,
            final_status: true,
        },
    )
    .await;
    tracing::warn!(code = err.code(), "a notification try did not succeed");
}

async fn mirror_log(db: &sqlx::PgPool, org: Uuid, log_id: Uuid, mirror: Mirror<'_>) {
    if let Err(err) = repo::mirror(db, org, log_id, &mirror).await {
        tracing::error!(error = %err, "could not mirror a delivery answer onto the log");
    }
}

fn provider_of(code: &str) -> &'static str {
    if code.starts_with("plunk.") {
        Via::Provider(Provider::Plunk).label()
    } else if code.starts_with("appstract.") {
        Via::Provider(Provider::AppstractSms).label()
    } else if code.starts_with("onesignal.") {
        Via::Provider(Provider::Onesignal).label()
    } else {
        Via::Log.label()
    }
}

fn status_of(err: &SendError) -> NotificationStatus {
    match err.class() {
        Class::Suppressed => NotificationStatus::Suppressed,
        Class::Definite | Class::Ambiguous => NotificationStatus::Failed,
    }
}

fn route_row_name(route: RouteKind, purpose: Purpose) -> Option<&'static str> {
    match (route, purpose) {
        (RouteKind::Email, Purpose::Message) => Some("email"),
        (RouteKind::Email, Purpose::Otp) => Some("otp_email"),
        (RouteKind::GhanaSms, Purpose::Message) => Some("ghana_sms"),
        (RouteKind::GhanaSms, Purpose::Otp) => Some("otp_ghana_sms"),
        (RouteKind::InternationalSms, _) => None,
    }
}

fn block_code(reason: Blocked) -> &'static str {
    match reason {
        Blocked::InvalidRecipient => "recipient.invalid",
        Blocked::InternationalOff => "sms.international_off",
        Blocked::OtpInternationalOff => "sms.otp_international_off",
        Blocked::CountryNotAllowed => "sms.country_not_allowed",
        Blocked::DailyCap => "sms.daily_cap",
        Blocked::ProviderOff => "provider.off",
    }
}

fn refuse_code(reason: Blocked) -> AppError {
    match reason {
        Blocked::DailyCap => {
            tracing::error!(
                "the international daily cap is reached: codes to other countries are refused today"
            );
            error::rate_limited(
                otp::retry_seconds(FALLBACK_RETRY_SECONDS),
                "Codes to other countries are paused for today. Use email instead.",
            )
        }
        _ => sms_country_unsupported(),
    }
}

fn sms_country_unsupported() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("to", "sms_country_unsupported");
    AppError::from(ApiError::fields(fields))
}

struct CodeCap {
    reason: &'static str,
    message: &'static str,
    retry_seconds: i64,
    count: i64,
    limit: i64,
}

async fn international_code_cap(
    conn: &mut PgConnection,
    org: Uuid,
    to: &str,
    prefixes: &[String],
) -> sqlx::Result<Option<CodeCap>> {
    let global = attempts_repo::intl_codes_window(&mut *conn, org, None).await?;
    if global.in_hour >= INTERNATIONAL_CODE_HOUR_CAP {
        return Ok(Some(CodeCap {
            reason: "sms.international_code_cap",
            message: "Codes to other countries are paused for a while. Use email instead.",
            retry_seconds: otp::retry_seconds(global.wait.unwrap_or(FALLBACK_RETRY_SECONDS)),
            count: global.in_hour,
            limit: INTERNATIONAL_CODE_HOUR_CAP,
        }));
    }
    if let Some(prefix) = matched_prefix(prefixes, to) {
        let window = attempts_repo::intl_codes_window(&mut *conn, org, Some(prefix)).await?;
        if window.in_hour >= INTERNATIONAL_CODE_PREFIX_HOUR_CAP {
            return Ok(Some(CodeCap {
                reason: "sms.international_prefix_cap",
                message: "Codes to this country are paused for a while. Use email instead.",
                retry_seconds: otp::retry_seconds(window.wait.unwrap_or(FALLBACK_RETRY_SECONDS)),
                count: window.in_hour,
                limit: INTERNATIONAL_CODE_PREFIX_HOUR_CAP,
            }));
        }
    }
    Ok(None)
}

async fn skipped_row(
    conn: &mut PgConnection,
    msg: &Message<'_>,
    hash: &str,
    masked: &str,
    route: RouteKind,
    reason: &str,
) -> sqlx::Result<Uuid> {
    repo::insert_dispatch(
        &mut *conn,
        &DispatchLog {
            org_id: msg.org_id,
            channel: msg.channel,
            provider: Via::Log.label(),
            template: msg.template,
            route: Some(route.as_str()),
            recipient_masked: masked,
            recipient_hash: hash,
            reservation_id: msg.reservation_id,
            status: NotificationStatus::Skipped,
            error: Some(reason),
            test: false,
        },
    )
    .await
}

fn matched_prefix<'a>(prefixes: &'a [String], to: &str) -> Option<&'a str> {
    prefixes
        .iter()
        .filter(|prefix| to.starts_with(prefix.as_str()))
        .max_by_key(|prefix| prefix.len())
        .map(String::as_str)
}

fn is_final(status: NotificationStatus) -> bool {
    !matches!(
        status,
        NotificationStatus::Queued | NotificationStatus::Sent
    )
}

fn masked(msg: &Message<'_>) -> String {
    match msg.channel {
        NotificationChannel::Sms => mask_phone(msg.to),
        _ => mask_email(msg.to),
    }
}

fn email_message<'a>(msg: &Message<'a>) -> EmailMessage<'a> {
    EmailMessage {
        to: msg.to,
        subject: msg.subject,
        html: msg.html,
        text: msg.text,
    }
}

fn sms_message<'a>(msg: &Message<'a>, key: &'a str) -> SmsMessage<'a> {
    SmsMessage {
        to_e164: msg.to,
        text: msg.text,
        reference: msg.reference,
        idempotency_key: key,
    }
}

pub struct PushMessage<'a> {
    pub org_id: Uuid,
    pub reservation_id: Option<Uuid>,
    pub template: &'a str,
    pub surface: Surface,
    pub user_id: Uuid,
    pub subscriptions: &'a [String],
    pub heading: &'a str,
    pub content: &'a str,
    pub url: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushOutcome {
    pub status: NotificationStatus,
    pub not_subscribed: bool,
}

pub async fn deliver_push(ctx: &Context<'_>, msg: &PushMessage<'_>) -> Option<PushOutcome> {
    let db = ctx.db;
    let resolved = ctx
        .registry
        .resolve(db, msg.org_id, Provider::Onesignal)
        .await
        .ok()?;
    let sender = onesignal::push_for(&resolved, ctx.endpoints, msg.surface).ok()?;
    let hash = repo::recipient_hash(db, ctx.pepper, &msg.user_id.to_string())
        .await
        .ok()?;
    let masked = match msg.surface {
        Surface::Web => "web push subscription",
        Surface::Admin => "admin push subscription",
    };
    let log_id = repo::insert_dispatch(
        db,
        &DispatchLog {
            org_id: msg.org_id,
            channel: NotificationChannel::Push,
            provider: Via::Provider(Provider::Onesignal).label(),
            template: msg.template,
            route: Some("push"),
            recipient_masked: masked,
            recipient_hash: &hash,
            reservation_id: msg.reservation_id,
            status: NotificationStatus::Queued,
            error: None,
            test: false,
        },
    )
    .await
    .ok()?;
    let attempt_id = Uuid::new_v4();
    let attempt = attempts_repo::insert(
        db,
        &NewAttempt {
            id: attempt_id,
            org_id: msg.org_id,
            log_id,
            seq: 1,
            provider: Via::Provider(Provider::Onesignal).label(),
            status: NotificationStatus::Queued,
            test: false,
            error_code: None,
            error: None,
        },
    )
    .await;
    if let Err(err) = attempt {
        // Nothing has been sent, and the log row says the try never started.
        tracing::error!(error = %err, "could not write a push attempt; nothing was sent");
        return Some(PushOutcome {
            status: NotificationStatus::Failed,
            not_subscribed: false,
        });
    }
    let answer = sender
        .send(
            msg.subscriptions,
            msg.heading,
            msg.content,
            msg.url,
            &attempt_id.to_string(),
            msg.template,
        )
        .await;
    let not_subscribed = matches!(&answer, Err(err) if err.code() == "onesignal.not_subscribed");
    let status = match answer {
        Ok(sent) => {
            record_sent(
                db,
                msg.org_id,
                log_id,
                attempt_id,
                1,
                NotificationChannel::Push,
                &sent,
            )
            .await;
            sent.status
        }
        Err(err) => {
            record_failure(db, msg.org_id, log_id, attempt_id, 1, &err).await;
            status_of(&err)
        }
    };
    Some(PushOutcome {
        status,
        not_subscribed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_final_status_stops_the_attempt() {
        assert!(!is_final(NotificationStatus::Queued));
        assert!(!is_final(NotificationStatus::Sent));
        assert!(is_final(NotificationStatus::Failed));
        assert!(is_final(NotificationStatus::Suppressed));
        assert!(is_final(NotificationStatus::Logged));
        assert!(is_final(NotificationStatus::Skipped));
    }

    #[test]
    fn the_longest_prefix_matches() {
        let prefixes = vec!["+1".to_owned(), "+1264".to_owned(), "+44".to_owned()];
        assert_eq!(matched_prefix(&prefixes, "+12645550100"), Some("+1264"));
        assert_eq!(matched_prefix(&prefixes, "+14155550100"), Some("+1"));
        assert_eq!(matched_prefix(&prefixes, "+33123456789"), None);
    }

    #[test]
    fn every_blocked_reason_has_its_own_log_code() {
        let reasons = [
            Blocked::InvalidRecipient,
            Blocked::InternationalOff,
            Blocked::OtpInternationalOff,
            Blocked::CountryNotAllowed,
            Blocked::DailyCap,
            Blocked::ProviderOff,
        ];
        let codes: Vec<&str> = reasons.into_iter().map(block_code).collect();
        assert!(codes.iter().all(|code| code.len() <= 64));
        assert_eq!(codes.len(), 6);
    }

    #[test]
    fn route_rows_match_the_route_table_names() {
        assert_eq!(
            route_row_name(RouteKind::Email, Purpose::Otp),
            Some("otp_email")
        );
        assert_eq!(
            route_row_name(RouteKind::GhanaSms, Purpose::Message),
            Some("ghana_sms")
        );
        assert_eq!(
            route_row_name(RouteKind::InternationalSms, Purpose::Otp),
            None
        );
    }
}
