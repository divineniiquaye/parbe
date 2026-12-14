use superhost_domain::dates::parse_date;
use time::{Date, Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEvent {
    pub uid: String,
    pub start: Date,
    pub end: Date,
    pub summary: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the feed is not a valid calendar")]
pub struct NotACalendar;

pub fn parse_events(input: &str, earliest: Date) -> Result<Vec<RawEvent>, NotACalendar> {
    let mut events = Vec::new();
    let mut current: Option<Builder> = None;
    let mut calendar_open = false;
    let mut calendar_closed = false;
    for line in unfold(input) {
        let Some((name_params, value)) = line.split_once(':') else {
            continue;
        };
        let name = name_params
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        match (name.as_str(), value.trim()) {
            ("BEGIN", "VCALENDAR") => calendar_open = true,
            ("END", "VCALENDAR") => {
                if current.is_some() {
                    return Err(NotACalendar);
                }
                calendar_closed = true;
            }
            ("BEGIN", "VEVENT") => {
                if current.is_some() {
                    return Err(NotACalendar);
                }
                current = Some(Builder::default());
            }
            ("END", "VEVENT") => {
                if let Some(builder) = current.take()
                    && let Some(event) = builder.finish(earliest)
                {
                    events.push(event);
                }
            }
            _ => {
                if let Some(builder) = current.as_mut() {
                    builder.apply(&name, value);
                }
            }
        }
    }
    if current.is_some() || !(calendar_open && calendar_closed) {
        return Err(NotACalendar);
    }
    Ok(events)
}

pub fn unfold(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in input.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t'))
            && let Some(last) = lines.last_mut()
        {
            last.push_str(rest);
            continue;
        }
        if !raw.is_empty() {
            lines.push(raw.to_owned());
        }
    }
    lines
}

pub fn parse_ical_date(value: &str) -> Option<Date> {
    let digits = value.trim().get(0..8)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    parse_date(&format!(
        "{}-{}-{}",
        &digits[0..4],
        &digits[4..6],
        &digits[6..8]
    ))
}

pub fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') | Some('N') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[derive(Default)]
struct Builder {
    uid: Option<String>,
    start: Option<Date>,
    end: Option<Date>,
    summary: String,
    description: String,
    cancelled: bool,
}

impl Builder {
    fn apply(&mut self, name: &str, value: &str) {
        match name {
            "UID" => self.uid = Some(unescape(value).trim().to_owned()),
            "DTSTART" => self.start = parse_ical_date(value),
            "DTEND" => self.end = parse_ical_date(value),
            "SUMMARY" => self.summary = unescape(value),
            "DESCRIPTION" => self.description = unescape(value),
            "STATUS" => self.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    fn finish(self, earliest: Date) -> Option<RawEvent> {
        let uid = self.uid.filter(|u| !u.is_empty())?;
        let start = self.start?;
        // A missing DTEND means one night (RFC 5545 default for all-day events).
        let end = self.end.unwrap_or(start + Duration::days(1));
        if self.cancelled || end <= start || end < earliest {
            return None;
        }
        Some(RawEvent {
            uid,
            start,
            end,
            summary: self.summary,
            description: self.description,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn unfolds_crlf_and_lf_continuations() {
        // One space after the break is removed; so is a tab. The rest of the line is kept as-is.
        let text = "SUMMARY:Hello\r\n  World\n\tAgain\r\n";
        assert_eq!(unfold(text), vec!["SUMMARY:Hello WorldAgain"]);
    }

    #[test]
    fn parses_date_and_datetime_values_by_date_part() {
        assert_eq!(parse_ical_date("20261201"), Some(date!(2026 - 12 - 01)));
        assert_eq!(
            parse_ical_date("20261201T150000Z"),
            Some(date!(2026 - 12 - 01))
        );
        assert_eq!(parse_ical_date("2026120"), None);
        assert_eq!(parse_ical_date("2026AB01"), None);
    }

    #[test]
    fn unescapes_text() {
        assert_eq!(
            unescape(r"Guest Name\, Email:jo@x\;y\nline\\two"),
            "Guest Name, Email:jo@x;y\nline\\two"
        );
    }

    #[test]
    fn airbnb_fixture_yields_only_usable_events() {
        let text = include_str!("../../../tests/fixtures/airbnb.ics");
        let events = parse_events(text, date!(2026 - 11 - 01)).expect("fixture is a calendar");
        let uids: Vec<&str> = events.iter().map(|e| e.uid.as_str()).collect();
        assert_eq!(
            uids,
            vec![
                "HMX3K9P2QD@airbnb.com",
                "blocked-7f3a@airbnb.com",
                "HMNODEND01@airbnb.com"
            ]
        );

        let reserved = &events[0];
        assert_eq!(reserved.start, date!(2026 - 12 - 01));
        assert_eq!(reserved.end, date!(2026 - 12 - 04));
        assert!(
            reserved
                .description
                .contains("Phone Number (Last 4 Digits): 8821"),
            "folded line joined"
        );
        assert_eq!(events[1].summary, "Airbnb (Not available)");
        assert_eq!(
            events[2].end,
            date!(2027 - 01 - 06),
            "missing DTEND defaults to one night"
        );
    }

    #[test]
    fn vrbo_fixture_handles_tzid_and_utc_datetimes_and_escapes() {
        let text = include_str!("../../../tests/fixtures/vrbo.ics");
        let events = parse_events(text, date!(2026 - 11 - 01)).expect("fixture is a calendar");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].start, date!(2026 - 12 - 05));
        assert_eq!(events[0].end, date!(2026 - 12 - 08));
        assert_eq!(events[1].start, date!(2026 - 12 - 10));
        assert_eq!(
            events[1].description,
            "Guest Name, Email:jo@example.com\nPlease check in 3pm; bring keys"
        );
    }

    #[test]
    fn bodies_that_are_not_a_calendar_are_rejected() {
        let earliest = date!(2026 - 11 - 01);
        // RV-03 B2: an HTML page, an empty body and a truncated download must not parse to "no events".
        assert_eq!(
            parse_events("<html><body>Sign in</body></html>", earliest),
            Err(NotACalendar)
        );
        assert_eq!(parse_events("", earliest), Err(NotACalendar));
        assert_eq!(
            parse_events(
                "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x@y\r\nDTSTART:20261201\r\n",
                earliest
            ),
            Err(NotACalendar),
            "no END:VCALENDAR"
        );
        assert_eq!(
            parse_events(
                "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x@y\r\nDTSTART:20261201\r\nEND:VCALENDAR\r\n",
                earliest
            ),
            Err(NotACalendar),
            "an event that is never closed"
        );
    }

    #[test]
    fn a_valid_calendar_with_no_events_is_empty_not_an_error() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n";
        assert_eq!(parse_events(text, date!(2026 - 11 - 01)), Ok(Vec::new()));
    }

    #[test]
    fn cutoff_drops_events_that_ended_long_ago() {
        let text = include_str!("../../../tests/fixtures/airbnb.ics");
        let events = parse_events(text, date!(2026 - 11 - 01)).expect("fixture is a calendar");
        assert!(events.iter().all(|e| e.uid != "HMOLD0001@airbnb.com"));
    }
}
