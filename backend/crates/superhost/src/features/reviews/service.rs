use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use superhost_domain::ApiError;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::badges::{self, Aggregate, Badge};
use super::dto::{
    HideInput, LookupInput, PublicLinkProperty, PublicLookup, PublicPhoto, PublicStay,
    ReservationReviewView, ReviewCategories, ReviewChannel, ReviewContacts, ReviewProperty,
    ReviewQuery, ReviewRatings, ReviewRequestInput, ReviewRequestView, ReviewStatusFilter,
    ReviewView, StaffRef, SubmitInput, SummaryView, first_name, one_decimal, stay_month,
};
use super::error;
use super::repo::{self, ListFilter, NewRequest, NewReview};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{MemberRole, ReservationStatus};
use crate::error::AppError;
use crate::features::notifications::events::{Event, Vars};
use crate::features::notifications::fanout::{self, Emit, Recipients};
use crate::features::notifications::service::{
    self as notifications, Context, ReviewRequestMessage, is_ghana_mobile,
};
use crate::features::orgs;
use crate::state::AppState;

pub const REVIEW_ROLES: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];
pub const REVIEW_LINK_DAYS: i64 = 30;
const MANUAL_REQUESTS_PER_DAY: i64 = 3;

#[must_use]
pub fn new_token() -> String {
    let mut bytes = [0_u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

pub async fn list(
    db: &sqlx::PgPool,
    actor: &Actor,
    query: ReviewQuery,
) -> Result<Page<ReviewView>, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    if let Some(rating) = query.rating
        && !(1..=5).contains(&rating)
    {
        let mut fields = superhost_domain::FieldErrors::new();
        fields.add("rating", "must be 1 to 5");
        return Err(ApiError::fields(fields).into());
    }
    let limit = clamp_limit(query.limit);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let status = match query.status.unwrap_or(ReviewStatusFilter::All) {
        ReviewStatusFilter::Published => Some("published"),
        ReviewStatusFilter::Hidden => Some("hidden"),
        ReviewStatusFilter::All => None,
    };
    let filter = ListFilter {
        property_id: query.property_id,
        status,
        rating: query.rating,
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |row: &repo::ReviewRow| SortKey {
        t: row.submitted_at,
        i: row.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(ReviewView::from).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn badge_map(db: &sqlx::PgPool, org_id: Uuid) -> Result<HashMap<Uuid, Badge>, AppError> {
    let rows = repo::badge_aggregates(db, org_id).await?;
    let aggregates: Vec<Aggregate> = rows
        .into_iter()
        .map(|row| Aggregate {
            property_id: row.property_id,
            slug: row.slug,
            kind: row.kind,
            published: row.published,
            count: row.count,
            average: row.average,
        })
        .collect();
    Ok(badges::rank(&aggregates))
}

pub async fn auto_request_due_at(
    db: &sqlx::PgPool,
    org_id: Uuid,
    reservation_id: Uuid,
) -> Result<Option<OffsetDateTime>, AppError> {
    Ok(repo::auto_request_due_at(db, org_id, reservation_id).await?)
}

pub async fn summary(db: &sqlx::PgPool, actor: &Actor) -> Result<Vec<SummaryView>, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    let badges = badge_map(db, actor.org_id).await?;
    let rows = repo::summary(db, actor.org_id).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let categories = match (
                row.average,
                row.cleanliness,
                row.accuracy,
                row.communication,
                row.location,
                row.value,
            ) {
                (Some(_), Some(c), Some(a), Some(m), Some(l), Some(v)) => Some(ReviewCategories {
                    cleanliness: one_decimal(c),
                    accuracy: one_decimal(a),
                    communication: one_decimal(m),
                    location: one_decimal(l),
                    value: one_decimal(v),
                }),
                _ => None,
            };
            SummaryView {
                property_id: row.property_id,
                name: row.name,
                kind: row.kind,
                published: row.published,
                count: row.count,
                average: row.average.map(one_decimal),
                categories,
                badge: badges
                    .get(&row.property_id)
                    .map(|badge| badge.as_str().to_owned()),
            }
        })
        .collect())
}

pub async fn reservation_review(
    db: &sqlx::PgPool,
    actor: &Actor,
    reservation_id: Uuid,
) -> Result<ReservationReviewView, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    let reservation = repo::reservation(db, actor.org_id, reservation_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let review = repo::review_for_reservation(db, actor.org_id, reservation_id).await?;
    let requests = repo::requests_for_reservation(db, actor.org_id, reservation_id).await?;
    let recipients = repo::recipients(db, actor.org_id, reservation_id)
        .await?
        .unwrap_or(repo::Recipients {
            email: None,
            phone: None,
        });
    let eligible = review.is_none() && is_open_for_review(reservation.status);
    Ok(ReservationReviewView {
        review: review.map(ReviewView::from),
        requests: requests.into_iter().map(request_view).collect(),
        eligible,
        contacts: ReviewContacts {
            email: recipients.email.is_some(),
            sms: recipients.phone.as_deref().is_some_and(is_ghana_mobile),
        },
    })
}

pub async fn create_request(
    state: &AppState,
    actor: &Actor,
    reservation_id: Uuid,
    input: ReviewRequestInput,
) -> Result<ReviewRequestView, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    let channels = input.channels()?;
    let db = state.pool()?;
    let reservation = repo::reservation(db, actor.org_id, reservation_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if repo::review_exists_for_reservation(db, actor.org_id, reservation_id).await? {
        return Err(error::already_reviewed());
    }
    if !is_open_for_review(reservation.status) {
        return Err(error::review_not_open());
    }
    let recipients = repo::recipients(db, actor.org_id, reservation_id)
        .await?
        .unwrap_or(repo::Recipients {
            email: None,
            phone: None,
        });
    let email = channels
        .contains(&ReviewChannel::Email)
        .then_some(recipients.email)
        .flatten();
    let sms = channels
        .contains(&ReviewChannel::Sms)
        .then_some(recipients.phone)
        .flatten()
        .filter(|phone| is_ghana_mobile(phone));
    if email.is_none() && sms.is_none() {
        return Err(error::no_contact());
    }
    let window = repo::manual_request_window(db, actor.org_id, reservation_id).await?;
    if window.in_24h >= MANUAL_REQUESTS_PER_DAY {
        return Err(error::rate_limited(window.wait.unwrap_or(24.0 * 3600.0)));
    }

    let token = new_token();
    let token_hash = repo::token_hash(db, &token).await?;
    let expires_at = OffsetDateTime::now_utc() + Duration::days(REVIEW_LINK_DAYS);
    let mut tx = db.begin().await?;
    let id = repo::insert_request(
        &mut *tx,
        &NewRequest {
            org_id: actor.org_id,
            reservation_id,
            kind: "manual",
            token_hash: &token_hash,
            requested_by: Some(actor.user_id),
            expires_at,
        },
    )
    .await?;
    tx.commit().await?;

    let ctx = Context::from_state(state)?;
    let sent = notifications::send_review_request(
        &ctx,
        &ReviewRequestMessage {
            org_id: actor.org_id,
            reservation_id,
            request_id: id,
            token: &token,
            email: email.as_deref(),
            sms: sms.as_deref(),
            guest_first_name: first_name(&reservation.guest_name),
            property_name: &reservation.property_title,
            check_in: reservation.check_in,
            check_out: reservation.check_out,
            same_day: reservation.same_day,
            expires_on: expires_at.date(),
        },
    )
    .await;

    let mut tx = db.begin().await?;
    repo::set_request_statuses(&mut *tx, actor.org_id, id, sent.email, sent.sms).await?;
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "review.request",
            entity_type: "review_request",
            entity_id: Some(id),
            before: None,
            after: Some(serde_json::json!({
                "channels": channels.iter().map(|channel| channel.label()).collect::<Vec<_>>(),
                "emailStatus": sent.email,
                "smsStatus": sent.sms,
            })),
        },
    )
    .await?;
    tx.commit().await?;

    let row = repo::request_by_id(db, actor.org_id, id)
        .await?
        .ok_or_else(|| AppError::internal("the review request disappeared after its insert"))?;
    Ok(request_view(row))
}

pub async fn hide(
    db: &sqlx::PgPool,
    actor: &Actor,
    id: Uuid,
    input: HideInput,
) -> Result<ReviewView, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    let reason = input.validate()?;
    let mut tx = db.begin().await?;
    let before = repo::review_for_update(&mut *tx, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if before.status == "hidden"
        || !repo::hide(&mut *tx, actor.org_id, id, &reason, actor.user_id).await?
    {
        return Err(error::invalid_transition());
    }
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "review.hide",
            entity_type: "review",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "status": before.status })),
            after: Some(serde_json::json!({ "status": "hidden", "reason": reason })),
        },
    )
    .await?;
    tx.commit().await?;
    let after = repo::review_by_id(db, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(ReviewView::from(after))
}

pub async fn unhide(db: &sqlx::PgPool, actor: &Actor, id: Uuid) -> Result<ReviewView, AppError> {
    require_role(actor, REVIEW_ROLES)?;
    let mut tx = db.begin().await?;
    let before = repo::review_for_update(&mut *tx, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if before.status != "hidden" || !repo::unhide(&mut *tx, actor.org_id, id).await? {
        return Err(error::invalid_transition());
    }
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "review.unhide",
            entity_type: "review",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "status": before.status })),
            after: Some(serde_json::json!({ "status": "published" })),
        },
    )
    .await?;
    tx.commit().await?;
    let after = repo::review_by_id(db, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(ReviewView::from(after))
}

pub async fn lookup(db: &sqlx::PgPool, input: LookupInput) -> Result<PublicLookup, AppError> {
    let token = input.validate()?;
    let org = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(error::not_found)?;
    let token_hash = repo::token_hash(db, &token).await?;
    let request = repo::public_request(db, org, &token_hash)
        .await?
        .ok_or_else(error::not_found)?;
    let cover = repo::cover_photo(db, org, request.property_id)
        .await?
        .map(|photo| PublicPhoto {
            url: photo.url,
            caption: photo.caption,
        });
    Ok(PublicLookup {
        status: link_status(
            request.review_id.is_some(),
            request.used_at.is_some(),
            request.expires_at,
        ),
        property: PublicLinkProperty {
            title: request.property_title,
            kind: request.property_kind,
            cover_photo: cover,
        },
        stay: PublicStay {
            check_in: request.check_in,
            check_out: request.check_out,
            same_day: request.same_day,
        },
        guest_first_name: first_name(&request.guest_name).to_owned(),
        expires_at: request.expires_at,
    })
}

pub async fn submit(ctx: &Context<'_>, input: SubmitInput) -> Result<(), AppError> {
    let db = ctx.db;
    let values = input.validate()?;
    let org = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(error::not_found)?;
    let token_hash = repo::token_hash(db, &values.token).await?;

    let mut tx = db.begin().await?;
    let Some(consumed) = repo::consume_token(&mut *tx, org, &token_hash).await? else {
        let state = repo::token_state(&mut *tx, org, &token_hash).await?;
        return Err(match state {
            Some(state) if state.used_at.is_some() => error::review_link_used(),
            Some(state) if state.expires_at <= OffsetDateTime::now_utc() => {
                error::review_link_expired()
            }
            _ => error::not_found(),
        });
    };
    let display_name = values.display_name.clone().unwrap_or_else(|| {
        // The default is the first word of the guest name, cut to the 40 characters the column allows.
        first_name(&consumed.guest_name)
            .chars()
            .take(super::dto::MAX_DISPLAY_NAME_CHARS)
            .collect()
    });
    let insert = repo::insert_review(
        &mut *tx,
        &NewReview {
            org_id: org,
            reservation_id: consumed.reservation_id,
            property_id: consumed.property_id,
            request_id: consumed.request_id,
            guest_user_id: consumed.guest_user_id,
            display_name: &display_name,
            overall: values.overall,
            cleanliness: values.ratings.cleanliness,
            accuracy: values.ratings.accuracy,
            communication: values.ratings.communication,
            location: values.ratings.location,
            value: values.ratings.value,
            comment: &values.comment,
            check_in: consumed.check_in,
        },
    )
    .await;
    let review_id = match insert {
        Ok(id) => id,
        // Another request of this stay already produced the review. Dropping the transaction rolls
        // the consume back, so this token stays readable and answers `already_reviewed` again.
        Err(sqlx::Error::Database(database)) if database.code().as_deref() == Some("23505") => {
            return Err(error::already_reviewed());
        }
        Err(err) => return Err(err.into()),
    };
    audit::write(
        &mut tx,
        org,
        consumed.guest_user_id,
        Change {
            action: "review.submit",
            entity_type: "review",
            entity_id: Some(review_id),
            before: None,
            after: Some(serde_json::json!({
                "overall": values.overall,
                "status": "published",
            })),
        },
    )
    .await?;
    tx.commit().await?;
    notify_submitted(ctx, org, consumed.reservation_id, review_id, values.overall).await;
    Ok(())
}

async fn notify_submitted(
    ctx: &Context<'_>,
    org: Uuid,
    reservation_id: Uuid,
    review_id: Uuid,
    overall: i16,
) {
    let facts = match fanout::reservation_facts(ctx.db, org, reservation_id).await {
        Ok(Some(facts)) => facts,
        Ok(None) => return,
        Err(err) => {
            tracing::error!(error = %err, "the reservation of a new review could not be read");
            return;
        }
    };
    let emit = Emit {
        org_id: org,
        event: Event::StaffReviewSubmitted,
        entity: review_id,
        reservation_id: Some(reservation_id),
        vars: Vars {
            rating: overall.to_string(),
            reservation_id: reservation_id.to_string(),
            property_name: facts.property_name,
            ..Vars::default()
        },
    };
    fanout::emit(ctx, Recipients::Staff, &emit).await;
}

fn is_open_for_review(status: ReservationStatus) -> bool {
    matches!(
        status,
        ReservationStatus::CheckedIn | ReservationStatus::CheckedOut
    )
}

fn link_status(reviewed: bool, used: bool, expires_at: OffsetDateTime) -> &'static str {
    if reviewed {
        "reviewed"
    } else if used {
        "used"
    } else if expires_at <= OffsetDateTime::now_utc() {
        "expired"
    } else {
        "open"
    }
}

// One request row as staff see it.
// Never the token or its hash.
fn request_view(row: repo::RequestRow) -> ReviewRequestView {
    ReviewRequestView {
        id: row.id,
        kind: row.kind,
        requested_by: row.requested_by.map(|user_id| StaffRef {
            user_id,
            name: row.requested_by_name.unwrap_or_default(),
        }),
        email_status: row.email_status,
        sms_status: row.sms_status,
        expires_at: row.expires_at,
        used_at: row.used_at,
        created_at: row.created_at,
    }
}

impl From<repo::ReviewRow> for ReviewView {
    fn from(row: repo::ReviewRow) -> Self {
        Self {
            id: row.id,
            reservation_id: row.reservation_id,
            booking_ref: row.booking_ref,
            property: ReviewProperty {
                id: row.property_id,
                name: row.property_name,
                kind: row.property_kind,
            },
            guest_name: row.guest_name,
            display_name: row.display_name,
            overall: row.overall,
            ratings: ReviewRatings {
                cleanliness: row.cleanliness,
                accuracy: row.accuracy,
                communication: row.communication,
                location: row.location,
                value: row.value,
            },
            comment: row.comment,
            status: row.status,
            hidden_reason: row.hidden_reason,
            hidden_by: row.hidden_by.map(|user_id| StaffRef {
                user_id,
                name: row.hidden_by_name.unwrap_or_default(),
            }),
            hidden_at: row.hidden_at,
            stay_month: stay_month(row.stay_month),
            submitted_at: row.submitted_at,
        }
    }
}
