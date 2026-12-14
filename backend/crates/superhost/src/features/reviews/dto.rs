use serde::{Deserialize, Serialize};
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::enums::{NotificationStatus, PropertyKind};
use crate::error::AppError;

pub const TOKEN_CHARS: usize = 43;
pub const MAX_PUBLIC_BODY: usize = 8 * 1024;
pub const MAX_COMMENT_CHARS: usize = 2000;
pub const MAX_DISPLAY_NAME_CHARS: usize = 40;
pub const MIN_HIDE_REASON_CHARS: usize = 3;
pub const MAX_HIDE_REASON_CHARS: usize = 500;

fn field_error(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    AppError::from(ApiError::fields(fields))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewQuery {
    pub property_id: Option<Uuid>,
    pub status: Option<ReviewStatusFilter>,
    pub rating: Option<i16>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewStatusFilter {
    Published,
    Hidden,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewProperty {
    pub id: Uuid,
    pub name: String,
    pub kind: PropertyKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRatings {
    pub cleanliness: i16,
    pub accuracy: i16,
    pub communication: i16,
    pub location: i16,
    pub value: i16,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewView {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub booking_ref: Option<String>,
    pub property: ReviewProperty,
    pub guest_name: String,
    pub display_name: String,
    pub overall: i16,
    pub ratings: ReviewRatings,
    pub comment: String,
    pub status: String,
    pub hidden_reason: Option<String>,
    pub hidden_by: Option<StaffRef>,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub hidden_at: Option<OffsetDateTime>,
    pub stay_month: String,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub submitted_at: OffsetDateTime,
}

// One review request as staff see it (`api.md` §25.1).
// Never the token or its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRequestView {
    pub id: Uuid,
    pub kind: String,
    pub requested_by: Option<StaffRef>,
    pub email_status: Option<NotificationStatus>,
    pub sms_status: Option<NotificationStatus>,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub expires_at: OffsetDateTime,
    #[serde(with = "superhost_domain::dates::ser::instant_opt")]
    pub used_at: Option<OffsetDateTime>,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewContacts {
    pub email: bool,
    pub sms: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservationReviewView {
    pub review: Option<ReviewView>,
    pub requests: Vec<ReviewRequestView>,
    pub eligible: bool,
    pub contacts: ReviewContacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCategories {
    pub cleanliness: f64,
    pub accuracy: f64,
    pub communication: f64,
    pub location: f64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryView {
    pub property_id: Uuid,
    pub name: String,
    pub kind: PropertyKind,
    pub published: bool,
    pub count: i64,
    pub average: Option<f64>,
    pub categories: Option<ReviewCategories>,
    pub badge: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewChannel {
    Email,
    Sms,
}

impl ReviewChannel {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Sms => "sms",
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReviewRequestInput {
    #[serde(default)]
    pub channels: Option<Vec<ReviewChannel>>,
}

impl ReviewRequestInput {
    pub fn channels(&self) -> Result<Vec<ReviewChannel>, AppError> {
        match &self.channels {
            None => Ok(vec![ReviewChannel::Email, ReviewChannel::Sms]),
            Some(list) if list.is_empty() => {
                Err(field_error("channels", "choose email, sms or both"))
            }
            Some(list) => {
                let mut channels = Vec::with_capacity(list.len());
                for channel in [ReviewChannel::Email, ReviewChannel::Sms] {
                    if list.contains(&channel) {
                        channels.push(channel);
                    }
                }
                Ok(channels)
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct HideInput {
    pub reason: String,
}

impl HideInput {
    pub fn validate(&self) -> Result<String, AppError> {
        let reason = self.reason.trim();
        if !(MIN_HIDE_REASON_CHARS..=MAX_HIDE_REASON_CHARS).contains(&reason.chars().count()) {
            return Err(field_error("reason", "write 3 to 500 characters"));
        }
        Ok(reason.to_owned())
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyBody {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookupInput {
    pub token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedRatings {
    pub cleanliness: i16,
    pub accuracy: i16,
    pub communication: i16,
    pub location: i16,
    pub value: i16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SubmitInput {
    pub token: String,
    pub overall: i16,
    pub ratings: SubmittedRatings,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitValues {
    pub token: String,
    pub overall: i16,
    pub ratings: SubmittedRatings,
    pub comment: String,
    pub display_name: Option<String>,
}

impl SubmitInput {
    pub fn validate(self) -> Result<SubmitValues, AppError> {
        let mut fields = FieldErrors::new();
        check_token(&self.token, &mut fields);
        let mut check = |field: &str, value: i16| {
            if !(1..=5).contains(&value) {
                fields.add(field, "must be 1 to 5");
            }
        };
        check("overall", self.overall);
        check("ratings.cleanliness", self.ratings.cleanliness);
        check("ratings.accuracy", self.ratings.accuracy);
        check("ratings.communication", self.ratings.communication);
        check("ratings.location", self.ratings.location);
        check("ratings.value", self.ratings.value);
        let comment = self.comment.trim().to_owned();
        if comment.chars().count() > MAX_COMMENT_CHARS {
            fields.add("comment", "use at most 2000 characters");
        }
        let display_name = match self.display_name {
            None => None,
            Some(raw) => {
                let name = raw.trim();
                if name.is_empty() || name.chars().count() > MAX_DISPLAY_NAME_CHARS {
                    fields.add("displayName", "use 1 to 40 characters");
                    None
                } else if name.contains('@') || name.contains("://") {
                    fields.add("displayName", "must not be an email address or a link");
                    None
                } else {
                    Some(name.to_owned())
                }
            }
        };
        fields.into_result().map_err(AppError::from)?;
        Ok(SubmitValues {
            token: self.token,
            overall: self.overall,
            ratings: self.ratings,
            comment,
            display_name,
        })
    }
}

impl LookupInput {
    pub fn validate(self) -> Result<String, AppError> {
        let mut fields = FieldErrors::new();
        check_token(&self.token, &mut fields);
        fields.into_result().map_err(AppError::from)?;
        Ok(self.token)
    }
}

fn check_token(token: &str, fields: &mut FieldErrors) {
    let valid = token.chars().count() == TOKEN_CHARS
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        fields.add("token", "must be 43 base64url characters");
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPhoto {
    pub url: String,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLinkProperty {
    pub title: String,
    pub kind: PropertyKind,
    pub cover_photo: Option<PublicPhoto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicStay {
    #[serde(with = "superhost_domain::dates::ser::date")]
    pub check_in: Date,
    #[serde(with = "superhost_domain::dates::ser::date")]
    pub check_out: Date,
    pub same_day: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLookup {
    pub status: &'static str,
    pub property: PublicLinkProperty,
    pub stay: PublicStay,
    pub guest_first_name: String,
    #[serde(with = "superhost_domain::dates::ser::instant")]
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReceived {
    pub received: bool,
}

#[must_use]
pub fn stay_month(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), u8::from(date.month()))
}

#[must_use]
pub fn first_name(guest_name: &str) -> &str {
    guest_name.split_whitespace().next().unwrap_or("there")
}

#[must_use]
pub fn one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn public_body_error(reason: &str) -> AppError {
    field_error("body", reason)
}

pub fn parse_lookup(bytes: &[u8]) -> Result<LookupInput, AppError> {
    serde_json::from_slice(bytes)
        .map_err(|_| public_body_error("must be a JSON object with a token"))
}

pub fn parse_submit(bytes: &[u8]) -> Result<SubmitInput, AppError> {
    serde_json::from_slice(bytes)
        .map_err(|_| public_body_error("must be a JSON object with a token, overall and ratings"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratings(value: i16) -> SubmittedRatings {
        SubmittedRatings {
            cleanliness: value,
            accuracy: value,
            communication: value,
            location: value,
            value,
        }
    }

    fn submit(token: &str, overall: i16) -> SubmitInput {
        SubmitInput {
            token: token.to_owned(),
            overall,
            ratings: ratings(overall),
            comment: String::new(),
            display_name: None,
        }
    }

    #[test]
    fn a_token_is_43_base64url_characters() {
        let good = "a".repeat(43);
        assert!(submit(&good, 5).validate().is_ok());
        for bad in [
            "a".repeat(42),
            "a".repeat(44),
            format!("{}=", "a".repeat(42)),
        ] {
            let err = submit(&bad, 5).validate().unwrap_err();
            assert_eq!(
                err.to_string(),
                "VALIDATION_ERROR: Some fields are invalid."
            );
        }
    }

    #[test]
    fn scores_outside_one_to_five_are_field_errors() {
        let token = "a".repeat(43);
        for score in [0, 6] {
            let err = submit(&token, score).validate().unwrap_err();
            let AppError::Api(api) = err else {
                panic!("expected an API error");
            };
            let fields = &api.details.unwrap()["fields"];
            assert_eq!(fields["overall"], "must be 1 to 5");
            assert_eq!(fields["ratings.cleanliness"], "must be 1 to 5");
        }
    }

    #[test]
    fn a_display_name_rejects_email_addresses_and_links() {
        let token = "a".repeat(43);
        let bad = [
            "a@b.com".to_owned(),
            "https://x.test".to_owned(),
            "x".repeat(41),
        ];
        for name in &bad {
            let mut input = submit(&token, 5);
            input.display_name = Some(name.clone());
            assert!(input.validate().is_err(), "{name}");
        }
        let mut input = submit(&token, 5);
        input.display_name = Some("  Ama  ".to_owned());
        assert_eq!(
            input.validate().unwrap().display_name.as_deref(),
            Some("Ama")
        );
    }

    #[test]
    fn a_comment_over_two_thousand_characters_is_refused() {
        let token = "a".repeat(43);
        let mut too_long = submit(&token, 5);
        too_long.comment = "x".repeat(MAX_COMMENT_CHARS + 1);
        assert!(too_long.validate().is_err());
        let mut longest = submit(&token, 5);
        longest.comment = "x".repeat(MAX_COMMENT_CHARS);
        assert!(longest.validate().is_ok());
    }

    #[test]
    fn a_hide_reason_is_three_to_five_hundred_characters() {
        let two = HideInput {
            reason: "ab".to_owned(),
        };
        assert!(two.validate().is_err());
        let three = HideInput {
            reason: "  abc  ".to_owned(),
        };
        assert_eq!(three.validate().unwrap(), "abc");
    }

    #[test]
    fn request_channels_default_to_both_and_keep_the_contract_order() {
        let both = ReviewRequestInput { channels: None };
        assert_eq!(
            both.channels().unwrap(),
            vec![ReviewChannel::Email, ReviewChannel::Sms]
        );
        let only_sms = ReviewRequestInput {
            channels: Some(vec![ReviewChannel::Sms, ReviewChannel::Sms]),
        };
        assert_eq!(only_sms.channels().unwrap(), vec![ReviewChannel::Sms]);
        let none = ReviewRequestInput {
            channels: Some(Vec::new()),
        };
        assert!(none.channels().is_err());
    }

    #[test]
    fn stay_months_and_first_names_are_the_contract_forms() {
        assert_eq!(stay_month(time::macros::date!(2026 - 11 - 12)), "2026-11");
        assert_eq!(first_name("Ama Mensah"), "Ama");
        assert_eq!(first_name("   "), "there");
        assert_eq!(one_decimal(4.65), 4.7);
    }
}
