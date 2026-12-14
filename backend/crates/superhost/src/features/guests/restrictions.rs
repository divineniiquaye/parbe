use serde::{Deserialize, Serialize};
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, Duration};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestrictionKind {
    Suspended,
    Banned,
}

impl RestrictionKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Suspended => "suspended",
            Self::Banned => "banned",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "suspended" => Some(Self::Suspended),
            "banned" => Some(Self::Banned),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_active(self, until_on: Option<Date>, lifted: bool, today: Date) -> bool {
        if lifted {
            return false;
        }
        match self {
            Self::Banned => true,
            Self::Suspended => until_on.is_some_and(|until| until > today),
        }
    }
}

pub const MAX_SUSPENSION_DAYS: i64 = 730;
pub const REASON_MIN_CHARS: usize = 3;
pub const REASON_MAX_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRestriction {
    pub kind: RestrictionKind,
    pub until_on: Option<Date>,
    pub reason: String,
}

fn parse_until(raw: Option<&str>, fields: &mut FieldErrors, today: Date) -> Option<Date> {
    let Some(raw) = raw else {
        fields.add("untilOn", "is required for a suspension");
        return None;
    };
    let Some(until) = superhost_domain::dates::parse_date(raw.trim()) else {
        fields.add("untilOn", "must be a date YYYY-MM-DD");
        return None;
    };
    if until <= today {
        fields.add("untilOn", "must be after today");
        return None;
    }
    if until > today + Duration::days(MAX_SUSPENSION_DAYS) {
        fields.add("untilOn", "must be at most 730 days ahead");
        return None;
    }
    Some(until)
}

pub fn validate(
    kind: RestrictionKind,
    until_on: Option<&str>,
    reason: &str,
    today: Date,
) -> Result<ValidatedRestriction, AppError> {
    let mut fields = FieldErrors::new();
    let until = match kind {
        RestrictionKind::Suspended => parse_until(until_on, &mut fields, today),
        RestrictionKind::Banned => {
            if until_on.is_some() {
                fields.add("untilOn", "must not be given for a ban");
            }
            None
        }
    };
    let reason = reason.trim();
    if !(REASON_MIN_CHARS..=REASON_MAX_CHARS).contains(&reason.chars().count()) {
        fields.add("reason", "must be 3-500 characters");
    }
    fields.into_result()?;
    Ok(ValidatedRestriction {
        kind,
        until_on: until,
        reason: reason.to_owned(),
    })
}

pub fn validate_lift_reason(reason: &str) -> Result<String, AppError> {
    let reason = reason.trim();
    if !(REASON_MIN_CHARS..=REASON_MAX_CHARS).contains(&reason.chars().count()) {
        let mut fields = FieldErrors::new();
        fields.add("reason", "must be 3-500 characters");
        return Err(ApiError::fields(fields).into());
    }
    Ok(reason.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn today() -> Date {
        date!(2026 - 12 - 01)
    }

    #[test]
    fn suspended_requires_until_on_after_today_and_within_730_days() {
        let missing =
            validate(RestrictionKind::Suspended, None, "Bad contact", today()).unwrap_err();
        assert_eq!(
            missing.to_string(),
            "VALIDATION_ERROR: Some fields are invalid."
        );

        for raw in ["2026-12-01", "2025-01-01", "2028-12-02"] {
            let err = validate(
                RestrictionKind::Suspended,
                Some(raw),
                "Bad contact",
                today(),
            )
            .unwrap_err();
            assert_eq!(
                err.to_string(),
                "VALIDATION_ERROR: Some fields are invalid."
            );
        }

        let ok = validate(
            RestrictionKind::Suspended,
            Some("2026-12-02"),
            "Bad contact",
            today(),
        )
        .expect("tomorrow is allowed");
        assert_eq!(ok.until_on, Some(date!(2026 - 12 - 02)));

        let last = validate(
            RestrictionKind::Suspended,
            Some("2028-11-30"),
            "Bad contact",
            today(),
        )
        .expect("730 days ahead is allowed");
        assert_eq!(last.until_on, Some(date!(2028 - 11 - 30)));
    }

    #[test]
    fn banned_forbids_until_on() {
        let err = validate(
            RestrictionKind::Banned,
            Some("2026-12-02"),
            "Bad contact",
            today(),
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "VALIDATION_ERROR: Some fields are invalid."
        );
        let ok = validate(RestrictionKind::Banned, None, "Bad contact", today()).expect("a ban");
        assert_eq!(ok.until_on, None);
    }

    #[test]
    fn reason_must_be_three_to_five_hundred_characters() {
        for raw in ["", "ab", "   ab   "] {
            assert!(
                validate(RestrictionKind::Banned, None, raw, today()).is_err(),
                "{raw:?}"
            );
        }
        let ok = validate(RestrictionKind::Banned, None, "  bad contact  ", today())
            .expect("trimmed to eleven");
        assert_eq!(ok.reason, "bad contact");
        let long = "x".repeat(501);
        assert!(validate(RestrictionKind::Banned, None, &long, today()).is_err());
        let longest = "x".repeat(500);
        assert!(validate(RestrictionKind::Banned, None, &longest, today()).is_ok());
    }

    #[test]
    fn lift_reason_uses_the_same_bounds() {
        assert!(validate_lift_reason("ok").is_err());
        assert_eq!(validate_lift_reason("  sorted  ").unwrap(), "sorted");
        assert!(validate_lift_reason(&"x".repeat(501)).is_err());
    }

    #[test]
    fn active_is_open_and_in_the_future() {
        assert!(RestrictionKind::Banned.is_active(None, false, today()));
        assert!(!RestrictionKind::Banned.is_active(None, true, today()));
        assert!(RestrictionKind::Suspended.is_active(Some(date!(2026 - 12 - 02)), false, today()));
        assert!(!RestrictionKind::Suspended.is_active(Some(today()), false, today()));
        assert!(!RestrictionKind::Suspended.is_active(Some(date!(2026 - 12 - 02)), true, today()));
        assert!(!RestrictionKind::Suspended.is_active(None, false, today()));
    }
}
