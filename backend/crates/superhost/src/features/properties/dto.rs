use serde::{Deserialize, Deserializer, Serialize};
use superhost_domain::dates::{parse_hhmm, ser};
use superhost_domain::{FieldErrors, validate};
use time::{OffsetDateTime, Time};
use uuid::Uuid;

use crate::enums::{PropertyKind, SpaceType};
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub line1: String,
    pub line2: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    pub visible: bool,
    pub wifi_password: Option<String>,
    pub door_code: Option<String>,
}

impl Access {
    pub fn hidden() -> Self {
        Self {
            visible: false,
            wifi_password: None,
            door_code: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyView {
    pub id: Uuid,
    pub kind: PropertyKind,
    pub space_type: Option<SpaceType>,
    pub name: String,
    pub address: Address,
    pub timezone: String,
    pub bedrooms: i16,
    pub bathrooms: i16,
    pub half_bathrooms: i16,
    pub max_guests: i16,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_in_time: Time,
    #[serde(serialize_with = "ser::hhmm::serialize")]
    pub check_out_time: Time,
    pub wifi_name: String,
    pub parking_info: String,
    pub house_rules: String,
    pub amenities: Vec<String>,
    pub notes: String,
    pub access: Access,
    pub listing_count: i64,
    pub cover_photo_url: Option<String>,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub archived_at: Option<OffsetDateTime>,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AddressInput {
    pub line1: Option<String>,
    pub line2: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub postal_code: Option<String>,
    pub country_code: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PropertyInput {
    pub name: Option<String>,
    pub kind: Option<PropertyKind>,
    pub space_type: Option<SpaceType>,
    pub address: Option<AddressInput>,
    pub timezone: Option<String>,
    pub bedrooms: Option<i16>,
    pub bathrooms: Option<i16>,
    pub half_bathrooms: Option<i16>,
    pub max_guests: Option<i16>,
    pub check_in_time: Option<String>,
    pub check_out_time: Option<String>,
    pub wifi_name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub wifi_password: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub door_code: Option<Option<String>>,
    pub parking_info: Option<String>,
    pub house_rules: Option<String>,
    pub amenities: Option<Vec<String>>,
    pub notes: Option<String>,
}

fn double_option<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Default, Clone)]
pub struct PropertyPatch {
    pub name: Option<String>,
    pub kind: Option<PropertyKind>,
    pub space_type: Option<SpaceType>,
    pub address: Option<Address>,
    pub timezone: Option<String>,
    pub bedrooms: Option<i16>,
    pub bathrooms: Option<i16>,
    pub half_bathrooms: Option<i16>,
    pub max_guests: Option<i16>,
    pub check_in_time: Option<Time>,
    pub check_out_time: Option<Time>,
    pub wifi_name: Option<String>,
    pub wifi_password: Option<Option<String>>,
    pub door_code: Option<Option<String>>,
    pub parking_info: Option<String>,
    pub house_rules: Option<String>,
    pub amenities: Option<Vec<String>>,
    pub notes: Option<String>,
}

const MAX_AMENITIES: usize = 200;
const MAX_AMENITY_LEN: usize = 40;

fn text(fields: &mut FieldErrors, key: &str, raw: Option<&String>, max: usize) -> Option<String> {
    let value = raw?;
    if value.chars().count() > max {
        fields.add(key, format!("must be at most {max} characters"));
        return None;
    }
    Some(value.clone())
}

fn secret(
    fields: &mut FieldErrors,
    key: &str,
    raw: Option<&Option<String>>,
    max: usize,
    creating: bool,
) -> Option<Option<String>> {
    match raw? {
        None if creating => {
            fields.add(key, "must be a string");
            None
        }
        None => Some(None),
        Some(value) => text(fields, key, Some(value), max).map(Some),
    }
}

fn range(
    fields: &mut FieldErrors,
    key: &str,
    value: Option<i16>,
    min: i16,
    max: i16,
) -> Option<i16> {
    let value = value?;
    if (min..=max).contains(&value) {
        Some(value)
    } else {
        fields.add(key, format!("must be between {min} and {max}"));
        None
    }
}

fn time_of_day(fields: &mut FieldErrors, key: &str, raw: Option<&String>) -> Option<Time> {
    let raw = raw?;
    match parse_hhmm(raw) {
        Some(t) => Some(t),
        None => {
            fields.add(key, "must be a 24-hour time HH:MM");
            None
        }
    }
}

impl PropertyInput {
    pub fn validate(&self, creating: bool) -> Result<PropertyPatch, AppError> {
        let mut f = FieldErrors::new();
        let name = match (&self.name, creating) {
            (None, true) => {
                f.add("name", "is required");
                None
            }
            (raw, _) => raw.as_ref().and_then(|n| {
                let trimmed = n.trim();
                if (1..=120).contains(&trimmed.chars().count()) {
                    Some(trimmed.to_owned())
                } else {
                    f.add("name", "must be 1-120 characters");
                    None
                }
            }),
        };

        let timezone = self.timezone.as_ref().and_then(|tz| {
            if validate::timezone_name(tz) {
                Some(tz.clone())
            } else {
                f.add(
                    "timezone",
                    "must be an IANA zone name such as America/New_York",
                );
                None
            }
        });

        let address = self.address.as_ref().map(|a| validate_address(a, &mut f));

        let amenities = self
            .amenities
            .as_ref()
            .and_then(|raw| validate_amenities(raw, &mut f));

        let patch = PropertyPatch {
            name,
            kind: self.kind,
            space_type: self.space_type,
            address,
            timezone,
            bedrooms: range(&mut f, "bedrooms", self.bedrooms, 0, 50),
            bathrooms: range(&mut f, "bathrooms", self.bathrooms, 0, 50),
            half_bathrooms: range(&mut f, "halfBathrooms", self.half_bathrooms, 0, 50),
            max_guests: range(&mut f, "maxGuests", self.max_guests, 1, 100),
            check_in_time: time_of_day(&mut f, "checkInTime", self.check_in_time.as_ref()),
            check_out_time: time_of_day(&mut f, "checkOutTime", self.check_out_time.as_ref()),
            wifi_name: text(&mut f, "wifiName", self.wifi_name.as_ref(), 120),
            wifi_password: secret(
                &mut f,
                "wifiPassword",
                self.wifi_password.as_ref(),
                200,
                creating,
            ),
            door_code: secret(&mut f, "doorCode", self.door_code.as_ref(), 50, creating),
            parking_info: text(&mut f, "parkingInfo", self.parking_info.as_ref(), 2000),
            house_rules: text(&mut f, "houseRules", self.house_rules.as_ref(), 5000),
            amenities,
            notes: text(&mut f, "notes", self.notes.as_ref(), 5000),
        };
        f.into_result()?;
        Ok(patch)
    }
}

fn validate_address(input: &AddressInput, f: &mut FieldErrors) -> Address {
    let limit = |f: &mut FieldErrors, key: &str, raw: &Option<String>, max: usize| -> String {
        match raw {
            Some(v) if v.chars().count() > max => {
                f.add(key, format!("must be at most {max} characters"));
                String::new()
            }
            Some(v) => v.trim().to_owned(),
            None => String::new(),
        }
    };
    let country_code = match input.country_code.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(code) if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) => {
            Some(code.to_owned())
        }
        Some(_) => {
            f.add(
                "address.countryCode",
                "must be two uppercase letters (ISO 3166-1)",
            );
            None
        }
    };
    Address {
        line1: limit(f, "address.line1", &input.line1, 200),
        line2: limit(f, "address.line2", &input.line2, 200),
        city: limit(f, "address.city", &input.city, 100),
        region: limit(f, "address.region", &input.region, 100),
        postal_code: limit(f, "address.postalCode", &input.postal_code, 20),
        country_code,
    }
}

fn validate_amenities(raw: &[String], f: &mut FieldErrors) -> Option<Vec<String>> {
    if raw.len() > MAX_AMENITIES {
        f.add("amenities", format!("at most {MAX_AMENITIES} amenities"));
        return None;
    }
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    for tag in raw {
        let tag = tag.trim().to_lowercase();
        let len = tag.chars().count();
        if len == 0 || len > MAX_AMENITY_LEN {
            f.add(
                "amenities",
                format!("each amenity must be 1-{MAX_AMENITY_LEN} characters"),
            );
            return None;
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    Some(out)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChecklistInput {
    pub items: Vec<ChecklistItemInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChecklistItemInput {
    pub label: String,
}

impl ChecklistInput {
    pub fn validated_labels(&self) -> Result<Vec<String>, AppError> {
        let mut f = FieldErrors::new();
        if self.items.len() > 50 {
            f.add("items", "at most 50 checklist items");
        }
        let labels: Vec<String> = self
            .items
            .iter()
            .map(|i| i.label.trim().to_owned())
            .collect();
        if labels
            .iter()
            .any(|l| !(1..=200).contains(&l.chars().count()))
        {
            f.add("items", "each label must be 1-200 characters");
        }
        f.into_result()?;
        Ok(labels)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItemView {
    pub id: Uuid,
    pub position: i32,
    pub label: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListQuery {
    pub include_archived: Option<bool>,
}

pub fn address_of(row: &super::repo::PropertyRow) -> Address {
    Address {
        line1: row.address_line1.clone(),
        line2: row.address_line2.clone(),
        city: row.city.clone(),
        region: row.region.clone(),
        postal_code: row.postal_code.clone(),
        country_code: row.country_code.clone(),
    }
}
