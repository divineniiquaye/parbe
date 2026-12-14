use serde_json::{Value, json};
use sqlx::PgPool;
use superhost_domain::ApiError;
use uuid::Uuid;

use super::dto::{DirectListingView, PublishProblem, WebsiteInput, WebsiteView, not_publishable};
use super::repo::{self, DirectListingRow, WebsiteRow};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{ListingStatus, MemberRole};
use crate::error::AppError;

const WRITERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

fn not_found() -> AppError {
    ApiError::not_found().into()
}

pub async fn get(db: &PgPool, actor: &Actor, property_id: Uuid) -> Result<WebsiteView, AppError> {
    let row = repo::get(db, actor.org_id, property_id)
        .await?
        .ok_or_else(not_found)?;
    let direct = repo::direct_listings(db, actor.org_id, property_id).await?;
    Ok(view(row, direct))
}

pub async fn put(
    db: &PgPool,
    actor: &Actor,
    property_id: Uuid,
    input: WebsiteInput,
) -> Result<WebsiteView, AppError> {
    require_role(actor, WRITERS)?;
    let values = input.validate()?;
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, org, property_id)
        .await?
        .ok_or_else(not_found)?;
    let direct = repo::direct_listings(&mut *tx, org, property_id).await?;

    if let Some(slug) = values.slug.as_deref()
        && repo::slug_taken(&mut *tx, org, slug, property_id).await?
    {
        return Err(ApiError::conflict("Another home already uses that web address.").into());
    }

    if values.published {
        let blocking: Vec<PublishProblem> = problems(&before, &direct, values.slug.as_deref())
            .into_iter()
            .filter(|problem| problem.blocks_publishing())
            .collect();
        if !blocking.is_empty() {
            return Err(not_publishable(&blocking));
        }
    }

    repo::update(
        &mut *tx,
        org,
        property_id,
        &repo::WebsiteValues {
            slug: values.slug,
            published: values.published,
            title: values.title,
            summary: values.summary,
            description: values.description,
            neighbourhood: values.neighbourhood,
            min_nights: values.min_nights,
            max_nights: values.max_nights,
        },
    )
    .await?;
    let after = repo::get(&mut *tx, org, property_id)
        .await?
        .ok_or_else(not_found)?;
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: "property.website",
            entity_type: "property",
            entity_id: Some(property_id),
            before: Some(snapshot(&before)),
            after: Some(snapshot(&after)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(after, direct))
}

fn problems(
    row: &WebsiteRow,
    direct: &[DirectListingRow],
    slug: Option<&str>,
) -> Vec<PublishProblem> {
    let mut out = Vec::new();
    let active: Vec<&DirectListingRow> = direct
        .iter()
        .filter(|listing| listing.status == ListingStatus::Active)
        .collect();
    if active.len() != 1 {
        out.push(PublishProblem::NoDirectListing);
    }
    if active.len() == 1
        && active
            .first()
            .is_some_and(|listing| listing.nightly_price_minor <= 0)
    {
        out.push(PublishProblem::ZeroPrice);
    }
    if row.public_photo_count == 0 {
        out.push(PublishProblem::NoPublicPhoto);
    }
    if slug.is_none() {
        out.push(PublishProblem::NoSlug);
    }
    if row.archived_at.is_some() {
        out.push(PublishProblem::Archived);
    }
    out
}

fn view(row: WebsiteRow, direct: Vec<DirectListingRow>) -> WebsiteView {
    let published = row.published_at.is_some();
    let problems = problems(&row, &direct, row.slug.as_deref());
    let listing = direct_listing(&direct);
    WebsiteView {
        property_id: row.property_id,
        public_url_path: row
            .slug
            .as_deref()
            .filter(|_| published)
            .map(|slug| format!("/homes/{slug}")),
        slug: row.slug,
        published,
        published_at: row.published_at,
        title: row.title,
        summary: row.summary,
        description: row.description,
        neighbourhood: row.neighbourhood,
        min_nights: row.min_nights,
        max_nights: row.max_nights,
        direct_listing: listing,
        public_photo_count: row.public_photo_count,
        problems: problems.iter().map(|problem| problem.code()).collect(),
    }
}

fn direct_listing(direct: &[DirectListingRow]) -> Option<DirectListingView> {
    let listing = match direct {
        [only] => only,
        _ => return None,
    };
    Some(DirectListingView {
        id: listing.id,
        status: listing.status,
        nightly_price_minor: listing.nightly_price_minor,
        currency: listing.currency.clone(),
    })
}

fn snapshot(row: &WebsiteRow) -> Value {
    json!({
        "slug": row.slug,
        "published": row.published_at.is_some(),
        "title": row.title,
        "summary": row.summary,
        "description": row.description,
        "neighbourhood": row.neighbourhood,
        "minNights": row.min_nights,
        "maxNights": row.max_nights,
    })
}
