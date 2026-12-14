use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use superhost_domain::pagination::{SortKey, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::{Actor, GuestUser};
use crate::error::AppError;
use crate::features::orgs;

pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 100;
pub const MAX_READ_IDS: usize = 100;

const TITLE_MAX_CHARS: usize = 120;
const BODY_MAX_CHARS: usize = 500;
const LINK_MAX_CHARS: usize = 300;
const DEDUPE_MAX_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Guest,
    Staff,
}

impl Audience {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Guest => "guest",
            Self::Staff => "staff",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub org_id: Uuid,
    pub user_id: Uuid,
    pub audience: Audience,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedQuery {
    pub unread: Option<bool>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InAppView {
    pub id: Uuid,
    pub event: String,
    pub title: String,
    pub body: String,
    pub link_path: Option<String>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub read_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedView {
    pub data: Vec<InAppView>,
    pub next_cursor: Option<String>,
    pub unread_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadInput {
    pub ids: Option<Vec<Uuid>>,
    pub all: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadView {
    pub unread_count: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadTarget {
    Ids(Vec<Uuid>),
    All,
}

impl ReadInput {
    pub fn target(self) -> Result<ReadTarget, AppError> {
        match (self.ids, self.all) {
            (Some(ids), None) if (1..=MAX_READ_IDS).contains(&ids.len()) => {
                Ok(ReadTarget::Ids(ids))
            }
            (Some(_), None) => Err(invalid("ids", "must name 1 to 100 notifications")),
            (None, Some(true)) => Ok(ReadTarget::All),
            _ => Err(invalid("body", "send either ids or all: true")),
        }
    }
}

pub async fn guest_feed(
    db: &PgPool,
    guest: &GuestUser,
    query: FeedQuery,
) -> Result<FeedView, AppError> {
    let org_id = storefront(db).await?;
    feed(db, guest_scope(org_id, guest.user_id), query).await
}

pub async fn guest_read(
    db: &PgPool,
    guest: &GuestUser,
    input: ReadInput,
) -> Result<ReadView, AppError> {
    let org_id = storefront(db).await?;
    read(db, guest_scope(org_id, guest.user_id), input).await
}

pub async fn staff_feed(
    db: &PgPool,
    actor: &Actor,
    query: FeedQuery,
) -> Result<FeedView, AppError> {
    feed(db, staff_scope(actor), query).await
}

pub async fn staff_read(
    db: &PgPool,
    actor: &Actor,
    input: ReadInput,
) -> Result<ReadView, AppError> {
    read(db, staff_scope(actor), input).await
}

#[allow(clippy::too_many_arguments)] // The argument list is fixed by the NT-12 contract (`api.md` §32.6).
pub async fn insert(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    audience: Audience,
    event: &str,
    title: &str,
    body: &str,
    link_path: Option<&str>,
    reservation_id: Option<Uuid>,
    dedupe_key: Option<&str>,
) -> Result<bool, AppError> {
    if !valid_event(event) {
        return Err(AppError::internal("in-app event is not a dotted name"));
    }
    let title = title.trim();
    if title.is_empty() || title.chars().count() > TITLE_MAX_CHARS {
        return Err(AppError::internal("in-app title is out of range"));
    }
    if body.chars().count() > BODY_MAX_CHARS {
        return Err(AppError::internal("in-app body is too long"));
    }
    if link_path.is_some_and(|path| !valid_link_path(path)) {
        return Err(AppError::internal("in-app link path is not a site path"));
    }
    if dedupe_key.is_some_and(|key| key.is_empty() || key.chars().count() > DEDUPE_MAX_CHARS) {
        return Err(AppError::internal("in-app dedupe key is out of range"));
    }
    if carries_contact_detail(title) || carries_contact_detail(body) {
        return Err(AppError::internal("in-app text carries a contact detail"));
    }
    let added = sql::insert(
        ex,
        sql::NewRow {
            org_id,
            user_id,
            audience,
            event,
            title,
            body,
            link_path,
            reservation_id,
            dedupe_key,
        },
    )
    .await?;
    Ok(added)
}

#[must_use]
pub fn valid_link_path(path: &str) -> bool {
    path.chars().count() <= LINK_MAX_CHARS
        && path.starts_with('/')
        && !path.contains("//")
        && path[1..].chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '?' | '=' | '&' | '.' | '%' | '-')
        })
}

fn valid_event(event: &str) -> bool {
    let parts: Vec<&str> = event.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        })
}

#[must_use]
pub fn carries_contact_detail(text: &str) -> bool {
    if text.contains('@') {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut digits_in_row = 0_usize;
    for (index, c) in chars.iter().enumerate() {
        if *c == '+'
            && chars
                .get(index + 1)
                .is_some_and(|next| next.is_ascii_digit())
        {
            return true;
        }
        if c.is_ascii_digit() {
            digits_in_row += 1;
            if digits_in_row >= 9 {
                return true;
            }
        } else {
            digits_in_row = 0;
        }
    }
    false
}

pub(super) async fn storefront(db: &PgPool) -> Result<Uuid, AppError> {
    orgs::service::storefront_org_id(db).await?.ok_or_else(|| {
        ApiError::business_rule("storefront_not_configured", "The website is not open yet.").into()
    })
}

fn guest_scope(org_id: Uuid, user_id: Uuid) -> Scope {
    Scope {
        org_id,
        user_id,
        audience: Audience::Guest,
    }
}

fn staff_scope(actor: &Actor) -> Scope {
    Scope {
        org_id: actor.org_id,
        user_id: actor.user_id,
        audience: Audience::Staff,
    }
}

async fn feed(db: &PgPool, scope: Scope, query: FeedQuery) -> Result<FeedView, AppError> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let rows = sql::list(db, scope, query.unread, after, limit + 1).await?;
    let page = page_from_rows(rows, limit, |row: &sql::Row| SortKey {
        t: row.created_at,
        i: row.id,
    });
    let unread_count = sql::unread_count(db, scope).await?;
    Ok(FeedView {
        data: page.data.into_iter().map(InAppView::from).collect(),
        next_cursor: page.next_cursor,
        unread_count,
    })
}

async fn read(db: &PgPool, scope: Scope, input: ReadInput) -> Result<ReadView, AppError> {
    let target = input.target()?;
    let mut tx = db.begin().await?;
    match target {
        ReadTarget::Ids(ids) => sql::mark_ids(&mut *tx, scope, &ids).await?,
        ReadTarget::All => sql::mark_all(&mut *tx, scope).await?,
    };
    let unread_count = sql::unread_count(&mut *tx, scope).await?;
    tx.commit().await?;
    Ok(ReadView { unread_count })
}

pub(super) fn invalid(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    ApiError::fields(fields).into()
}

impl From<sql::Row> for InAppView {
    fn from(row: sql::Row) -> Self {
        Self {
            id: row.id,
            event: row.event,
            title: row.title,
            body: row.body,
            link_path: row.link_path,
            created_at: row.created_at,
            read_at: row.read_at,
        }
    }
}

mod sql {
    use super::{Audience, OffsetDateTime, PgExecutor, PgPool, Scope, Uuid};

    #[derive(Debug, sqlx::FromRow)]
    pub struct Row {
        pub id: Uuid,
        pub event: String,
        pub title: String,
        pub body: String,
        pub link_path: Option<String>,
        pub read_at: Option<OffsetDateTime>,
        pub created_at: OffsetDateTime,
    }

    pub struct NewRow<'a> {
        pub org_id: Uuid,
        pub user_id: Uuid,
        pub audience: Audience,
        pub event: &'a str,
        pub title: &'a str,
        pub body: &'a str,
        pub link_path: Option<&'a str>,
        pub reservation_id: Option<Uuid>,
        pub dedupe_key: Option<&'a str>,
    }

    pub async fn list(
        db: &PgPool,
        scope: Scope,
        unread: Option<bool>,
        after: Option<(OffsetDateTime, Uuid)>,
        fetch: i64,
    ) -> sqlx::Result<Vec<Row>> {
        let (after_at, after_id) = match after {
            Some((at, id)) => (Some(at), Some(id)),
            None => (None, None),
        };
        sqlx::query_as::<_, Row>(
            "SELECT id, event, title, body, link_path, read_at, created_at
               FROM app.notifications
              WHERE org_id = $1 AND user_id = $2 AND audience = $3
                AND ($4::boolean IS NULL OR (read_at IS NULL) = $4)
                AND ($5::timestamptz IS NULL OR (created_at, id) < ($5, $6::uuid))
              ORDER BY created_at DESC, id DESC
              LIMIT $7",
        )
        .bind(scope.org_id)
        .bind(scope.user_id)
        .bind(scope.audience.as_str())
        .bind(unread)
        .bind(after_at)
        .bind(after_id)
        .bind(fetch)
        .fetch_all(db)
        .await
    }

    pub async fn unread_count<'e>(ex: impl PgExecutor<'e>, scope: Scope) -> sqlx::Result<i64> {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.notifications
              WHERE org_id = $1 AND user_id = $2 AND audience = $3 AND read_at IS NULL",
        )
        .bind(scope.org_id)
        .bind(scope.user_id)
        .bind(scope.audience.as_str())
        .fetch_one(ex)
        .await
    }

    pub async fn mark_ids<'e>(
        ex: impl PgExecutor<'e>,
        scope: Scope,
        ids: &[Uuid],
    ) -> sqlx::Result<u64> {
        sqlx::query(
            "UPDATE app.notifications SET read_at = now()
              WHERE org_id = $1 AND user_id = $2 AND audience = $3
                AND read_at IS NULL AND id = ANY($4)",
        )
        .bind(scope.org_id)
        .bind(scope.user_id)
        .bind(scope.audience.as_str())
        .bind(ids)
        .execute(ex)
        .await
        .map(|done| done.rows_affected())
    }

    pub async fn mark_all<'e>(ex: impl PgExecutor<'e>, scope: Scope) -> sqlx::Result<u64> {
        sqlx::query(
            "UPDATE app.notifications SET read_at = now()
              WHERE org_id = $1 AND user_id = $2 AND audience = $3 AND read_at IS NULL",
        )
        .bind(scope.org_id)
        .bind(scope.user_id)
        .bind(scope.audience.as_str())
        .execute(ex)
        .await
        .map(|done| done.rows_affected())
    }

    pub async fn insert<'e>(ex: impl PgExecutor<'e>, row: NewRow<'_>) -> sqlx::Result<bool> {
        let inserted: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO app.notifications
                 (org_id, user_id, audience, event, title, body, link_path, reservation_id, dedupe_key)
             VALUES ($1, $2, $3, $4, $5, $6, $7,
                     (SELECT r.id FROM app.reservations r WHERE r.id = $8 AND r.org_id = $1), $9)
             ON CONFLICT (user_id, dedupe_key) WHERE dedupe_key IS NOT NULL DO NOTHING
             RETURNING id",
        )
        .bind(row.org_id)
        .bind(row.user_id)
        .bind(row.audience.as_str())
        .bind(row.event)
        .bind(row.title)
        .bind(row.body)
        .bind(row.link_path)
        .bind(row.reservation_id)
        .bind(row.dedupe_key)
        .fetch_optional(ex)
        .await?;
        Ok(inserted.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_paths_follow_the_site_path_rule() {
        for ok in [
            "/",
            "/bookings/EB-7K3Q9P",
            "/?chat=open",
            "/reservations/abc_1.2%20x&y=2",
        ] {
            assert!(valid_link_path(ok), "{ok} is a site path");
        }
        for bad in [
            "",
            "bookings",
            "https://x.test/a",
            "//evil.test",
            "/a//b",
            "/a b",
            "/é",
        ] {
            assert!(!valid_link_path(bad), "{bad:?} is refused");
        }
    }

    #[test]
    fn events_are_dotted_lower_case_names() {
        assert!(valid_event("booking.confirmed"));
        assert!(valid_event("staff.sms_balance_low"));
        assert!(!valid_event("booking"));
        assert!(!valid_event("booking.Confirmed"));
        assert!(!valid_event("booking..confirmed"));
        assert!(!valid_event(".confirmed"));
    }

    #[test]
    fn contact_details_are_spotted_and_ordinary_text_is_not() {
        assert!(carries_contact_detail("Reply to ama@guest.test"));
        assert!(carries_contact_detail("Call +233 24 123 4567"));
        assert!(carries_contact_detail("Code 0244123456"));
        assert!(!carries_contact_detail(
            "Villa, 2 to 4 Dec. Pay to secure your stay."
        ));
        assert!(!carries_contact_detail(
            "GHS 2,850.00 for EB-7K3Q9P on 2026-12-02"
        ));
    }

    #[test]
    fn a_read_names_exactly_one_target() {
        let id = Uuid::new_v4();
        let ids = ReadInput {
            ids: Some(vec![id]),
            all: None,
        };
        assert_eq!(ids.target().ok(), Some(ReadTarget::Ids(vec![id])));
        let all = ReadInput {
            ids: None,
            all: Some(true),
        };
        assert_eq!(all.target().ok(), Some(ReadTarget::All));
        for bad in [
            ReadInput {
                ids: None,
                all: None,
            },
            ReadInput {
                ids: Some(vec![]),
                all: None,
            },
            ReadInput {
                ids: Some(vec![id]),
                all: Some(true),
            },
            ReadInput {
                ids: None,
                all: Some(false),
            },
            ReadInput {
                ids: Some(vec![id; 101]),
                all: None,
            },
        ] {
            assert!(bad.target().is_err());
        }
    }
}
