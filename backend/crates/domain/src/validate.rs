pub fn https_url(raw: &str) -> bool {
    if raw.len() > 2048 || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(rest) = raw.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
}

pub fn timezone_name(raw: &str) -> bool {
    if raw == "UTC" {
        return true;
    }
    let mut segments = raw.split('/');
    let Some(area) = segments.next() else {
        return false;
    };
    if area.is_empty() || !area.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_') {
        return false;
    }
    let rest: Vec<&str> = segments.collect();
    if rest.is_empty() || rest.len() > 2 {
        return false;
    }
    rest.iter().all(|seg| {
        !seg.is_empty()
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
    })
}

pub fn phone_e164(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() < 9 || bytes.len() > 16 || bytes.first() != Some(&b'+') {
        return false;
    }
    bytes[1] != b'0' && bytes[1..].iter().all(u8::is_ascii_digit)
}

pub fn email(raw: &str) -> bool {
    if raw.len() > 254 || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let mut parts = raw.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_only() {
        assert!(https_url("https://airbnb.com/rooms/1"));
        assert!(!https_url("http://airbnb.com/rooms/1"));
        assert!(!https_url("https:///no-host"));
        assert!(!https_url("https://exa mple.com"));
    }

    #[test]
    fn timezones_follow_contract_pattern() {
        assert!(timezone_name("UTC"));
        assert!(timezone_name("America/New_York"));
        assert!(timezone_name("America/Argentina/Buenos_Aires"));
        assert!(timezone_name("Etc/GMT+5"));
        assert!(!timezone_name("America/"));
        assert!(!timezone_name("New York"));
        assert!(!timezone_name("America/New York"));
        assert!(!timezone_name("A/B/C/D"));
    }

    #[test]
    fn phone_is_e164() {
        assert!(phone_e164("+233241234567"));
        assert!(phone_e164("+447700900123"));
        assert!(!phone_e164("0241234567"));
        assert!(!phone_e164("+023241234567"));
        assert!(!phone_e164("+233 24 123 4567"));
        assert!(!phone_e164("+1234567"));
        assert!(!phone_e164("+1234567890123456"));
    }

    #[test]
    fn email_shape() {
        assert!(email("cleaner@example.com"));
        assert!(!email("cleaner@example"));
        assert!(!email("@example.com"));
        assert!(!email("a@b@c.com"));
    }
}
