// Errors carry no response body and no secret, and `Debug` never prints a secret.

pub mod appstract_sms;
pub mod onesignal;
pub mod paystack;
pub mod plunk;

#[cfg(test)]
mod stand_in;

pub(crate) fn sanitise_provider_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .map(|word| {
            if looks_personal(word) {
                "[redacted]"
            } else {
                word
            }
        })
        .collect();
    words.join(" ").chars().take(max_chars).collect()
}

fn looks_personal(word: &str) -> bool {
    if word.contains('@') {
        return true;
    }
    if word
        .as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'+' && pair[1].is_ascii_digit())
    {
        return true;
    }
    let mut run = 0_usize;
    for byte in word.bytes() {
        run = if byte.is_ascii_digit() { run + 1 } else { 0 };
        if run >= 7 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::sanitise_provider_text;

    #[test]
    fn addresses_and_phone_numbers_are_redacted_and_short_numbers_kept() {
        assert_eq!(
            sanitise_provider_text("invalid recipient +233241234567 guest@example.com", 200),
            "invalid recipient [redacted] [redacted]"
        );
        assert_eq!(
            sanitise_provider_text("bad number 0241234567", 200),
            "bad number [redacted]"
        );
        assert_eq!(
            sanitise_provider_text("order 12345 shipped", 200),
            "order 12345 shipped"
        );
        assert_eq!(
            sanitise_provider_text("wallet is empty", 200),
            "wallet is empty"
        );
    }

    #[test]
    fn control_characters_are_dropped_and_the_length_is_capped() {
        assert_eq!(sanitise_provider_text("a\u{0}b\u{7}c", 200), "abc");
        assert_eq!(
            sanitise_provider_text(&"x".repeat(300), 200)
                .chars()
                .count(),
            200
        );
    }
}
