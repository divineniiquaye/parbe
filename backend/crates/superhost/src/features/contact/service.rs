use sqlx::PgPool;
use superhost_domain::ApiError;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use uuid::Uuid;

use super::dto::{ContactInput, ContactPatch, ContactQuery, ContactReceived, ContactView, UserRef};
use super::repo::{self, NewContact};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{ContactStatus, MemberRole};
use crate::error::AppError;
use crate::features::orgs;

const TRIAGERS: &[MemberRole] = &[
    MemberRole::Owner,
    MemberRole::Admin,
    MemberRole::Manager,
    MemberRole::Support,
];
const HOURLY_LIMIT: i64 = 5;
const BURST_SECONDS: f64 = 60.0;

pub async fn submit(db: &PgPool, input: ContactInput) -> Result<ContactReceived, AppError> {
    let values = input.validate()?;
    let org = orgs::service::storefront_org_id(db)
        .await?
        .ok_or_else(|| -> AppError {
            ApiError::business_rule(
                "storefront_not_configured",
                "The website is not ready to receive messages yet.",
            )
            .into()
        })?;

    let window = repo::window(db, org, &values.email).await?;
    if window.in_hour >= HOURLY_LIMIT {
        return Err(rate_limited(
            window.hour_wait.unwrap_or(3600.0),
            "You have sent several messages this hour. Try again later.",
        ));
    }
    if window.burst_wait.is_some_and(|seconds| seconds > 0.0) {
        return Err(rate_limited(
            window.burst_wait.unwrap_or(BURST_SECONDS),
            "Please wait a minute before sending another message.",
        ));
    }

    let mut tx = db.begin().await?;
    let id = repo::insert(
        &mut *tx,
        &NewContact {
            org_id: org,
            name: &values.name,
            email: &values.email,
            phone: values.phone.as_deref(),
            subject: &values.subject,
            message: &values.message,
        },
    )
    .await?;
    audit::write(
        &mut tx,
        org,
        None,
        Change {
            action: "contact.create",
            entity_type: "contact_message",
            entity_id: Some(id),
            before: None,
            after: Some(serde_json::json!({
                "subject": values.subject,
                "email": values.email,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ContactReceived { received: true })
}

pub async fn list(
    db: &PgPool,
    actor: &Actor,
    query: ContactQuery,
) -> Result<Page<ContactView>, AppError> {
    require_role(actor, TRIAGERS)?;
    let limit = clamp_limit(query.limit);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<time::OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let rows = repo::list(db, actor.org_id, query.status, after, limit + 1).await?;
    let page = page_from_rows(rows, limit, |row: &repo::ContactRow| SortKey {
        t: row.created_at,
        i: row.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(view).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    patch: ContactPatch,
) -> Result<ContactView, AppError> {
    require_role(actor, TRIAGERS)?;
    let handled_by = match patch.status {
        ContactStatus::New => None,
        ContactStatus::Read | ContactStatus::Closed => Some(actor.user_id),
    };

    let mut tx = db.begin().await?;
    let before = repo::get_for_update(&mut *tx, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    repo::update_status(&mut *tx, actor.org_id, id, patch.status, handled_by).await?;
    let after = repo::get(&mut *tx, actor.org_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let action = match patch.status {
        ContactStatus::New => "contact.reopen",
        ContactStatus::Read => "contact.read",
        ContactStatus::Closed => "contact.close",
    };
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action,
            entity_type: "contact_message",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "status": before.status })),
            after: Some(serde_json::json!({ "status": after.status })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(view(after))
}

fn rate_limited(seconds: f64, message: &str) -> AppError {
    let retry = seconds.ceil().max(1.0) as i64;
    ApiError::new(429, "RATE_LIMITED", message)
        .with_details(serde_json::json!({ "retryAfterSeconds": retry }))
        .into()
}

fn view(row: repo::ContactRow) -> ContactView {
    ContactView {
        id: row.id,
        name: row.name,
        email: row.email,
        phone: row.phone,
        subject: row.subject,
        message: row.message,
        status: row.status,
        handled_by: row.handled_by.map(|user_id| UserRef {
            user_id,
            name: row.handled_by_name.unwrap_or_default(),
        }),
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}
