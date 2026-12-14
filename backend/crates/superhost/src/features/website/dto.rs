use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::ListingStatus;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishProblem {
    NoDirectListing,
    ZeroPrice,
    NoPublicPhoto,
    NoSlug,
    Archived,
}

impl PublishProblem {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoDirectListing => "no_direct_listing",
            Self::ZeroPrice => "zero_price",
            Self::NoPublicPhoto => "no_public_photo",
            Self::NoSlug => "no_slug",
            Self::Archived => "archived",
        }
    }

    pub fn blocks_publishing(self) -> bool {
        !matches!(self, Self::NoPublicPhoto)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectListingView {
    pub id: Uuid,
    pub status: ListingStatus,
    pub nightly_price_minor: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteView {
    pub property_id: Uuid,
    pub slug: Option<String>,
    pub published: bool,
    #[serde(serialize_with = "ser::instant_opt::serialize")]
    pub published_at: Option<OffsetDateTime>,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub neighbourhood: String,
    pub min_nights: i16,
    pub max_nights: i16,
    pub direct_listing: Option<DirectListingView>,
    pub public_photo_count: i64,
    pub public_url_path: Option<String>,
    pub problems: Vec<&'static str>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WebsiteInput {
    pub slug: Option<String>,
    pub published: bool,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub neighbourhood: String,
    pub min_nights: i16,
    pub max_nights: i16,
}

#[derive(Debug, Clone)]
pub struct WebsiteValues {
    pub slug: Option<String>,
    pub published: bool,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub neighbourhood: String,
    pub min_nights: i16,
    pub max_nights: i16,
}

impl WebsiteInput {
    pub fn validate(&self) -> Result<WebsiteValues, AppError> {
        let mut f = FieldErrors::new();
        let slug = match &self.slug {
            None => None,
            Some(raw) if valid_slug(raw) => Some(raw.clone()),
            Some(_) => {
                f.add(
                    "slug",
                    "must be 3-80 characters of lowercase words separated by single hyphens",
                );
                None
            }
        };
        text(&mut f, "title", &self.title, 120);
        text(&mut f, "summary", &self.summary, 280);
        text(&mut f, "description", &self.description, 5000);
        text(&mut f, "neighbourhood", &self.neighbourhood, 80);
        if !(1..=30).contains(&self.min_nights) {
            f.add("minNights", "must be between 1 and 30");
        }
        if !(1..=90).contains(&self.max_nights) {
            f.add("maxNights", "must be between 1 and 90");
        }
        if (1..=30).contains(&self.min_nights)
            && (1..=90).contains(&self.max_nights)
            && self.min_nights > self.max_nights
        {
            f.add("maxNights", "must be at least minNights");
        }
        f.into_result()?;
        Ok(WebsiteValues {
            slug,
            published: self.published,
            title: self.title.clone(),
            summary: self.summary.clone(),
            description: self.description.clone(),
            neighbourhood: self.neighbourhood.clone(),
            min_nights: self.min_nights,
            max_nights: self.max_nights,
        })
    }
}

fn valid_slug(raw: &str) -> bool {
    let len = raw.chars().count();
    if !(3..=80).contains(&len) {
        return false;
    }
    raw.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

fn text(f: &mut FieldErrors, key: &str, value: &str, max: usize) {
    if value.chars().count() > max {
        f.add(key, format!("must be at most {max} characters"));
    }
}

pub fn not_publishable(problems: &[PublishProblem]) -> AppError {
    let codes: Vec<&str> = problems.iter().map(|p| p.code()).collect();
    ApiError::business_rule("not_publishable", "This home is not ready to be published.")
        .with_details(serde_json::json!({ "rule": "not_publishable", "problems": codes }))
        .into()
}
