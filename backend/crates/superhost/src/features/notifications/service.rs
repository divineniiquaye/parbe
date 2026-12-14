use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::dispatch::{self, Message, NoSender};
use super::email::EmailSender;
use super::events::{Event, Vars};
use super::fanout::{self, Emit, Recipients};
use super::inbox::Audience;
use super::preferences::Topic;
use super::recipient::{is_placeholder, mask_email, mask_phone};
use super::repo::{self, NewLog};
use super::routing;
use super::sent::Via;
use super::sms::SmsSender;
use super::templates;
use crate::config::Secret;
use crate::enums::{MemberRole, NotificationChannel, NotificationStatus, Provider};
use crate::error::AppError;
use crate::features::integrations::{ProviderEndpoints, ProviderRegistry};
use crate::state::AppState;

pub const DEV_ADMIN_URL: &str = "http://localhost:3001";
pub const TEMPLATE_STAFF_INVITATION: &str = "staff_invitation";
pub const TEMPLATE_STAFF_INVITATION_SMS: &str = "staff_invitation_sms";
pub const TEMPLATE_INTEGRATION_TEST: &str = "integration_test";
pub const TEMPLATE_REVIEW_REQUEST: &str = "review_request";
pub const TEMPLATE_REVIEW_REQUEST_SMS: &str = "review_request_sms";
pub const TEMPLATE_CHAT_WAITING_STAFF: &str = "chat_waiting_staff";
pub const TEMPLATE_CHAT_WAITING_STAFF_SMS: &str = "chat_waiting_staff_sms";
pub const TEMPLATE_CHAT_REPLY_VISITOR: &str = "chat_reply_visitor";
pub const TEMPLATE_CHAT_REPLY_VISITOR_SMS: &str = "chat_reply_visitor_sms";
const CHAT_SMS_PER_RECIPIENT: i64 = 1;
const CHAT_SMS_PER_ORG: i64 = 30;

pub const CHAT_DIGEST_ROLES: [&str; 4] = ["owner", "admin", "manager", "support"];

const BOOKING_STAFF_ROLES: &[&str] = &["owner", "admin", "manager", "support"];
const BOOKING_HOLD_HOURS: &str = "24";

#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub db: &'a PgPool,
    pub registry: &'a ProviderRegistry,
    pub endpoints: &'a ProviderEndpoints,
    pub app_env: &'a str,
    pub admin_url: Option<&'a str>,
    pub web_url: Option<&'a str>,
    pub pepper: &'a str,
}

impl<'a> Context<'a> {
    pub fn from_state(state: &'a AppState) -> Result<Self, AppError> {
        Ok(Self {
            db: state.pool()?,
            registry: &state.providers,
            endpoints: &state.provider_endpoints,
            app_env: &state.app_env,
            admin_url: state.admin_url.as_deref(),
            web_url: state.web_url.as_deref(),
            pepper: state.internal_token.as_ref().map_or("", Secret::expose),
        })
    }

    #[must_use]
    pub fn development(&self) -> bool {
        self.app_env == "development"
    }
}

#[must_use]
pub fn role_label(role: MemberRole) -> &'static str {
    match role {
        MemberRole::Owner => "owner",
        MemberRole::Admin => "admin",
        MemberRole::Manager => "manager",
        MemberRole::Support => "support",
        MemberRole::Cleaner => "cleaner",
        MemberRole::Maintenance => "maintenance",
    }
}

fn email_message<'a>(
    org_id: Uuid,
    reservation_id: Option<Uuid>,
    template: &'static str,
    to: &'a str,
    rendered: &'a templates::Rendered,
) -> Message<'a> {
    Message {
        org_id,
        reservation_id,
        channel: NotificationChannel::Email,
        purpose: routing::Purpose::Message,
        template,
        to,
        subject: &rendered.subject,
        html: &rendered.html,
        text: &rendered.text,
        reference: "",
    }
}

fn sms_message<'a>(
    org_id: Uuid,
    reservation_id: Option<Uuid>,
    template: &'static str,
    to: &'a str,
    text: &'a str,
    reference: &'a str,
) -> Message<'a> {
    Message {
        org_id,
        reservation_id,
        channel: NotificationChannel::Sms,
        purpose: routing::Purpose::Message,
        template,
        to,
        subject: "",
        html: "",
        text,
        reference,
    }
}

fn blank_message<'a>(
    org_id: Uuid,
    reservation_id: Option<Uuid>,
    channel: NotificationChannel,
    template: &'static str,
    to: &'a str,
) -> Message<'a> {
    Message {
        org_id,
        reservation_id,
        channel,
        purpose: routing::Purpose::Message,
        template,
        to,
        subject: "",
        html: "",
        text: "",
        reference: "",
    }
}

async fn email_out<E: EmailSender>(
    ctx: &Context<'_>,
    message: &Message<'_>,
    injected: Option<&E>,
) -> NotificationStatus {
    match injected {
        Some(sender) => dispatch::send_email_with(ctx, message, sender).await,
        None => dispatch::route_message(ctx, message).await,
    }
}

async fn sms_out<S: SmsSender>(
    ctx: &Context<'_>,
    message: &Message<'_>,
    injected: Option<(&S, &str)>,
) -> NotificationStatus {
    match injected {
        Some((sender, sender_id)) => dispatch::send_sms_with(ctx, message, sender, sender_id).await,
        None => dispatch::route_message(ctx, message).await,
    }
}

async fn unsent(
    ctx: &Context<'_>,
    message: &Message<'_>,
    status: NotificationStatus,
    error: Option<&str>,
) -> NotificationStatus {
    dispatch::record_unsent(ctx, message, status, error).await
}

struct EmailRecord<'a> {
    via: Via,
    template: &'a str,
    to: &'a str,
    status: NotificationStatus,
    provider_message_id: Option<&'a str>,
    error: Option<&'a str>,
    reservation_id: Option<Uuid>,
}

pub async fn send_staff_invitation(
    ctx: &Context<'_>,
    org_id: Uuid,
    org_name: &str,
    to: &str,
    role: MemberRole,
) -> NotificationStatus {
    // A placeholder address belongs to a phone-only account and is never mailed (`data-model.md` §9.1).
    if is_placeholder(to) {
        record_email(ctx, org_id, &skipped_record(to)).await;
        return NotificationStatus::Skipped;
    }
    let base = match ctx.admin_url {
        Some(url) => url.trim_end_matches('/').to_owned(),
        None if ctx.development() => DEV_ADMIN_URL.to_owned(),
        None => {
            tracing::error!("ADMIN_URL is not set: staff invitation emails are skipped");
            record_email(ctx, org_id, &skipped_record(to)).await;
            return NotificationStatus::Skipped;
        }
    };
    let sign_up = format!("{base}/sign-up?email={}", percent_encode(to));
    let rendered = templates::staff_invitation(org_name, role_label(role), &sign_up);
    let message = email_message(org_id, None, TEMPLATE_STAFF_INVITATION, to, &rendered);
    dispatch::route_message(ctx, &message).await
}

pub async fn send_staff_invitation_sms(
    ctx: &Context<'_>,
    org_id: Uuid,
    org_name: &str,
    to: &str,
    role: MemberRole,
    invitation_id: Uuid,
) -> NotificationStatus {
    if !is_ghana_mobile(to) {
        let message = blank_message(
            org_id,
            None,
            NotificationChannel::Sms,
            TEMPLATE_STAFF_INVITATION_SMS,
            to,
        );
        return unsent(ctx, &message, NotificationStatus::Skipped, None).await;
    }
    let base = match ctx.admin_url {
        Some(url) => url.trim_end_matches('/').to_owned(),
        None if ctx.development() => DEV_ADMIN_URL.to_owned(),
        None => {
            tracing::error!("ADMIN_URL is not set: staff invitation SMS messages are skipped");
            let message = blank_message(
                org_id,
                None,
                NotificationChannel::Sms,
                TEMPLATE_STAFF_INVITATION_SMS,
                to,
            );
            return unsent(ctx, &message, NotificationStatus::Skipped, None).await;
        }
    };
    let sign_in = format!("{base}/sign-in");
    let text = templates::staff_invitation_sms(org_name, role_label(role), &sign_in);
    let reference = format!("invite-{}", invitation_id.simple());
    let message = sms_message(
        org_id,
        None,
        TEMPLATE_STAFF_INVITATION_SMS,
        to,
        &text,
        &reference,
    );
    dispatch::route_message(ctx, &message).await
}

#[must_use]
pub fn is_ghana_mobile(to: &str) -> bool {
    to.len() == 13 && to.starts_with("+233")
}

#[must_use]
pub fn is_ghana_mobile_strict(to: &str) -> bool {
    let bytes = to.as_bytes();
    bytes.len() == 13
        && bytes.starts_with(b"+233")
        && matches!(bytes.get(4), Some(b'2' | b'5'))
        && bytes[5..].iter().all(u8::is_ascii_digit)
}

fn skipped_record(to: &str) -> EmailRecord<'_> {
    EmailRecord {
        via: Via::Log,
        template: TEMPLATE_STAFF_INVITATION,
        to,
        status: NotificationStatus::Skipped,
        provider_message_id: None,
        error: None,
        reservation_id: None,
    }
}

async fn record_email(ctx: &Context<'_>, org_id: Uuid, record: &EmailRecord<'_>) {
    let masked = mask_email(record.to);
    let written = async {
        let hash = repo::recipient_hash(ctx.db, ctx.pepper, record.to).await?;
        repo::insert(
            ctx.db,
            &NewLog {
                org_id,
                channel: NotificationChannel::Email,
                provider: record.via.label(),
                template: record.template,
                recipient_masked: &masked,
                recipient_hash: &hash,
                reservation_id: record.reservation_id,
                status: record.status,
                test: false,
            },
            record.provider_message_id,
            record.error,
        )
        .await
    };
    if let Err(err) = written.await {
        tracing::error!(error = %err, template = record.template, "could not write a notification log row");
    }
}

pub struct TestRecord<'a> {
    pub provider: Provider,
    pub to: &'a str,
    pub status: NotificationStatus,
    pub provider_message_id: Option<&'a str>,
    pub error: Option<&'a str>,
}

pub async fn record_test(
    conn: &mut PgConnection,
    org_id: Uuid,
    pepper: &str,
    record: &TestRecord<'_>,
) -> Result<(), AppError> {
    let (channel, masked) = match record.provider {
        Provider::Plunk => (NotificationChannel::Email, mask_email(record.to)),
        Provider::AppstractSms => (NotificationChannel::Sms, mask_phone(record.to)),
        // The provider test paths refuse 'onesignal' until NT-04, so no test record can name it.
        Provider::Onesignal => {
            return Err(AppError::internal("no OneSignal test record before NT-04"));
        }
        // The payment connection test has no message channel and is never logged here.
        Provider::Paystack => return Ok(()),
    };
    let hash = repo::recipient_hash(&mut *conn, pepper, record.to).await?;
    repo::insert(
        &mut *conn,
        &NewLog {
            org_id,
            channel,
            provider: Via::Provider(record.provider).label(),
            template: TEMPLATE_INTEGRATION_TEST,
            recipient_masked: &masked,
            recipient_hash: &hash,
            reservation_id: None,
            status: record.status,
            test: true,
        },
        record.provider_message_id,
        record.error,
    )
    .await?;
    Ok(())
}

#[must_use]
pub fn percent_encode(raw: &str) -> String {
    raw.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

async fn notify_chat_waiting(
    ctx: &Context<'_>,
    org_id: Uuid,
    count: i64,
    oldest_wait: time::Duration,
) {
    let emit = Emit {
        org_id,
        event: Event::StaffChatWaiting,
        entity: Uuid::new_v4(),
        reservation_id: None,
        vars: Vars {
            count: count.to_string(),
            oldest_wait: templates::wait_text(oldest_wait),
            ..Vars::default()
        },
    };
    fanout::emit(ctx, Recipients::Staff, &emit).await;
}

async fn staff_chat_on(
    ctx: &Context<'_>,
    org_id: Uuid,
    user: Uuid,
    channel: NotificationChannel,
) -> bool {
    fanout::channel_on(ctx.db, org_id, user, Audience::Staff, Topic::Chat, channel).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_percent_encoded_outside_the_unreserved_set() {
        assert_eq!(percent_encode("a+b@example.com"), "a%2Bb%40example.com");
        assert_eq!(percent_encode("Plain-Name_1.~"), "Plain-Name_1.~");
    }

    #[test]
    fn roles_have_plain_labels() {
        assert_eq!(role_label(MemberRole::Admin), "admin");
        assert_eq!(role_label(MemberRole::Manager), "manager");
        assert_eq!(role_label(MemberRole::Support), "support");
        assert_eq!(role_label(MemberRole::Cleaner), "cleaner");
        assert_eq!(role_label(MemberRole::Maintenance), "maintenance");
    }

    #[test]
    fn staff_invitations_name_support_in_both_messages() {
        let label = role_label(MemberRole::Support);
        let mail = templates::staff_invitation("Ebaar Homes", label, "https://app.example/sign-up");
        assert!(mail.text.contains("as support"), "{}", mail.text);
        let sms = templates::staff_invitation_sms("Ebaar Homes", label, "https://app.example");
        assert!(sms.contains("as support"), "{sms}");
    }

    #[test]
    fn a_chat_visitor_sms_needs_the_strict_ghana_shape() {
        // `^\+233[25]\d{8}$` (providers.md §8.3): 13 characters, first digit 2 or 5, nine digits in all.
        assert!(is_ghana_mobile_strict("+233241234567"));
        assert!(is_ghana_mobile_strict("+233551234567"));
        assert!(
            !is_ghana_mobile_strict("+233141234567"),
            "the first digit must be 2 or 5"
        );
        assert!(!is_ghana_mobile_strict("+23324123456"), "one digit short");
        assert!(!is_ghana_mobile_strict("+2332412345678"), "one digit long");
        assert!(
            !is_ghana_mobile_strict("024 123 4567"),
            "a local form is not E.164"
        );
        assert!(!is_ghana_mobile_strict("0241234567"), "no country code");
        assert!(
            !is_ghana_mobile_strict("+233 24 123 4567"),
            "spaces are not E.164"
        );
        assert!(
            !is_ghana_mobile_strict("+2332412345a7"),
            "a letter is not a digit"
        );
    }
}

pub const DEV_WEB_URL: &str = "http://localhost:3000";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookingEventKind {
    Requested,
    Confirmed,
    Declined,
    Cancelled,
}

pub struct BookingEvent<'a> {
    pub kind: BookingEventKind,
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub reference: &'a str,
    pub property_name: &'a str,
    pub check_in: time::Date,
    pub check_out: time::Date,
    pub nights: i64,
    pub guest_count: i16,
    pub guest_name: &'a str,
    pub guest_user_id: Uuid,
    pub total_minor: i64,
    pub currency: &'a str,
    pub reason: &'a str,
    pub cancelled_by: &'a str,
    pub address_line1: &'a str,
    pub city: &'a str,
    pub check_in_time: &'a str,
    pub check_out_time: &'a str,
}

pub async fn send_booking(ctx: &Context<'_>, event: &BookingEvent<'_>) {
    use superhost_domain::dates::format_date;

    let web = ctx
        .web_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .unwrap_or_else(|| {
            if ctx.development() {
                DEV_WEB_URL.to_owned()
            } else {
                String::new()
            }
        });
    if web.is_empty() {
        tracing::error!("WEB_URL is not set: guest booking links are skipped");
    }
    let admin = ctx
        .admin_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .unwrap_or_else(|| {
            if ctx.development() {
                DEV_ADMIN_URL.to_owned()
            } else {
                String::new()
            }
        });
    let booking_url = format!("{web}/bookings/{}", event.reference);
    let homes_url = format!("{web}/homes");
    let admin_url = format!("{admin}/reservations");
    let check_in = format_date(event.check_in);
    let check_out = format_date(event.check_out);
    let stay = templates::Stay {
        reference: event.reference,
        property_name: event.property_name,
        check_in: &check_in,
        check_out: &check_out,
    };
    let total = format!("{} {:.2}", event.currency, event.total_minor as f64 / 100.0);

    let contact = repo::guest_contact(ctx.db, event.guest_user_id)
        .await
        .inspect_err(|err| tracing::error!(error = %err, "could not read a guest's contact facts"))
        .ok()
        .flatten();
    let guest_email = contact
        .as_ref()
        .filter(|c| c.email_verified && !is_placeholder(&c.email))
        .map(|c| c.email.as_str());
    let sms_to = contact
        .as_ref()
        .filter(|c| c.phone_verified)
        .and_then(|c| c.phone.as_deref())
        .filter(|phone| phone.starts_with("+233"));
    // The guest's booking text follows the bookings SMS preference (`api.md` §32.7). The booking email is locked.
    let sms_to = match sms_to {
        Some(phone) => fanout::channel_on(
            ctx.db,
            event.org_id,
            event.guest_user_id,
            Audience::Guest,
            Topic::Bookings,
            NotificationChannel::Sms,
        )
        .await
        .then_some(phone),
        None => None,
    };

    match event.kind {
        BookingEventKind::Requested => {
            if let Some(to) = guest_email {
                let rendered = templates::booking_requested_guest(
                    &stay,
                    u32::try_from(event.nights).unwrap_or(u32::MAX),
                    u32::try_from(event.guest_count).unwrap_or(u32::MAX),
                    &total,
                    24,
                    &booking_url,
                );
                send_booking_email(ctx, event, to, &rendered, "booking_requested_guest").await;
            }
            let rendered = templates::booking_requested_staff(
                &stay,
                u32::try_from(event.nights).unwrap_or(u32::MAX),
                event.guest_name,
                u32::try_from(event.guest_count).unwrap_or(u32::MAX),
                &admin_url,
            );
            for to in booking_staff_addresses(ctx, event.org_id).await {
                send_booking_email(ctx, event, &to, &rendered, "booking_requested_staff").await;
            }
            if let Some(to) = sms_to {
                let text = templates::booking_requested_sms(
                    event.reference,
                    event.property_name,
                    &check_in,
                    &check_out,
                    24,
                );
                send_booking_sms(ctx, event, to, &text, "booking_requested_sms").await;
            }
        }
        BookingEventKind::Confirmed => {
            if let Some(to) = guest_email {
                let rendered = templates::booking_confirmed(
                    &stay,
                    event.check_in_time,
                    event.check_out_time,
                    event.address_line1,
                    event.city,
                    &booking_url,
                    "Your stay is confirmed. Pay the total from your booking page to secure it.",
                );
                send_booking_email(ctx, event, to, &rendered, "booking_confirmed").await;
            }
            if let Some(to) = sms_to {
                let text = templates::booking_confirmed_sms(
                    event.reference,
                    event.property_name,
                    &check_in,
                    event.check_in_time,
                    &booking_url,
                );
                send_booking_sms(ctx, event, to, &text, "booking_confirmed_sms").await;
            }
        }
        BookingEventKind::Declined => {
            if let Some(to) = guest_email {
                let rendered = templates::booking_declined(&stay, event.reason, &homes_url);
                send_booking_email(ctx, event, to, &rendered, "booking_declined").await;
            }
            if let Some(to) = sms_to {
                let text = templates::booking_declined_sms(event.reference, &booking_url);
                send_booking_sms(ctx, event, to, &text, "booking_declined_sms").await;
            }
        }
        BookingEventKind::Cancelled => {
            let rendered = templates::booking_cancelled(&stay, event.cancelled_by);
            if let Some(to) = guest_email {
                send_booking_email(ctx, event, to, &rendered, "booking_cancelled").await;
            }
            for to in booking_staff_addresses(ctx, event.org_id).await {
                send_booking_email(ctx, event, &to, &rendered, "booking_cancelled").await;
            }
        }
    }
    notify_booking(ctx, event).await;
}

async fn booking_staff_addresses(ctx: &Context<'_>, org_id: Uuid) -> Vec<String> {
    let staff = match repo::staff_recipients_with_phone(ctx.db, org_id, BOOKING_STAFF_ROLES).await {
        Ok(staff) => staff,
        Err(err) => {
            tracing::error!(error = %err, "could not read staff recipients");
            return Vec::new();
        }
    };
    let mut addresses = Vec::new();
    for member in staff {
        let Some(email) = member.email else {
            continue;
        };
        if fanout::channel_on(
            ctx.db,
            org_id,
            member.user_id,
            Audience::Staff,
            Topic::Bookings,
            NotificationChannel::Email,
        )
        .await
        {
            addresses.push(email);
        }
    }
    addresses
}

async fn notify_booking(ctx: &Context<'_>, event: &BookingEvent<'_>) {
    let vars = Vars {
        reference: event.reference.to_owned(),
        reservation_id: event.reservation_id.to_string(),
        property_name: event.property_name.to_owned(),
        stay_dates: templates::stay_dates(event.check_in, event.check_out, false),
        hold_hours: BOOKING_HOLD_HOURS.to_owned(),
        guest_count: event.guest_count.to_string(),
        cancelled_by: event.cancelled_by.to_owned(),
        payment_due: event.total_minor > 0,
        ..Vars::default()
    };
    let (guest, staff) = match event.kind {
        BookingEventKind::Requested => {
            (Event::BookingRequested, Some(Event::StaffBookingRequested))
        }
        BookingEventKind::Confirmed => (Event::BookingConfirmed, None),
        BookingEventKind::Declined => (Event::BookingDeclined, None),
        BookingEventKind::Cancelled => {
            (Event::BookingCancelled, Some(Event::StaffBookingCancelled))
        }
    };
    let emit = |event_kind: Event| Emit {
        org_id: event.org_id,
        event: event_kind,
        entity: event.reservation_id,
        reservation_id: Some(event.reservation_id),
        vars: vars.clone(),
    };
    fanout::emit(ctx, Recipients::Guest(event.guest_user_id), &emit(guest)).await;
    if let Some(staff) = staff {
        fanout::emit(ctx, Recipients::Staff, &emit(staff)).await;
    }
}

async fn send_booking_email(
    ctx: &Context<'_>,
    event: &BookingEvent<'_>,
    to: &str,
    rendered: &templates::Rendered,
    template: &'static str,
) {
    let message = email_message(
        event.org_id,
        Some(event.reservation_id),
        template,
        to,
        rendered,
    );
    dispatch::route_message(ctx, &message).await;
}

async fn send_booking_sms(
    ctx: &Context<'_>,
    event: &BookingEvent<'_>,
    to: &str,
    text: &str,
    template: &'static str,
) {
    let reference = format!("booking-{}", event.reservation_id.simple());
    let message = sms_message(
        event.org_id,
        Some(event.reservation_id),
        template,
        to,
        text,
        &reference,
    );
    dispatch::route_message(ctx, &message).await;
}

pub struct ReviewRequestMessage<'a> {
    pub org_id: Uuid,
    pub reservation_id: Uuid,
    pub request_id: Uuid,
    pub token: &'a str,
    pub email: Option<&'a str>,
    pub sms: Option<&'a str>,
    pub guest_first_name: &'a str,
    pub property_name: &'a str,
    pub check_in: time::Date,
    pub check_out: time::Date,
    pub same_day: bool,
    pub expires_on: time::Date,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReviewRequestSent {
    pub email: Option<NotificationStatus>,
    pub sms: Option<NotificationStatus>,
}

pub async fn send_review_request(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
) -> ReviewRequestSent {
    let facts = review_facts(ctx, request).await;
    let guest = facts.as_ref().and_then(|facts| facts.guest_user_id);
    let sent = review_request_out::<NoSender, NoSender>(ctx, request, guest, None, None).await;
    notify_review_request(ctx, request, facts.as_ref()).await;
    sent
}

pub async fn send_review_request_with<E: EmailSender, S: SmsSender>(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
    email: &E,
    sms: &S,
) -> ReviewRequestSent {
    let facts = review_facts(ctx, request).await;
    let guest = facts.as_ref().and_then(|facts| facts.guest_user_id);
    let sent =
        review_request_out(ctx, request, guest, Some(email), Some((sms, "EbaarHomes"))).await;
    notify_review_request(ctx, request, facts.as_ref()).await;
    sent
}

async fn review_request_out<E: EmailSender, S: SmsSender>(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
    guest: Option<Uuid>,
    email: Option<&E>,
    sms: Option<(&S, &str)>,
) -> ReviewRequestSent {
    let mut sent = ReviewRequestSent::default();
    if let Some(to) = request.email.filter(|to| !is_placeholder(to))
        && guest_channel_on(
            ctx,
            request.org_id,
            guest,
            Topic::Reviews,
            NotificationChannel::Email,
        )
        .await
    {
        sent.email = Some(send_review_email(ctx, request, to, email).await);
    }
    if let Some(to) = request.sms.filter(|to| is_ghana_mobile(to))
        && guest_channel_on(
            ctx,
            request.org_id,
            guest,
            Topic::Reviews,
            NotificationChannel::Sms,
        )
        .await
    {
        sent.sms = Some(send_review_sms(ctx, request, to, sms).await);
    }
    sent
}

async fn review_facts(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
) -> Option<fanout::Facts> {
    match fanout::reservation_facts(ctx.db, request.org_id, request.reservation_id).await {
        Ok(facts) => facts,
        Err(err) => {
            tracing::error!(error = %err, "the reservation facts of a review request could not be read");
            None
        }
    }
}

async fn notify_review_request(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
    facts: Option<&fanout::Facts>,
) {
    let Some(guest) = facts.and_then(|facts| facts.guest_user_id) else {
        return;
    };
    let emit = Emit {
        org_id: request.org_id,
        event: Event::ReviewRequested,
        entity: request.request_id,
        reservation_id: Some(request.reservation_id),
        vars: Vars {
            reference: facts
                .map(|facts| facts.reference.clone())
                .unwrap_or_default(),
            reservation_id: request.reservation_id.to_string(),
            property_name: request.property_name.to_owned(),
            ..Vars::default()
        },
    };
    fanout::emit(ctx, Recipients::Guest(guest), &emit).await;
}

async fn guest_channel_on(
    ctx: &Context<'_>,
    org_id: Uuid,
    guest: Option<Uuid>,
    topic: Topic,
    channel: NotificationChannel,
) -> bool {
    match guest {
        Some(user) => {
            fanout::channel_on(ctx.db, org_id, user, Audience::Guest, topic, channel).await
        }
        None => true,
    }
}

fn review_url(ctx: &Context<'_>, token: &str) -> Option<String> {
    let web = ctx
        .web_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .or_else(|| ctx.development().then(|| DEV_WEB_URL.to_owned()))?;
    (!web.is_empty()).then(|| format!("{web}/reviews/{token}"))
}

async fn send_review_email<E: EmailSender>(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
    to: &str,
    email: Option<&E>,
) -> NotificationStatus {
    let Some(url) = review_url(ctx, request.token) else {
        tracing::error!("WEB_URL is not set: guest review emails are skipped");
        let message = blank_message(
            request.org_id,
            Some(request.reservation_id),
            NotificationChannel::Email,
            TEMPLATE_REVIEW_REQUEST,
            to,
        );
        return unsent(ctx, &message, NotificationStatus::Skipped, None).await;
    };
    let rendered = templates::review_request(
        request.guest_first_name,
        request.property_name,
        &templates::stay_dates(request.check_in, request.check_out, request.same_day),
        &url,
        &templates::long_date(request.expires_on),
    );
    let message = email_message(
        request.org_id,
        Some(request.reservation_id),
        TEMPLATE_REVIEW_REQUEST,
        to,
        &rendered,
    );
    email_out(ctx, &message, email).await
}

async fn send_review_sms<S: SmsSender>(
    ctx: &Context<'_>,
    request: &ReviewRequestMessage<'_>,
    to: &str,
    sms: Option<(&S, &str)>,
) -> NotificationStatus {
    let Some(url) = review_url(ctx, request.token) else {
        tracing::error!("WEB_URL is not set: guest review SMS messages are skipped");
        let message = blank_message(
            request.org_id,
            Some(request.reservation_id),
            NotificationChannel::Sms,
            TEMPLATE_REVIEW_REQUEST_SMS,
            to,
        );
        return unsent(ctx, &message, NotificationStatus::Skipped, None).await;
    };
    let text = templates::review_request_sms(request.property_name, &url);
    let reference = format!("review-{}", request.request_id.simple());
    let message = sms_message(
        request.org_id,
        Some(request.reservation_id),
        TEMPLATE_REVIEW_REQUEST_SMS,
        to,
        &text,
        &reference,
    );
    sms_out(ctx, &message, sms).await
}

// ---------------------------------------------------------------------------------------------
// Chat: the staff waiting digest and the visitor follow-up (`providers.md` §8.1–§8.3,
// `data-model.md` §10.5.10–11). Chat calls these functions, never this module's repo.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ChatDigestSent {
    pub emails: u32,
    pub sms: u32,
}

pub struct ChatQuote<'a> {
    pub staff_first_name: &'a str,
    pub text: &'a str,
}

pub struct ChatReplyMessage<'a> {
    pub org_id: Uuid,
    pub to: &'a str,
    pub name: &'a str,
    pub quotes: &'a [ChatQuote<'a>],
}

fn delivered(status: NotificationStatus) -> bool {
    !matches!(
        status,
        NotificationStatus::Failed | NotificationStatus::Skipped
    )
}

fn admin_chat_url(ctx: &Context<'_>) -> Option<String> {
    let base = ctx
        .admin_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .or_else(|| ctx.development().then(|| DEV_ADMIN_URL.to_owned()))?;
    Some(format!("{base}/chat"))
}

fn web_chat_url(ctx: &Context<'_>) -> Option<String> {
    let base = ctx
        .web_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .or_else(|| ctx.development().then(|| DEV_WEB_URL.to_owned()))?;
    (!base.is_empty()).then(|| format!("{base}/?chat=open"))
}

async fn send_digest_email<E: EmailSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    rendered: &templates::Rendered,
    email: Option<&E>,
) -> NotificationStatus {
    let message = email_message(org_id, None, TEMPLATE_CHAT_WAITING_STAFF, to, rendered);
    email_out(ctx, &message, email).await
}

async fn send_digest_sms<S: SmsSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    text: &str,
    sms: Option<(&S, &str)>,
) -> NotificationStatus {
    // The hourly gate allows one digest per org per hour, so this reference never names two digests.
    let reference = format!("chat-{}", org_id.simple());
    let message = sms_message(
        org_id,
        None,
        TEMPLATE_CHAT_WAITING_STAFF_SMS,
        to,
        text,
        &reference,
    );
    sms_out(ctx, &message, sms).await
}

pub async fn send_chat_waiting_digest(
    ctx: &Context<'_>,
    org_id: Uuid,
    count: i64,
    oldest_wait: time::Duration,
    sms: bool,
) -> ChatDigestSent {
    notify_chat_waiting(ctx, org_id, count, oldest_wait).await;
    let Some(chat_url) = admin_chat_url(ctx) else {
        tracing::error!("ADMIN_URL is not set: chat digest emails are skipped");
        return ChatDigestSent::default();
    };
    let recipients =
        match repo::staff_recipients_with_phone(ctx.db, org_id, &CHAT_DIGEST_ROLES).await {
            Ok(recipients) => recipients,
            Err(err) => {
                tracing::error!(error = %err, "could not read the chat digest recipients");
                return ChatDigestSent::default();
            }
        };
    let rendered = templates::chat_waiting_staff(count, oldest_wait, &chat_url);
    let text = templates::chat_waiting_staff_sms(count, &chat_url);
    let mut sent = ChatDigestSent::default();
    for recipient in &recipients {
        if let Some(to) = recipient.email.as_deref()
            && staff_chat_on(ctx, org_id, recipient.user_id, NotificationChannel::Email).await
        {
            let status = send_digest_email::<NoSender>(ctx, org_id, to, &rendered, None).await;
            if delivered(status) {
                sent.emails += 1;
            }
        }
        if sms
            && let Some(to) = recipient.phone.as_deref()
            && staff_chat_on(ctx, org_id, recipient.user_id, NotificationChannel::Sms).await
        {
            let status = send_digest_sms::<NoSender>(ctx, org_id, to, &text, None).await;
            if delivered(status) {
                sent.sms += 1;
            }
        }
    }
    sent
}

pub async fn send_chat_waiting_digest_with<E: EmailSender, S: SmsSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    count: i64,
    oldest_wait: time::Duration,
    sms: bool,
    email: &E,
    sms_sender: &S,
) -> ChatDigestSent {
    notify_chat_waiting(ctx, org_id, count, oldest_wait).await;
    let Some(chat_url) = admin_chat_url(ctx) else {
        tracing::error!("ADMIN_URL is not set: chat digest emails are skipped");
        return ChatDigestSent::default();
    };
    let recipients =
        match repo::staff_recipients_with_phone(ctx.db, org_id, &CHAT_DIGEST_ROLES).await {
            Ok(recipients) => recipients,
            Err(err) => {
                tracing::error!(error = %err, "could not read the chat digest recipients");
                return ChatDigestSent::default();
            }
        };
    let rendered = templates::chat_waiting_staff(count, oldest_wait, &chat_url);
    let text = templates::chat_waiting_staff_sms(count, &chat_url);
    let mut sent = ChatDigestSent::default();
    for recipient in &recipients {
        if let Some(to) = recipient.email.as_deref()
            && staff_chat_on(ctx, org_id, recipient.user_id, NotificationChannel::Email).await
        {
            let status = send_digest_email(ctx, org_id, to, &rendered, Some(email)).await;
            if delivered(status) {
                sent.emails += 1;
            }
        }
        if sms
            && let Some(to) = recipient.phone.as_deref()
            && staff_chat_on(ctx, org_id, recipient.user_id, NotificationChannel::Sms).await
        {
            let status =
                send_digest_sms(ctx, org_id, to, &text, Some((sms_sender, "EbaarHomes"))).await;
            if delivered(status) {
                sent.sms += 1;
            }
        }
    }
    sent
}

pub async fn send_chat_reply_visitor(
    ctx: &Context<'_>,
    message: &ChatReplyMessage<'_>,
) -> NotificationStatus {
    send_chat_reply_with::<NoSender>(ctx, message, None).await
}

pub async fn send_chat_reply_visitor_with<E: EmailSender>(
    ctx: &Context<'_>,
    message: &ChatReplyMessage<'_>,
    email: &E,
) -> NotificationStatus {
    send_chat_reply_with(ctx, message, Some(email)).await
}

async fn send_chat_reply_with<E: EmailSender>(
    ctx: &Context<'_>,
    message: &ChatReplyMessage<'_>,
    email: Option<&E>,
) -> NotificationStatus {
    if is_placeholder(message.to) {
        let blank = blank_message(
            message.org_id,
            None,
            NotificationChannel::Email,
            TEMPLATE_CHAT_REPLY_VISITOR,
            message.to,
        );
        return unsent(ctx, &blank, NotificationStatus::Skipped, None).await;
    }
    let Some(url) = web_chat_url(ctx) else {
        tracing::error!("WEB_URL is not set: chat reply emails are skipped");
        let blank = blank_message(
            message.org_id,
            None,
            NotificationChannel::Email,
            TEMPLATE_CHAT_REPLY_VISITOR,
            message.to,
        );
        return unsent(ctx, &blank, NotificationStatus::Skipped, None).await;
    };
    let quotes: Vec<(&str, &str)> = message
        .quotes
        .iter()
        .map(|quote| (quote.staff_first_name, quote.text))
        .collect();
    let rendered = templates::chat_reply_visitor(message.name, &quotes, &url);
    let outgoing = email_message(
        message.org_id,
        None,
        TEMPLATE_CHAT_REPLY_VISITOR,
        message.to,
        &rendered,
    );
    email_out(ctx, &outgoing, email).await
}

const TICK_BUDGET_ERROR: &str = "the send did not finish inside the tick budget";

pub async fn record_chat_reply_email_timeout(ctx: &Context<'_>, org_id: Uuid, to: &str) {
    dispatch::record_cut_off(
        ctx,
        org_id,
        TEMPLATE_CHAT_REPLY_VISITOR,
        NotificationChannel::Email,
        to,
        TICK_BUDGET_ERROR,
    )
    .await;
}

pub async fn record_chat_reply_sms_timeout(ctx: &Context<'_>, org_id: Uuid, to: &str) {
    dispatch::record_cut_off(
        ctx,
        org_id,
        TEMPLATE_CHAT_REPLY_VISITOR_SMS,
        NotificationChannel::Sms,
        to,
        TICK_BUDGET_ERROR,
    )
    .await;
}

pub async fn send_chat_reply_visitor_sms(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
) -> NotificationStatus {
    chat_reply_sms_with::<NoSender>(ctx, org_id, to, None).await
}

pub async fn send_chat_reply_visitor_sms_with<S: SmsSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    sms: &S,
) -> NotificationStatus {
    chat_reply_sms_with(ctx, org_id, to, Some((sms, "EbaarHomes"))).await
}

async fn chat_reply_sms_with<S: SmsSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    sms: Option<(&S, &str)>,
) -> NotificationStatus {
    match chat_sms_gate(ctx, org_id, to).await {
        Ok(text) => send_chat_reply_sms(ctx, org_id, to, &text, sms).await,
        Err(status) => status,
    }
}

async fn chat_sms_gate(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
) -> Result<String, NotificationStatus> {
    if !is_ghana_mobile_strict(to) {
        return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.country").await);
    }
    let Some(open_url) = web_chat_url(ctx) else {
        tracing::error!("WEB_URL is not set: chat reply texts are skipped");
        return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.web_url").await);
    };
    let hash = match repo::recipient_hash(ctx.db, ctx.pepper, to).await {
        Ok(hash) => hash,
        Err(err) => {
            tracing::error!(error = %err, "could not hash the chat reply SMS recipient");
            return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.hash").await);
        }
    };
    let window = match repo::chat_sms_window(ctx.db, org_id, &hash).await {
        Ok(window) => window,
        Err(err) => {
            tracing::error!(error = %err, "could not count the chat reply SMS caps");
            return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.cap").await);
        }
    };
    // The org id only: never the number, the text or a conversation (`data-model.md` §10.5.11).
    if window.recipient >= CHAT_SMS_PER_RECIPIENT {
        tracing::error!(org_id = %org_id, "chat visitor SMS cap reached for a number");
        return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.cap").await);
    }
    if window.org >= CHAT_SMS_PER_ORG {
        tracing::error!(org_id = %org_id, "chat visitor SMS daily cap reached");
        return Err(record_chat_sms_skipped(ctx, org_id, to, "sms.cap").await);
    }
    Ok(templates::chat_reply_visitor_sms(&open_url))
}

async fn send_chat_reply_sms<S: SmsSender>(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    text: &str,
    sms: Option<(&S, &str)>,
) -> NotificationStatus {
    let reference = format!("chat-visitor-{}", Uuid::new_v4().simple());
    let message = sms_message(
        org_id,
        None,
        TEMPLATE_CHAT_REPLY_VISITOR_SMS,
        to,
        text,
        &reference,
    );
    sms_out(ctx, &message, sms).await
}

async fn record_chat_sms_skipped(
    ctx: &Context<'_>,
    org_id: Uuid,
    to: &str,
    reason: &str,
) -> NotificationStatus {
    let masked = mask_phone(to);
    let written = async {
        let hash = repo::recipient_hash(ctx.db, ctx.pepper, to).await?;
        repo::insert(
            ctx.db,
            &NewLog {
                org_id,
                channel: NotificationChannel::Sms,
                provider: Via::Log.label(),
                template: TEMPLATE_CHAT_REPLY_VISITOR_SMS,
                recipient_masked: &masked,
                recipient_hash: &hash,
                reservation_id: None,
                status: NotificationStatus::Skipped,
                test: false,
            },
            None,
            Some(reason),
        )
        .await
    };
    if let Err(err) = written.await {
        tracing::error!(error = %err, template = TEMPLATE_CHAT_REPLY_VISITOR_SMS, "could not write a notification log row");
    }
    NotificationStatus::Skipped
}
