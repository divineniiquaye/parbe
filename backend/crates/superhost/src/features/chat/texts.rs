pub const GREETING: &str = "Hello. Ask us anything about a stay, or pick a question below.";

pub const ACK_WITH_CONTACT: &str = "Thanks. A member of the Ebaar Homes team will reply here.";

pub const ACK_NO_CONTACT: &str = "Thanks. A member of the Ebaar Homes team will reply here. If you may leave, tap Talk to a person and leave an email or phone number so we can let you know when we answer.";

pub const BUSY: &str = "Our chat is busy. Please use the contact page and we will reply by email.";

#[must_use]
pub fn contact_line(name: &str) -> String {
    format!("{name} asked to talk to a person.")
}
