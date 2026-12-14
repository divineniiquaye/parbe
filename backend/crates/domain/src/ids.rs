use uuid::Uuid;

pub fn new_export_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn is_export_token(raw: &str) -> bool {
    raw.len() == 64
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_64_lowercase_hex_and_unique() {
        let a = new_export_token();
        let b = new_export_token();
        assert_eq!(a.len(), 64);
        assert!(is_export_token(&a));
        assert_ne!(a, b);
        assert!(!is_export_token(&a.to_uppercase()));
        assert!(!is_export_token("abc.ics"));
    }
}
