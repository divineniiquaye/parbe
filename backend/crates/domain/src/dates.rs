use time::format_description::well_known::Rfc3339;
use time::{Date, Month, OffsetDateTime, Time, UtcOffset};

pub fn parse_date(raw: &str) -> Option<Date> {
    let bytes = raw.as_bytes();
    let shape_ok = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape_ok {
        return None;
    }
    let year: i32 = raw[0..4].parse().ok()?;
    let month: u8 = raw[5..7].parse().ok()?;
    let day: u8 = raw[8..10].parse().ok()?;
    let month = Month::try_from(month).ok()?;
    Date::from_calendar_date(year, month, day).ok()
}

pub fn format_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

pub fn parse_hhmm(raw: &str) -> Option<Time> {
    let bytes = raw.as_bytes();
    let shape_ok = bytes.len() == 5
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 2 {
                *b == b':'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape_ok {
        return None;
    }
    let hour: u8 = raw[0..2].parse().ok()?;
    let minute: u8 = raw[3..5].parse().ok()?;
    Time::from_hms(hour, minute, 0).ok()
}

pub fn format_hhmm(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

pub fn format_instant(instant: OffsetDateTime) -> String {
    instant
        .to_offset(UtcOffset::UTC)
        .replace_nanosecond(0)
        .unwrap_or(instant)
        .format(&Rfc3339)
        .unwrap_or_default()
}

pub fn now_utc() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

pub mod ser {
    use serde::Serializer;

    use super::{format_date, format_hhmm, format_instant};

    pub mod date {
        use super::*;
        use time::Date;

        pub fn serialize<S: Serializer>(value: &Date, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_str(&format_date(*value))
        }
    }

    pub mod date_opt {
        use super::*;
        use time::Date;

        pub fn serialize<S: Serializer>(value: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
            match value {
                Some(d) => s.serialize_str(&format_date(*d)),
                None => s.serialize_none(),
            }
        }
    }

    pub mod hhmm {
        use super::*;
        use time::Time;

        pub fn serialize<S: Serializer>(value: &Time, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_str(&format_hhmm(*value))
        }
    }

    pub mod instant {
        use super::*;
        use time::OffsetDateTime;

        pub fn serialize<S: Serializer>(value: &OffsetDateTime, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_str(&format_instant(*value))
        }
    }

    pub mod instant_opt {
        use super::*;
        use time::OffsetDateTime;

        pub fn serialize<S: Serializer>(
            value: &Option<OffsetDateTime>,
            s: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(v) => s.serialize_str(&format_instant(*v)),
                None => s.serialize_none(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_strict_dates() {
        assert_eq!(
            parse_date("2026-12-01").map(format_date).as_deref(),
            Some("2026-12-01")
        );
        assert!(
            parse_date("2026-02-29").is_none(),
            "2026 is not a leap year"
        );
        assert!(parse_date("2028-02-29").is_some());
        assert!(parse_date("2026-1-01").is_none());
        assert!(parse_date("2026-12-01T00:00").is_none());
        assert!(parse_date("２026-12-01").is_none());
    }

    #[test]
    fn parses_hhmm() {
        assert_eq!(
            parse_hhmm("15:00").map(format_hhmm).as_deref(),
            Some("15:00")
        );
        assert!(parse_hhmm("24:00").is_none());
        assert!(parse_hhmm("3:00").is_none());
        assert!(parse_hhmm("15:60").is_none());
    }

    #[test]
    fn instant_is_whole_seconds_utc() {
        let t = time::macros::datetime!(2026-12-01 15:04:05.123 UTC);
        assert_eq!(format_instant(t), "2026-12-01T15:04:05Z");
    }
}
