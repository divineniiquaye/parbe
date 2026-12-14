use std::fmt::Write as _;

use time::macros::date;
use time::{Date, OffsetDateTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEvent {
    pub uid: String,
    pub start: Date,
    pub end: Date,
    pub summary: String,
}

const MAX_LINE_OCTETS: usize = 75;

pub const EMPTY_FEED_UID: &str = "no-bookings@ebaarhomes.com";

fn empty_feed_event() -> ExportEvent {
    ExportEvent {
        uid: EMPTY_FEED_UID.into(),
        start: date!(2000 - 01 - 01),
        end: date!(2000 - 01 - 02),
        summary: "Blocked".into(),
    }
}

pub fn write_calendar(events: &[ExportEvent], stamp: OffsetDateTime) -> String {
    let placeholder;
    let events = if events.is_empty() {
        placeholder = [empty_feed_event()];
        &placeholder[..]
    } else {
        events
    };
    let mut out = String::new();
    push_line(&mut out, "BEGIN:VCALENDAR");
    push_line(&mut out, "VERSION:2.0");
    push_line(&mut out, "PRODID:-//Ebaar Homes//Calendar//EN");
    push_line(&mut out, "CALSCALE:GREGORIAN");
    let dtstamp = format_stamp(stamp);
    for event in events {
        push_line(&mut out, "BEGIN:VEVENT");
        push_line(&mut out, &format!("UID:{}", escape_text(&event.uid)));
        push_line(&mut out, &format!("DTSTAMP:{dtstamp}"));
        push_line(
            &mut out,
            &format!("DTSTART;VALUE=DATE:{}", format_day(event.start)),
        );
        push_line(
            &mut out,
            &format!("DTEND;VALUE=DATE:{}", format_day(event.end)),
        );
        push_line(
            &mut out,
            &format!("SUMMARY:{}", escape_text(&event.summary)),
        );
        push_line(&mut out, "END:VEVENT");
    }
    push_line(&mut out, "END:VCALENDAR");
    out
}

pub fn escape_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}

pub fn push_line(out: &mut String, line: &str) {
    let mut used = 0usize;
    let mut limit = MAX_LINE_OCTETS;
    for ch in line.chars() {
        let width = ch.len_utf8();
        if used + width > limit {
            out.push_str("\r\n ");
            used = 1; // the folding space counts toward the 75 octets
            limit = MAX_LINE_OCTETS;
        }
        out.push(ch);
        used += width;
    }
    out.push_str("\r\n");
}

fn format_day(date: Date) -> String {
    format!(
        "{:04}{:02}{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn format_stamp(stamp: OffsetDateTime) -> String {
    let utc = stamp.to_offset(time::UtcOffset::UTC);
    let mut s = String::new();
    let _ = write!(
        s,
        "{}T{:02}{:02}{:02}Z",
        format_day(utc.date()),
        utc.hour(),
        utc.minute(),
        utc.second()
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn writes_crlf_all_day_events_without_guest_data() {
        let events = vec![ExportEvent {
            uid: "9b1f@superhost.app".into(),
            start: date!(2026 - 12 - 01),
            end: date!(2026 - 12 - 04),
            summary: "Reserved".into(),
        }];
        let text = write_calendar(&events, datetime!(2026-11-27 12:00:00 UTC));
        assert!(text.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Ebaar Homes//Calendar//EN\r\nCALSCALE:GREGORIAN\r\n"));
        assert!(text.contains("DTSTART;VALUE=DATE:20261201\r\n"));
        assert!(text.contains("DTEND;VALUE=DATE:20261204\r\n"));
        assert!(text.contains("DTSTAMP:20261127T120000Z\r\n"));
        assert!(text.ends_with("END:VCALENDAR\r\n"));
        assert!(!text.contains('\n') || text.matches("\r\n").count() == text.matches('\n').count());
    }

    #[test]
    fn folds_long_lines_at_75_octets_and_never_splits_utf8() {
        let mut out = String::new();
        push_line(&mut out, &format!("SUMMARY:{}", "é".repeat(60)));
        for physical in out.trim_end_matches("\r\n").split("\r\n") {
            assert!(physical.len() <= 75, "line is {} octets", physical.len());
        }
        let unfolded = out.replace("\r\n ", "");
        assert_eq!(
            unfolded.trim_end_matches("\r\n"),
            format!("SUMMARY:{}", "é".repeat(60))
        );
    }

    #[test]
    fn an_empty_feed_still_has_one_event_far_in_the_past() {
        let text = write_calendar(&[], datetime!(2026-12-10 12:00:00 UTC));
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
        assert!(text.contains(&format!("UID:{EMPTY_FEED_UID}\r\n")));
        assert!(text.contains("DTSTART;VALUE=DATE:20000101\r\n"));
        assert!(text.contains("DTEND;VALUE=DATE:20000102\r\n"));
        assert!(text.contains("SUMMARY:Blocked\r\n"));
        assert!(text.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));
    }

    #[test]
    fn a_feed_with_events_gets_no_placeholder() {
        let events = vec![ExportEvent {
            uid: "9b1f@superhost.app".into(),
            start: date!(2026 - 12 - 01),
            end: date!(2026 - 12 - 04),
            summary: "Reserved".into(),
        }];
        let text = write_calendar(&events, datetime!(2026-11-27 12:00:00 UTC));
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
        assert!(!text.contains(EMPTY_FEED_UID));
    }

    #[test]
    fn escapes_delimiters_and_newlines() {
        assert_eq!(escape_text("a,b;c\\d\ne"), "a\\,b\\;c\\\\d\\ne");
    }
}
