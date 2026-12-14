use super::inbox::{Audience, carries_contact_detail, valid_link_path};
use super::preferences::Topic;

pub const PUSH_BODY_CHARS: usize = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    BookingRequested,
    BookingConfirmed,
    BookingDeclined,
    BookingCancelled,
    BookingQuoteReady,
    PaymentReceived,
    ReviewRequested,
    ChatReply,
    StaffBookingRequested,
    StaffBookingCancelled,
    StaffPaymentReceived,
    StaffReviewSubmitted,
    StaffChatWaiting,
    StaffSmsBalanceLow,
    StaffSenderIdUpdated,
}

const BOOKING_ROLES: &[&str] = &["owner", "admin", "manager", "support"];
const PAYMENT_ROLES: &[&str] = &["owner", "admin", "manager"];
const OWNER_ROLES: &[&str] = &["owner"];

impl Event {
    pub const ALL: [Self; 15] = [
        Self::BookingRequested,
        Self::BookingConfirmed,
        Self::BookingDeclined,
        Self::BookingCancelled,
        Self::BookingQuoteReady,
        Self::PaymentReceived,
        Self::ReviewRequested,
        Self::ChatReply,
        Self::StaffBookingRequested,
        Self::StaffBookingCancelled,
        Self::StaffPaymentReceived,
        Self::StaffReviewSubmitted,
        Self::StaffChatWaiting,
        Self::StaffSmsBalanceLow,
        Self::StaffSenderIdUpdated,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BookingRequested => "booking.requested",
            Self::BookingConfirmed => "booking.confirmed",
            Self::BookingDeclined => "booking.declined",
            Self::BookingCancelled => "booking.cancelled",
            Self::BookingQuoteReady => "booking.quote_ready",
            Self::PaymentReceived => "payment.received",
            Self::ReviewRequested => "review.requested",
            Self::ChatReply => "chat.reply",
            Self::StaffBookingRequested => "staff.booking_requested",
            Self::StaffBookingCancelled => "staff.booking_cancelled",
            Self::StaffPaymentReceived => "staff.payment_received",
            Self::StaffReviewSubmitted => "staff.review_submitted",
            Self::StaffChatWaiting => "staff.chat_waiting",
            Self::StaffSmsBalanceLow => "staff.sms_balance_low",
            Self::StaffSenderIdUpdated => "staff.sender_id_updated",
        }
    }

    #[must_use]
    pub const fn topic(self) -> Topic {
        match self {
            Self::BookingRequested
            | Self::BookingConfirmed
            | Self::BookingDeclined
            | Self::BookingCancelled
            | Self::StaffBookingRequested
            | Self::StaffBookingCancelled => Topic::Bookings,
            Self::BookingQuoteReady | Self::PaymentReceived | Self::StaffPaymentReceived => {
                Topic::Payments
            }
            Self::ReviewRequested | Self::StaffReviewSubmitted => Topic::Reviews,
            Self::ChatReply | Self::StaffChatWaiting => Topic::Chat,
            Self::StaffSmsBalanceLow | Self::StaffSenderIdUpdated => Topic::Account,
        }
    }

    #[must_use]
    pub const fn audience(self) -> Audience {
        match self {
            Self::BookingRequested
            | Self::BookingConfirmed
            | Self::BookingDeclined
            | Self::BookingCancelled
            | Self::BookingQuoteReady
            | Self::PaymentReceived
            | Self::ReviewRequested
            | Self::ChatReply => Audience::Guest,
            _ => Audience::Staff,
        }
    }

    #[must_use]
    pub const fn staff_roles(self) -> &'static [&'static str] {
        match self {
            Self::StaffBookingRequested
            | Self::StaffBookingCancelled
            | Self::StaffReviewSubmitted
            | Self::StaffChatWaiting => BOOKING_ROLES,
            Self::StaffPaymentReceived => PAYMENT_ROLES,
            Self::StaffSmsBalanceLow | Self::StaffSenderIdUpdated => OWNER_ROLES,
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vars {
    pub reference: String,
    pub reservation_id: String,
    pub property_name: String,
    pub stay_dates: String,
    pub hold_hours: String,
    pub guest_count: String,
    pub cancelled_by: String,
    pub payment_due: bool,
    pub amount: String,
    pub rating: String,
    pub count: String,
    pub oldest_wait: String,
    pub balance: String,
    pub currency: String,
    pub sender_name: String,
    pub sender_status: String,
    pub rejection_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub title: String,
    pub body: String,
    pub link_path: String,
    pub push_body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    ContactDetail,
    LinkPath,
}

pub fn render(event: Event, vars: &Vars) -> Result<Rendered, RenderError> {
    let property = vars.property_name.as_str();
    let stay = vars.stay_dates.as_str();
    let reference = vars.reference.as_str();
    let bookings = format!("/bookings/{reference}");
    let reservation = format!("/reservations/{}", vars.reservation_id);
    // (title, body, link, push body override)
    let (title, body, link, push): (String, String, String, Option<String>) = match event {
        Event::BookingRequested => (
            format!("Request {reference} received"),
            format!(
                "We reply within {} hours about {property}.",
                vars.hold_hours
            ),
            bookings,
            None,
        ),
        Event::BookingConfirmed => (
            format!("Booking {reference} is confirmed"),
            if vars.payment_due {
                format!("{property}, {stay}. Pay to secure your stay.")
            } else {
                format!("{property}, {stay}.")
            },
            bookings,
            None,
        ),
        Event::BookingDeclined => (
            format!("We could not confirm {reference}"),
            format!("See the details for {property}."),
            bookings,
            None,
        ),
        Event::BookingCancelled => (
            format!("Booking {reference} is cancelled"),
            format!("{property}, {stay}."),
            bookings,
            None,
        ),
        Event::BookingQuoteReady => (
            format!("Your extras for {reference} are priced"),
            "Check the new total and pay to secure your stay.".to_owned(),
            bookings,
            None,
        ),
        Event::PaymentReceived => (
            format!("Payment received for {reference}"),
            format!("Thank you. Your stay at {property} is paid."),
            bookings,
            None,
        ),
        Event::ReviewRequested => (
            format!("How was {property}?"),
            "Tell us about your stay. The link is in your email.".to_owned(),
            bookings,
            None,
        ),
        Event::ChatReply => (
            "Ebaar Homes replied".to_owned(),
            "Open the chat to read the reply.".to_owned(),
            "/?chat=open".to_owned(),
            None,
        ),
        Event::StaffBookingRequested => (
            format!("New booking request {reference}"),
            format!("{property}, {stay}, {} guests.", vars.guest_count),
            reservation,
            None,
        ),
        Event::StaffBookingCancelled => (
            format!("Booking {reference} was cancelled"),
            if vars.cancelled_by.is_empty() {
                format!("{property}, {stay}.")
            } else {
                format!("{property}, {stay}. Cancelled by {}.", vars.cancelled_by)
            },
            reservation,
            None,
        ),
        Event::StaffPaymentReceived => (
            format!("Payment received for {reference}"),
            format!("{} for {property}.", vars.amount),
            reservation,
            // An amount never reaches a push (AGENTS.md section 7): the push names the property only.
            Some(format!("{property}.")),
        ),
        Event::StaffReviewSubmitted => (
            format!("New {}-star review", vars.rating),
            format!("{property}."),
            "/reviews".to_owned(),
            None,
        ),
        Event::StaffChatWaiting => (
            format!("{} chat(s) waiting", vars.count),
            format!("The oldest has waited {}.", vars.oldest_wait),
            "/chat".to_owned(),
            None,
        ),
        Event::StaffSmsBalanceLow => (
            "SMS balance is low".to_owned(),
            format!(
                "AppStract balance is {} {}. Top up to keep texts going.",
                vars.balance, vars.currency
            ),
            "/settings/integrations".to_owned(),
            // The balance is an amount: the push keeps the call to action only.
            Some("Top up to keep texts going.".to_owned()),
        ),
        Event::StaffSenderIdUpdated => (
            format!("Sender ID {} is {}", vars.sender_name, vars.sender_status),
            vars.rejection_reason.clone(),
            "/settings/integrations".to_owned(),
            None,
        ),
    };
    for text in [title.as_str(), body.as_str(), push.as_deref().unwrap_or("")] {
        if carries_contact_detail(text) {
            return Err(RenderError::ContactDetail);
        }
    }
    if !valid_link_path(&link) {
        return Err(RenderError::LinkPath);
    }
    // A push needs a body of one to 140 characters: an empty body is pushed as its title.
    let push_body = match push {
        Some(text) => Some(cut(&text, PUSH_BODY_CHARS)),
        None if body.is_empty() => Some(cut(&title, PUSH_BODY_CHARS)),
        None => Some(cut(&body, PUSH_BODY_CHARS)),
    };
    Ok(Rendered {
        title,
        body,
        link_path: link,
        push_body,
    })
}

#[must_use]
pub fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[must_use]
pub fn money(minor: i64, currency: &str) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{currency} {grouped}.{:02}", abs % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vars {
        Vars {
            reference: "EB-7K2P9Q".to_owned(),
            reservation_id: "6f1c2d3e-4a5b-4c6d-8e7f-901112131415".to_owned(),
            property_name: "Labadi Garden Flat".to_owned(),
            stay_dates: "12–15 Dec 2026".to_owned(),
            hold_hours: "24".to_owned(),
            guest_count: "2".to_owned(),
            ..Vars::default()
        }
    }

    #[test]
    fn the_catalogue_names_and_topics_match_the_contract() {
        assert_eq!(Event::ALL.len(), 15);
        assert_eq!(Event::BookingRequested.name(), "booking.requested");
        assert_eq!(
            Event::StaffSenderIdUpdated.name(),
            "staff.sender_id_updated"
        );
        assert_eq!(Event::BookingQuoteReady.topic(), Topic::Payments);
        assert_eq!(Event::StaffSmsBalanceLow.topic(), Topic::Account);
        assert_eq!(Event::ChatReply.audience(), Audience::Guest);
        assert_eq!(Event::StaffChatWaiting.audience(), Audience::Staff);
    }

    #[test]
    fn support_is_not_a_payment_or_account_recipient() {
        assert!(
            !Event::StaffPaymentReceived
                .staff_roles()
                .contains(&"support")
        );
        assert!(!Event::StaffSmsBalanceLow.staff_roles().contains(&"support"));
        assert!(
            !Event::StaffSenderIdUpdated
                .staff_roles()
                .contains(&"support")
        );
        assert!(
            Event::StaffBookingRequested
                .staff_roles()
                .contains(&"support")
        );
    }

    #[test]
    fn a_booking_text_follows_the_catalogue() {
        let rendered = render(Event::BookingRequested, &vars()).expect("renders");
        assert_eq!(rendered.title, "Request EB-7K2P9Q received");
        assert_eq!(
            rendered.body,
            "We reply within 24 hours about Labadi Garden Flat."
        );
        assert_eq!(rendered.link_path, "/bookings/EB-7K2P9Q");
        assert_eq!(rendered.push_body.as_deref(), Some(rendered.body.as_str()));
    }

    #[test]
    fn a_confirmed_booking_asks_for_payment_only_when_it_is_due() {
        let due = Vars {
            payment_due: true,
            ..vars()
        };
        assert!(
            render(Event::BookingConfirmed, &due)
                .expect("renders")
                .body
                .ends_with("Pay to secure your stay.")
        );
        assert_eq!(
            render(Event::BookingConfirmed, &vars())
                .expect("renders")
                .body,
            "Labadi Garden Flat, 12–15 Dec 2026."
        );
    }

    #[test]
    fn an_amount_is_grouped_with_two_decimals() {
        assert_eq!(money(285_000, "GHS"), "GHS 2,850.00");
        assert_eq!(money(5, "GHS"), "GHS 0.05");
        assert_eq!(money(123_456_789, "GHS"), "GHS 1,234,567.89");
    }

    #[test]
    fn a_payment_push_names_the_property_and_no_amount() {
        let staff = Vars {
            amount: "GHS 2,850.00".to_owned(),
            ..vars()
        };
        let rendered = render(Event::StaffPaymentReceived, &staff).expect("renders");
        assert_eq!(rendered.body, "GHS 2,850.00 for Labadi Garden Flat.");
        assert_eq!(rendered.push_body.as_deref(), Some("Labadi Garden Flat."));
    }

    #[test]
    fn an_empty_body_is_pushed_as_its_title() {
        let sender = Vars {
            sender_name: "EbaarHomes".to_owned(),
            sender_status: "approved".to_owned(),
            ..vars()
        };
        let rendered = render(Event::StaffSenderIdUpdated, &sender).expect("renders");
        assert_eq!(rendered.body, "");
        assert_eq!(
            rendered.push_body.as_deref(),
            Some("Sender ID EbaarHomes is approved")
        );
    }

    #[test]
    fn a_push_body_is_cut_to_140_characters() {
        let long = Vars {
            property_name: "P".repeat(300),
            ..vars()
        };
        let rendered = render(Event::PaymentReceived, &long).expect("renders");
        assert_eq!(
            rendered.push_body.expect("pushed").chars().count(),
            PUSH_BODY_CHARS
        );
    }
}
