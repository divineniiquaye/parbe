const PAPER: &str = "#FBF7F0";
const INK: &str = "#2A1D15";
const SLATE: &str = "#4E3F33";
const CLAY: &str = "#7E4A2C";
const TERRACOTTA: &str = "#BC805A";

const GSM7_BASIC: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    SignIn,
    EmailVerification,
    PhoneVerification,
    PasswordReset,
}

impl Purpose {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "sign-in" => Some(Self::SignIn),
            "email-verification" => Some(Self::EmailVerification),
            "phone-verification" => Some(Self::PhoneVerification),
            "password-reset" => Some(Self::PasswordReset),
            _ => None,
        }
    }

    #[must_use]
    pub fn phrase(self) -> &'static str {
        match self {
            Self::SignIn => "sign in",
            Self::EmailVerification => "confirm your email",
            Self::PhoneVerification => "confirm your phone number",
            Self::PasswordReset => "reset your password",
        }
    }
}

#[must_use]
pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[must_use]
pub fn is_gsm7(text: &str) -> bool {
    text.chars().all(|c| GSM7_BASIC.contains(c))
}

#[must_use]
pub fn gsm7_safe(text: &str) -> String {
    text.chars()
        .map(|c| if GSM7_BASIC.contains(c) { c } else { '?' })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct Stay<'a> {
    pub reference: &'a str,
    pub property_name: &'a str,
    pub check_in: &'a str,
    pub check_out: &'a str,
}

struct Mail {
    subject: String,
    text: Vec<String>,
    html: String,
}

impl Mail {
    fn new(subject: &str) -> Self {
        Self {
            subject: subject.to_owned(),
            text: Vec::new(),
            html: String::new(),
        }
    }

    fn para(&mut self, line: &str) {
        self.text.push(line.to_owned());
        self.html.push_str(&format!(
            "<p style=\"margin:0 0 16px;color:{SLATE}\">{}</p>",
            escape_html(line)
        ));
    }

    fn code(&mut self, label: &str, code: &str) {
        self.text.push(format!("{label}: {code}"));
        self.html.push_str(&format!(
            "<p style=\"margin:0 0 16px;color:{SLATE}\">{}<br><strong style=\"display:inline-block;margin-top:8px;font-size:28px;letter-spacing:0.2em;color:{INK}\">{}</strong></p>",
            escape_html(label),
            escape_html(code)
        ));
    }

    fn rows(&mut self, rows: &[(&str, String)]) {
        let mut html = String::from(
            "<table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" style=\"margin:0 0 16px;font-size:15px\">",
        );
        for (label, value) in rows {
            self.text.push(format!("{label}: {value}"));
            html.push_str(&format!(
                "<tr><td style=\"padding:4px 16px 4px 0;color:{SLATE}\">{}</td><td style=\"padding:4px 0;color:{INK}\">{}</td></tr>",
                escape_html(label),
                escape_html(value)
            ));
        }
        html.push_str("</table>");
        self.html.push_str(&html);
    }

    fn button(&mut self, label: &str, url: &str) {
        self.text.push(format!("{label}: {url}"));
        self.html.push_str(&format!(
            "<p style=\"margin:8px 0 24px\"><a href=\"{}\" style=\"display:inline-block;padding:12px 20px;background:{CLAY};color:{PAPER};text-decoration:none;border-radius:4px\">{}</a></p>",
            escape_html(url),
            escape_html(label)
        ));
    }

    fn finish(self) -> Rendered {
        let body = self.html;
        let html = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title></head><body style=\"margin:0;padding:0;background:{PAPER}\"><table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"background:{PAPER}\"><tr><td style=\"padding:24px 16px\"><table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"max-width:560px;margin:0 auto;font-family:Inter,Arial,sans-serif;font-size:16px;line-height:1.5\"><tr><td style=\"padding-bottom:16px\"><div style=\"font-family:Anton,Impact,sans-serif;font-size:28px;text-transform:uppercase;color:{INK}\">Ebaar Homes</div><div style=\"width:48px;height:3px;background:{TERRACOTTA};margin-top:8px\"></div></td></tr><tr><td>{body}</td></tr><tr><td style=\"padding-top:24px;font-size:13px;color:{SLATE}\">Ebaar Homes Limited. You are receiving this because of something you did on our website or in our staff portal.</td></tr></table></td></tr></table></body></html>",
            title = escape_html(&self.subject),
        );
        Rendered {
            subject: self.subject,
            html,
            text: self.text.join("\n"),
        }
    }
}

#[must_use]
pub fn otp_email(code: &str, minutes: u32, purpose: Purpose) -> Rendered {
    let mut mail = Mail::new("Your Ebaar Homes code");
    mail.code("Your code", code);
    mail.para(&format!(
        "Enter it to {} within {minutes} minutes. Do not share it with anyone.",
        purpose.phrase()
    ));
    mail.para("If you did not ask for this code, you can ignore this email.");
    mail.finish()
}

#[must_use]
pub fn booking_requested_guest(
    stay: &Stay<'_>,
    nights: u32,
    guest_count: u32,
    total: &str,
    hold_hours: u32,
    booking_url: &str,
) -> Rendered {
    let mut mail = Mail::new(&format!("We received your request {}", stay.reference));
    mail.para("Thank you for your request. We are holding these dates while our team reviews it.");
    mail.rows(&[
        ("Reference", stay.reference.to_owned()),
        ("Home", stay.property_name.to_owned()),
        ("Check-in", stay.check_in.to_owned()),
        ("Check-out", stay.check_out.to_owned()),
        ("Nights", nights.to_string()),
        ("Guests", guest_count.to_string()),
        ("Total", total.to_owned()),
    ]);
    mail.para(&format!(
        "We reply within {hold_hours} hours. Follow your request here."
    ));
    mail.button("View your booking", booking_url);
    mail.finish()
}

#[must_use]
pub fn booking_requested_staff(
    stay: &Stay<'_>,
    nights: u32,
    guest_name: &str,
    guest_count: u32,
    admin_url: &str,
) -> Rendered {
    let mut mail = Mail::new(&format!("New booking request {}", stay.reference));
    mail.para("A guest has requested dates. The dates are held until you confirm or decline.");
    mail.rows(&[
        ("Reference", stay.reference.to_owned()),
        ("Home", stay.property_name.to_owned()),
        ("Guest", guest_name.to_owned()),
        ("Check-in", stay.check_in.to_owned()),
        ("Check-out", stay.check_out.to_owned()),
        ("Nights", nights.to_string()),
        ("Guests", guest_count.to_string()),
    ]);
    mail.button("Review the request", admin_url);
    mail.finish()
}

#[must_use]
pub fn booking_confirmed(
    stay: &Stay<'_>,
    check_in_time: &str,
    check_out_time: &str,
    address_line1: &str,
    city: &str,
    booking_url: &str,
    payment_note: &str,
) -> Rendered {
    let mut mail = Mail::new(&format!("Booking {} is confirmed", stay.reference));
    mail.para("Your stay is confirmed.");
    mail.rows(&[
        ("Reference", stay.reference.to_owned()),
        ("Home", stay.property_name.to_owned()),
        (
            "Check-in",
            format!("{} from {check_in_time}", stay.check_in),
        ),
        (
            "Check-out",
            format!("{} by {check_out_time}", stay.check_out),
        ),
        ("Address", format!("{address_line1}, {city}")),
    ]);
    if !payment_note.is_empty() {
        mail.para(payment_note);
    }
    mail.button("View your booking", booking_url);
    mail.finish()
}

#[must_use]
pub fn booking_declined(stay: &Stay<'_>, reason: &str, homes_url: &str) -> Rendered {
    let mut mail = Mail::new(&format!("Booking {} was not confirmed", stay.reference));
    mail.para("We could not confirm this request.");
    mail.rows(&[
        ("Reference", stay.reference.to_owned()),
        ("Home", stay.property_name.to_owned()),
        ("Check-in", stay.check_in.to_owned()),
        ("Check-out", stay.check_out.to_owned()),
        ("Reason", reason.to_owned()),
    ]);
    mail.button("Browse other homes", homes_url);
    mail.finish()
}

#[must_use]
pub fn booking_cancelled(stay: &Stay<'_>, cancelled_by: &str) -> Rendered {
    let mut mail = Mail::new(&format!("Booking {} was cancelled", stay.reference));
    mail.para(&format!(
        "This booking was cancelled by the {cancelled_by}."
    ));
    mail.rows(&[
        ("Reference", stay.reference.to_owned()),
        ("Home", stay.property_name.to_owned()),
        ("Check-in", stay.check_in.to_owned()),
        ("Check-out", stay.check_out.to_owned()),
    ]);
    mail.finish()
}

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[must_use]
pub fn long_date(date: time::Date) -> String {
    format!(
        "{} {} {}",
        date.day(),
        MONTH_NAMES[usize::from(u8::from(date.month())) - 1],
        date.year()
    )
}

#[must_use]
pub fn stay_dates(check_in: time::Date, check_out: time::Date, same_day: bool) -> String {
    if same_day || check_in == check_out {
        return long_date(check_in);
    }
    if check_in.year() == check_out.year() && check_in.month() == check_out.month() {
        return format!(
            "{}–{} {} {}",
            check_in.day(),
            check_out.day(),
            MONTH_NAMES[usize::from(u8::from(check_in.month())) - 1],
            check_in.year()
        );
    }
    format!("{} – {}", long_date(check_in), long_date(check_out))
}

#[must_use]
pub fn review_request(
    first_name: &str,
    property_name: &str,
    stay_dates: &str,
    review_url: &str,
    expiry_date: &str,
) -> Rendered {
    let mut mail = Mail::new(&format!("How was your stay at {property_name}?"));
    mail.para(&format!("Hello {first_name},"));
    mail.para(&format!(
        "Thank you for staying at {property_name} ({stay_dates})."
    ));
    mail.para(
        "Would you tell us how it went? It takes two minutes, and your review helps other guests choose.",
    );
    mail.button("Leave a review", review_url);
    mail.para(&format!(
        "The link works once and expires on {expiry_date}. You do not need to sign in."
    ));
    mail.finish()
}

const REVIEW_SMS_PROPERTY_CHARS: usize = 30;

#[must_use]
pub fn review_request_sms(property_name: &str, review_url: &str) -> String {
    let name: String = if property_name.chars().count() > REVIEW_SMS_PROPERTY_CHARS {
        property_name
            .chars()
            .take(REVIEW_SMS_PROPERTY_CHARS - 3)
            .chain("...".chars())
            .collect()
    } else {
        property_name.to_owned()
    };
    gsm7_safe(&format!(
        "Ebaar Homes: thank you for staying at {name}. Tell us how it went: {review_url}"
    ))
}

#[must_use]
pub fn staff_invitation_sms(org_name: &str, role_label: &str, sign_in_url: &str) -> String {
    format!(
        "{org_name}: you are invited to join the team as {role_label}. Sign in at {sign_in_url} with this number."
    )
}

#[must_use]
pub fn staff_invitation(org_name: &str, role_label: &str, sign_up_url: &str) -> Rendered {
    let mut mail = Mail::new(&format!("You are invited to join {org_name}"));
    mail.para(&format!(
        "You have been invited to join {org_name} as {role_label}."
    ));
    mail.para(
        "Sign up with this email address to accept. Your invitation appears once you sign in.",
    );
    mail.button("Accept the invitation", sign_up_url);
    mail.finish()
}

#[must_use]
pub fn otp_sms(code: &str, minutes: u32) -> String {
    gsm7_safe(&format!(
        "Your Ebaar Homes code is {code}. It expires in {minutes} minutes. Do not share it."
    ))
}

#[must_use]
pub fn booking_requested_sms(
    reference: &str,
    property_name: &str,
    check_in: &str,
    check_out: &str,
    hold_hours: u32,
) -> String {
    gsm7_safe(&format!(
        "Ebaar Homes: request {reference} for {property_name}, {check_in} to {check_out}, received. We reply within {hold_hours} hours."
    ))
}

#[must_use]
pub fn booking_confirmed_sms(
    reference: &str,
    property_name: &str,
    check_in: &str,
    check_in_time: &str,
    short_url: &str,
) -> String {
    gsm7_safe(&format!(
        "Ebaar Homes: booking {reference} is confirmed. Pay from {short_url} to secure {property_name}, check-in {check_in} from {check_in_time}."
    ))
}

#[must_use]
pub fn booking_declined_sms(reference: &str, short_url: &str) -> String {
    gsm7_safe(&format!(
        "Ebaar Homes: we could not confirm request {reference}. Details by email or at {short_url}"
    ))
}

#[must_use]
pub fn wait_text(wait: time::Duration) -> String {
    let total_minutes = wait.whole_seconds().max(0) / 60;
    let days = total_minutes / (24 * 60);
    let hours = (total_minutes % (24 * 60)) / 60;
    let minutes = total_minutes % 60;
    let mut parts: Vec<String> = Vec::with_capacity(3);
    if days > 0 {
        parts.push(format!("{days} {}", if days == 1 { "day" } else { "days" }));
    }
    if hours > 0 {
        parts.push(format!(
            "{hours} {}",
            if hours == 1 { "hour" } else { "hours" }
        ));
    }
    if minutes > 0 || parts.is_empty() {
        parts.push(format!(
            "{minutes} {}",
            if minutes == 1 { "minute" } else { "minutes" }
        ));
    }
    parts.join(" ")
}

#[must_use]
pub fn chat_waiting_staff(count: i64, oldest_wait: time::Duration, chat_url: &str) -> Rendered {
    let subject = if count == 1 {
        "1 chat message waiting for a reply".to_owned()
    } else {
        format!("{count} chat messages waiting for a reply")
    };
    let waited = wait_text(oldest_wait);
    let mut mail = Mail::new(&subject);
    if count == 1 {
        mail.para(&format!(
            "1 conversation on the Ebaar Homes website chat has waited more than an hour for a \
             reply. The oldest has waited {waited}."
        ));
    } else {
        mail.para(&format!(
            "{count} conversations on the Ebaar Homes website chat have waited more than an hour \
             for a reply. The oldest has waited {waited}."
        ));
    }
    mail.button("Open the chat inbox", chat_url);
    mail.para("You get this because you can reply to website chats.");
    mail.finish()
}

#[must_use]
pub fn chat_waiting_staff_sms(count: i64, chat_url: &str) -> String {
    let chats = if count == 1 {
        "1 website chat waiting over an hour".to_owned()
    } else {
        format!("{count} website chats waiting over an hour")
    };
    gsm7_safe(&format!("Ebaar Homes: {chats}. Reply at {chat_url}"))
}

#[must_use]
pub fn chat_reply_visitor_sms(open_url: &str) -> String {
    gsm7_safe(&format!(
        "Ebaar Homes replied to your chat message. Open {open_url} on the same device to read it."
    ))
}

pub const CHAT_QUOTE_CHARS: usize = 500;

#[must_use]
pub fn chat_reply_visitor(name: &str, quotes: &[(&str, &str)], url: &str) -> Rendered {
    let mut mail = Mail::new("Ebaar Homes replied to your message");
    mail.para(&format!("Hello {name},"));
    mail.para("We replied to your message on the Ebaar Homes website:");
    for (first_name, text) in quotes {
        let cut: String = text.chars().take(CHAT_QUOTE_CHARS).collect();
        mail.para(&format!("{first_name}: {cut}"));
    }
    mail.button("Continue the conversation", url);
    mail.para("If you did not write to us, you can ignore this email.");
    mail.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "<script>alert('x')</script>";

    fn stay() -> Stay<'static> {
        Stay {
            reference: "EB-7K3Q9P",
            property_name: "Osu Garden Flat",
            check_in: "2026-12-10",
            check_out: "2026-12-13",
        }
    }

    #[test]
    fn escaping_covers_the_five_html_characters() {
        assert_eq!(
            escape_html(SCRIPT),
            "&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"
        );
        assert_eq!(escape_html("a & \"b\""), "a &amp; &quot;b&quot;");
    }

    #[test]
    fn a_guest_name_with_script_is_escaped_in_the_staff_email() {
        let mail = booking_requested_staff(&stay(), 3, SCRIPT, 2, "https://app.example/x");

        assert!(!mail.html.contains("<script>"), "{}", mail.html);
        assert!(mail.html.contains("&lt;script&gt;"), "{}", mail.html);
        assert!(mail.text.contains(SCRIPT), "plain text keeps the raw value");
    }

    #[test]
    fn staff_invitation_escapes_the_org_name_in_the_title_and_body() {
        let mail = staff_invitation("<b>Ebaar</b>", "cleaner", "https://app.example/sign-up");

        assert!(!mail.html.contains("<b>Ebaar</b>"));
        assert!(mail.html.contains("&lt;b&gt;Ebaar&lt;/b&gt;"));
    }

    #[test]
    fn the_code_appears_once_in_the_email_and_never_in_the_subject() {
        let mail = otp_email("102028", 5, Purpose::SignIn);

        assert_eq!(mail.subject, "Your Ebaar Homes code");
        assert!(mail.html.contains("102028"));
        assert!(mail.text.contains("102028"));
        assert!(mail.text.contains("sign in within 5 minutes"));
    }

    #[test]
    fn purposes_parse_and_reject_unknown_values() {
        assert_eq!(
            Purpose::parse("password-reset"),
            Some(Purpose::PasswordReset)
        );
        assert_eq!(Purpose::parse("login"), None);
        assert_eq!(
            Purpose::PhoneVerification.phrase(),
            "confirm your phone number"
        );
    }

    #[test]
    fn every_sms_template_is_gsm7_even_with_hostile_values() {
        let hostile = "Café “Deluxe” — 🏠 Osu";
        let texts = [
            otp_sms("102028", 5),
            booking_requested_sms("EB-7K3Q9P", hostile, "2026-12-10", "2026-12-13", 24),
            booking_confirmed_sms(
                "EB-7K3Q9P",
                hostile,
                "2026-12-10",
                "15:00",
                "https://ebaarhomes.com/bookings/EB-7K3Q9P",
            ),
            booking_declined_sms("EB-7K3Q9P", "https://ebaarhomes.com/bookings/EB-7K3Q9P"),
        ];
        for text in &texts {
            assert!(is_gsm7(text), "not GSM-7: {text}");
        }
        assert!(texts[1].contains("Café"), "é is in the GSM basic set");
        assert!(texts[1].contains("?Deluxe?"), "curly quotes become ?");
    }

    #[test]
    fn stay_dates_read_as_one_line_of_the_contract() {
        let check_in = time::macros::date!(2026 - 12 - 12);
        let check_out = time::macros::date!(2026 - 12 - 15);

        assert_eq!(stay_dates(check_in, check_out, false), "12–15 Dec 2026");
        assert_eq!(stay_dates(check_in, check_in, true), "12 Dec 2026");
        assert_eq!(
            stay_dates(
                time::macros::date!(2026 - 12 - 30),
                time::macros::date!(2027 - 01 - 02),
                false
            ),
            "30 Dec 2026 – 2 Jan 2027"
        );
    }

    #[test]
    fn the_review_request_carries_the_link_and_the_contract_sentences() {
        let mail = review_request(
            "Ama",
            "Osu Garden Flat",
            "12–15 Dec 2026",
            "https://ebaarhomes.test/reviews/tok",
            "12 Jan 2027",
        );

        assert_eq!(mail.subject, "How was your stay at Osu Garden Flat?");
        assert!(mail.text.starts_with("Hello Ama,"), "{}", mail.text);
        assert!(
            mail.text
                .contains("Thank you for staying at Osu Garden Flat (12–15 Dec 2026)."),
            "{}",
            mail.text
        );
        assert!(
            mail.text
                .contains("Leave a review: https://ebaarhomes.test/reviews/tok"),
            "{}",
            mail.text
        );
        assert!(
            mail.text.contains(
                "The link works once and expires on 12 Jan 2027. You do not need to sign in."
            ),
            "{}",
            mail.text
        );
        assert!(
            mail.html
                .contains("href=\"https://ebaarhomes.test/reviews/tok\"")
        );
    }

    #[test]
    fn the_review_sms_cuts_the_property_name_to_thirty_characters() {
        let long = "Osu Garden Flat With A Very Long Name Indeed";
        let text = review_request_sms(long, "https://ebaarhomes.test/reviews/tok");

        assert!(is_gsm7(&text), "{text}");
        assert!(text.contains("..."), "{text}");
        let named = text
            .split("thank you for staying at ")
            .nth(1)
            .unwrap()
            .split(". Tell us")
            .next()
            .unwrap();
        assert_eq!(named.chars().count(), 30, "{text}");
        assert_eq!(
            review_request_sms("Osu Garden Flat", "https://ebaarhomes.test/reviews/tok"),
            "Ebaar Homes: thank you for staying at Osu Garden Flat. Tell us how it went: https://ebaarhomes.test/reviews/tok"
        );
    }

    #[test]
    fn the_otp_sms_is_the_contract_text() {
        assert_eq!(
            otp_sms("102028", 5),
            "Your Ebaar Homes code is 102028. It expires in 5 minutes. Do not share it."
        );
    }

    #[test]
    fn a_sms_with_no_gsm_characters_is_refused_by_is_gsm7() {
        assert!(!is_gsm7("curly “quote”"));
        assert!(!is_gsm7("em — dash"));
        assert!(is_gsm7("plain ASCII: 0-9, a-z, A-Z, .,:!?"));
    }

    #[test]
    fn waits_read_as_hours_and_minutes() {
        assert_eq!(
            wait_text(time::Duration::minutes(130)),
            "2 hours 10 minutes"
        );
        assert_eq!(wait_text(time::Duration::minutes(60)), "1 hour");
        assert_eq!(wait_text(time::Duration::minutes(61)), "1 hour 1 minute");
        assert_eq!(
            wait_text(time::Duration::minutes(25 * 60 + 5)),
            "1 day 1 hour 5 minutes"
        );
        assert_eq!(wait_text(time::Duration::seconds(30)), "0 minutes");
    }

    #[test]
    fn the_chat_digest_is_the_contract_copy_and_pluralises() {
        let one = chat_waiting_staff(1, time::Duration::minutes(130), "https://app.test/chat");
        assert_eq!(one.subject, "1 chat message waiting for a reply");
        assert_eq!(
            one.text,
            concat!(
                "1 conversation on the Ebaar Homes website chat has waited more than an hour ",
                "for a reply. The oldest has waited 2 hours 10 minutes.\n",
                "Open the chat inbox: https://app.test/chat\n",
                "You get this because you can reply to website chats."
            )
        );

        let three = chat_waiting_staff(3, time::Duration::minutes(130), "https://app.test/chat");
        assert_eq!(three.subject, "3 chat messages waiting for a reply");
        assert!(
            three
                .text
                .starts_with("3 conversations on the Ebaar Homes website chat have waited"),
            "{}",
            three.text
        );

        let sms = chat_waiting_staff_sms(3, "https://app.test/chat");
        assert_eq!(
            sms,
            "Ebaar Homes: 3 website chats waiting over an hour. Reply at https://app.test/chat"
        );
        assert!(is_gsm7(&sms));
        assert_eq!(
            chat_waiting_staff_sms(1, "https://app.test/chat"),
            "Ebaar Homes: 1 website chat waiting over an hour. Reply at https://app.test/chat"
        );
    }

    #[test]
    fn the_chat_digest_carries_no_visitor_or_message_data() {
        let mail = chat_waiting_staff(2, time::Duration::minutes(61), "https://app.test/chat");
        for pii in ["@", "+233", "Ama", "Kofi", "Osu"] {
            assert!(!mail.text.contains(pii), "the digest carries {pii}");
            assert!(!mail.html.contains(pii), "the digest carries {pii}");
            assert!(!mail.subject.contains(pii), "the digest carries {pii}");
        }
    }

    #[test]
    fn the_visitor_follow_up_quotes_staff_first_names_and_cuts_500_characters() {
        let long = "x".repeat(600);
        let mail = chat_reply_visitor(
            "Ama Visitor",
            &[("Kofi", long.as_str()), ("Esi", "We can do 3pm.")],
            "https://web.test/?chat=open",
        );
        assert_eq!(mail.subject, "Ebaar Homes replied to your message");
        assert!(mail.text.starts_with("Hello Ama Visitor,"), "{}", mail.text);
        assert!(
            mail.text
                .contains("We replied to your message on the Ebaar Homes website:"),
            "{}",
            mail.text
        );
        let cut_line = format!("Kofi: {}", "x".repeat(500));
        assert!(mail.text.contains(&cut_line), "{}", mail.text);
        assert!(!mail.text.contains(&"x".repeat(501)), "{}", mail.text);
        assert!(mail.text.contains("Esi: We can do 3pm."), "{}", mail.text);
        assert!(
            mail.text
                .contains("Continue the conversation: https://web.test/?chat=open"),
            "{}",
            mail.text
        );
        assert!(
            mail.text
                .contains("If you did not write to us, you can ignore this email."),
            "{}",
            mail.text
        );
    }

    #[test]
    fn a_hostile_visitor_name_is_escaped_in_the_follow_up_markup() {
        let mail = chat_reply_visitor(SCRIPT, &[("Kofi", SCRIPT)], "https://web.test/?chat=open");
        assert!(!mail.html.contains("<script>"), "{}", mail.html);
        assert!(mail.html.contains("&lt;script&gt;"), "{}", mail.html);
    }

    #[test]
    fn the_visitor_sms_is_gsm7_one_segment_and_names_no_staff() {
        let text = chat_reply_visitor_sms("https://www.ebaarhomes.com/?chat=open");
        assert!(is_gsm7(&text), "{text}");
        assert!(text.chars().count() <= 160, "{text}");
        assert!(!text.contains("Kofi") && !text.contains('"'), "{text}");
        assert_eq!(
            text,
            "Ebaar Homes replied to your chat message. Open https://www.ebaarhomes.com/?chat=open on the same device to read it."
        );
    }
}
