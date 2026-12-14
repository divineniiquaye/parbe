use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, FieldErrors};

pub const DEFAULT_LIMIT: i64 = 50;
pub const MAX_LIMIT: i64 = 100;

pub fn clamp_limit(requested: Option<i64>) -> i64 {
    requested.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortKey<T, I> {
    #[serde(rename = "t")]
    pub t: T,
    #[serde(rename = "i")]
    pub i: I,
}

pub fn encode_cursor<K: Serialize>(key: &K) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(key).unwrap_or_default())
}

pub fn decode_cursor<K: DeserializeOwned>(raw: &str) -> Result<K, ApiError> {
    let invalid = || {
        let mut fields = FieldErrors::new();
        fields.add("cursor", "invalid cursor");
        ApiError::fields(fields)
    };
    let bytes = URL_SAFE_NO_PAD.decode(raw).map_err(|_| invalid())?;
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub data: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    pub fn unpaged(data: Vec<T>) -> Self {
        Self {
            data,
            next_cursor: None,
        }
    }
}

pub fn page_from_rows<T, K: Serialize>(
    mut rows: Vec<T>,
    limit: i64,
    key_of: impl Fn(&T) -> K,
) -> Page<T> {
    let limit = usize::try_from(limit.max(1)).unwrap_or(1);
    let next_cursor = if rows.len() > limit {
        rows.truncate(limit);
        rows.last().map(|row| encode_cursor(&key_of(row)))
    } else {
        None
    };
    Page {
        data: rows,
        next_cursor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_defaults_and_clamps() {
        assert_eq!(clamp_limit(None), 50);
        assert_eq!(clamp_limit(Some(0)), 1);
        assert_eq!(clamp_limit(Some(500)), 100);
        assert_eq!(clamp_limit(Some(7)), 7);
    }

    #[test]
    fn cursor_round_trips() {
        let key = SortKey {
            t: "2026-12-01".to_owned(),
            i: "9b1f".to_owned(),
        };
        let raw = encode_cursor(&key);
        assert!(!raw.contains('='), "cursor must be unpadded base64url");
        let back: SortKey<String, String> = decode_cursor(&raw).unwrap();
        assert_eq!(back, key);
    }

    #[test]
    fn malformed_cursor_is_validation_error() {
        let err = decode_cursor::<SortKey<String, String>>("%%%not-base64").unwrap_err();
        assert_eq!(err.status, 400);
        assert_eq!(err.code, "VALIDATION_ERROR");
    }

    #[test]
    fn page_keeps_limit_and_points_at_last_kept_row() {
        let rows = vec![1, 2, 3];
        let page = page_from_rows(rows, 2, |n| SortKey { t: *n, i: *n });
        assert_eq!(page.data, vec![1, 2]);
        let next: SortKey<i32, i32> = decode_cursor(page.next_cursor.as_deref().unwrap()).unwrap();
        assert_eq!(next.t, 2);
    }

    #[test]
    fn last_page_has_no_cursor() {
        let page = page_from_rows(vec![1], 5, |n| SortKey { t: *n, i: *n });
        assert_eq!(page.next_cursor, None);
    }
}
