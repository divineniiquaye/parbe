use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{CalendarSource, Channel, ReservationStatus};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityQuery {
    pub property_id: Option<Uuid>,
    pub listing_id: Option<Uuid>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Default)]
pub struct TimelineQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub property_ids: Vec<String>,
}

impl TimelineQuery {
    pub fn parse(raw: Option<&str>) -> Self {
        let mut query = Self::default();
        let Some(raw) = raw else { return query };
        for pair in raw.split('&').filter(|pair| !pair.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match decode(key).as_str() {
                "from" => query.from = Some(decode(value)),
                "to" => query.to = Some(decode(value)),
                "propertyId" => query.property_ids.push(decode(value)),
                _ => {}
            }
        }
        query
    }
}

fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                match (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                    (Some(high), Some(low)) => {
                        out.push(high << 4 | low);
                        index += 3;
                    }
                    _ => {
                        out.push(b'%');
                        index += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DayState {
    Free,
    Booked,
    Blocked,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub id: Uuid,
    pub listing_id: Uuid,
    pub channel: Channel,
    pub source: CalendarSource,
    pub status: Option<ReservationStatus>,
    pub booking_ref: Option<String>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub hold_expires_at: Option<OffsetDateTime>,
    pub label: String,
    #[serde(serialize_with = "ser::date::serialize")]
    pub start: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub end: Date,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayView {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub state: DayState,
    pub check_in: bool,
    pub check_out: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityView {
    pub property_id: Uuid,
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub entries: Vec<EntryView>,
    pub days: Vec<DayView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePropertyView {
    pub id: Uuid,
    pub name: String,
    pub published: bool,
    pub entries: Vec<EntryView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineView {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub properties: Vec<TimelinePropertyView>,
}
