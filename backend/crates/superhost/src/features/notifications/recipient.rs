pub const PLACEHOLDER_DOMAIN: &str = "phone.ebaar.invalid";

#[must_use]
pub fn is_placeholder(email: &str) -> bool {
    email
        .trim()
        .to_ascii_lowercase()
        .ends_with(&format!("@{PLACEHOLDER_DOMAIN}"))
}

#[must_use]
pub fn is_e164(raw: &str) -> bool {
    let Some(digits) = raw.strip_prefix('+') else {
        return false;
    };
    (8..=15).contains(&digits.len())
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && !digits.starts_with('0')
}

#[must_use]
pub fn mask_email(address: &str) -> String {
    match address.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        None => "***".to_owned(),
    }
}

#[must_use]
pub fn mask_phone(number: &str) -> String {
    let chars: Vec<char> = number.chars().collect();
    if chars.len() <= 8 {
        return "***".to_owned();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}{}{tail}", "*".repeat(chars.len() - 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_recognised_in_any_case() {
        assert!(is_placeholder("phone-3f2a9c@phone.ebaar.invalid"));
        assert!(is_placeholder("Phone-3F2A9C@PHONE.EBAAR.INVALID"));
        assert!(!is_placeholder("guest@ebaar.example"));
        assert!(!is_placeholder("guest@phone.ebaar.invalid.example"));
    }

    #[test]
    fn e164_needs_a_plus_eight_to_fifteen_digits_and_no_leading_zero() {
        assert!(is_e164("+233241234567"));
        assert!(!is_e164("233241234567"));
        assert!(!is_e164("0241234567"));
        assert!(!is_e164("+0241234567"));
        assert!(!is_e164("+1234567"));
        assert!(!is_e164("+2332412345678901"));
        assert!(!is_e164("+233 24 123 4567"));
    }

    #[test]
    fn addresses_and_numbers_are_masked_as_the_contract_shows() {
        assert_eq!(mask_email("guest@example.com"), "g***@example.com");
        assert_eq!(mask_phone("+233241234567"), "+23324*****67");
    }

    #[test]
    fn a_masked_value_never_contains_the_whole_recipient() {
        let masked = mask_email("guest@example.com");
        assert!(!masked.contains("guest"));
        let masked = mask_phone("+233241234567");
        assert!(!masked.contains("241234567"));
        assert_eq!(mask_phone("+12"), "***");
    }
}
