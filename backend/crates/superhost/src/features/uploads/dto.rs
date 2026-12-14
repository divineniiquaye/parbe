use reqwest::Url;
use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::enums::{UploadEntity, UploadKind};
use crate::error::AppError;

use super::error::invalid;

pub const MAX_IMAGE_BYTES: i64 = 15 * 1024 * 1024;
pub const MAX_DOCUMENT_BYTES: i64 = 25 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRef {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadView {
    pub id: Uuid,
    pub entity_type: UploadEntity,
    pub entity_id: Uuid,
    pub kind: UploadKind,
    pub url: String,
    pub pathname: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub original_name: String,
    pub caption: String,
    pub is_public: bool,
    pub position: i32,
    pub uploaded_by: UserRef,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UploadInput {
    pub entity_type: UploadEntity,
    pub entity_id: Uuid,
    pub url: String,
    pub pathname: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub original_name: Option<String>,
    pub caption: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UploadPatch {
    pub caption: Option<String>,
    pub is_public: Option<bool>,
    pub position: Option<i32>,
}

impl UploadPatch {
    pub fn changes_anything(&self) -> bool {
        self.caption.is_some() || self.is_public.is_some() || self.position.is_some()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadQuery {
    pub entity_type: Option<UploadEntity>,
    pub entity_id: Option<Uuid>,
}

pub fn classify(content_type: &str) -> Option<(UploadKind, i64)> {
    match content_type {
        "image/jpeg" | "image/png" | "image/webp" | "image/heic" => {
            Some((UploadKind::Image, MAX_IMAGE_BYTES))
        }
        "application/pdf" => Some((UploadKind::Document, MAX_DOCUMENT_BYTES)),
        _ => None,
    }
}

pub fn check_blob_url(raw: &str, pathname: &str) -> Result<(), AppError> {
    const SUFFIX: &str = ".public.blob.vercel-storage.com";
    if raw.len() > 2048 || raw.chars().any(char::is_whitespace) {
        return Err(invalid("url", "must be an https Vercel Blob URL"));
    }
    let Some(rest) = raw.strip_prefix("https://") else {
        return Err(invalid("url", "must use https"));
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let store = host.strip_suffix(SUFFIX).unwrap_or("");
    let store_ok = !store.is_empty()
        && store
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if !store_ok || host.len() != store.len() + SUFFIX.len() {
        return Err(invalid("url", "must be a public Vercel Blob store URL"));
    }
    let url = Url::parse(raw).map_err(|_| invalid("url", "must be an https Vercel Blob URL"))?;
    let plain = url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none();
    if !plain {
        return Err(invalid(
            "url",
            "must be a plain Vercel Blob URL without query, fragment, credentials or port",
        ));
    }
    let path = percent_decode(url.path());
    if path.as_deref().and_then(|p| p.strip_prefix('/')) != Some(pathname) {
        return Err(invalid("url", "must be the blob named by pathname"));
    }
    Ok(())
}

fn percent_decode(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = raw.get(i + 1..i + 3)?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn check_pathname(
    pathname: &str,
    org: Uuid,
    entity_type: &str,
    entity_id: Uuid,
) -> Result<(), AppError> {
    let prefix = format!("org/{org}/{entity_type}/{entity_id}/");
    match pathname.strip_prefix(&prefix) {
        Some(file) if !file.is_empty() && file.len() <= 255 && !file.contains("..") => Ok(()),
        _ => Err(invalid(
            "pathname",
            "must sit under org/<orgId>/<entityType>/<entityId>/",
        )),
    }
}

pub fn entity_name(entity: UploadEntity) -> &'static str {
    match entity {
        UploadEntity::Property => "property",
        UploadEntity::Listing => "listing",
        UploadEntity::MaintenanceTicket => "maintenance_ticket",
        UploadEntity::CleaningTask => "cleaning_task",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_url_path_is_compared_decoded() {
        let org = "11111111-2222-3333-4444-555555555555";
        let pathname = format!("org/{org}/property/p1/my photo.jpg");
        let url = format!(
            "https://abc123xyz.public.blob.vercel-storage.com/org/{org}/property/p1/my%20photo.jpg"
        );
        assert!(check_blob_url(&url, &pathname).is_ok());
        assert!(check_blob_url(&url, "org/other/property/p1/my photo.jpg").is_err());
        assert_eq!(percent_decode("a%2Fb%zz"), None, "bad escape is refused");
        assert_eq!(percent_decode("a%2Fb").as_deref(), Some("a/b"));
    }
}
