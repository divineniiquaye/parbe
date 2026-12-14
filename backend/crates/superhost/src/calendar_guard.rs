use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use superhost_domain::ApiError;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::audit::{self, Change};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: Date,
    pub end: Date,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: Uuid,
    #[serde(serialize_with = "superhost_domain::dates::ser::date::serialize")]
    pub start: Date,
    #[serde(serialize_with = "superhost_domain::dates::ser::date::serialize")]
    pub end: Date,
}

#[derive(sqlx::FromRow)]
struct ConflictRow {
    kind: String,
    id: Uuid,
    start_on: Date,
    end_on: Date,
}

pub async fn lock_active_property(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
) -> Result<(), AppError> {
    let archived: Option<bool> = sqlx::query_scalar(
        "SELECT archived_at IS NOT NULL FROM app.properties
         WHERE id = $1 AND org_id = $2
         FOR UPDATE",
    )
    .bind(property_id)
    .bind(org_id)
    .fetch_optional(&mut *conn)
    .await?;
    match archived {
        None => Err(ApiError::not_found().into()),
        Some(true) => Err(ApiError::business_rule(
            "property_archived",
            "This property is archived and cannot take new bookings.",
        )
        .into()),
        Some(false) => {
            sweep_expired_holds(&mut *conn, org_id, property_id).await?;
            Ok(())
        }
    }
}

#[derive(sqlx::FromRow)]
struct ExpiredHold {
    id: Uuid,
    booking_ref: Option<String>,
    hold_expires_at: Option<OffsetDateTime>,
}

async fn sweep_expired_holds(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
) -> Result<(), AppError> {
    let expired: Vec<ExpiredHold> = sqlx::query_as(
        "UPDATE app.reservations
            SET status = 'cancelled',
                cancelled_by = 'system',
                cancel_reason = 'hold_expired',
                cancelled_at = clock_timestamp()
          WHERE org_id = $1 AND property_id = $2
            AND source = 'website' AND status = 'tentative'
            AND hold_expires_at <= clock_timestamp()
          RETURNING id, booking_ref, hold_expires_at",
    )
    .bind(org_id)
    .bind(property_id)
    .fetch_all(&mut *conn)
    .await?;

    for hold in expired {
        audit::write(
            &mut *conn,
            org_id,
            None,
            Change {
                action: "reservation.expire",
                entity_type: "reservation",
                entity_id: Some(hold.id),
                before: Some(json!({
                    "status": "tentative",
                    "bookingRef": hold.booking_ref,
                    "holdExpiresAt": hold.hold_expires_at,
                })),
                after: Some(json!({
                    "status": "cancelled",
                    "cancelledBy": "system",
                    "cancelReason": "hold_expired",
                })),
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn find_conflicts(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
    span: Span,
    exclude: Option<Uuid>,
) -> Result<Vec<Conflict>, AppError> {
    let rows: Vec<ConflictRow> = sqlx::query_as(
        "SELECT 'reservation' AS kind, id, check_in AS start_on, check_out AS end_on
           FROM app.reservations
          WHERE org_id = $5 AND property_id = $1
            AND status <> 'cancelled'
            AND stay && daterange($2::date, $3::date, '[)')
            AND ($4::uuid IS NULL OR id <> $4)
         UNION ALL
         SELECT 'block', id, starts_on, ends_on
           FROM app.blocks
          WHERE org_id = $5 AND property_id = $1
            AND span && daterange($2::date, $3::date, '[)')
            AND ($4::uuid IS NULL OR id <> $4)
         ORDER BY start_on, kind, id",
    )
    .bind(property_id)
    .bind(span.start)
    .bind(span.end)
    .bind(exclude)
    .bind(org_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Conflict {
            kind: r.kind,
            id: r.id,
            start: r.start_on,
            end: r.end_on,
        })
        .collect())
}

pub async fn ensure_free(
    conn: &mut PgConnection,
    org_id: Uuid,
    property_id: Uuid,
    span: Span,
    exclude: Option<Uuid>,
) -> Result<(), AppError> {
    let conflicts = find_conflicts(conn, org_id, property_id, span, exclude).await?;
    if conflicts.is_empty() {
        return Ok(());
    }
    Err(conflict_error(&conflicts).into())
}

pub fn conflict_error(conflicts: &[Conflict]) -> ApiError {
    let list: Value = serde_json::to_value(conflicts).unwrap_or_else(|_| json!([]));
    ApiError::calendar_conflict(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_serializes_with_contract_field_names() {
        let c = Conflict {
            kind: "reservation".into(),
            id: Uuid::nil(),
            start: time::macros::date!(2026 - 12 - 10),
            end: time::macros::date!(2026 - 12 - 12),
        };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["type"], "reservation");
        assert_eq!(v["start"], "2026-12-10");
        assert_eq!(v["end"], "2026-12-12");
    }

    #[test]
    fn conflict_error_is_409_calendar_conflict() {
        let err = conflict_error(&[]);
        assert_eq!(err.status, 409);
        assert_eq!(err.code, "CALENDAR_CONFLICT");
    }
}

#[cfg(test)]
mod org_scoping {
    use super::*;
    use sqlx::PgPool;
    use time::macros::date;

    #[sqlx::test]
    async fn conflicts_are_scoped_to_the_org(pool: PgPool) {
        let owner: Uuid = sqlx::query_scalar(
            "INSERT INTO app.users (auth_user_id, email, name) VALUES ('guard-owner', 'guard@example.com', 'G') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let mut orgs = Vec::new();
        for name in ["A", "B"] {
            orgs.push(
                sqlx::query_scalar::<_, Uuid>(
                    "INSERT INTO app.organizations (name, created_by) VALUES ($1, $2) RETURNING id",
                )
                .bind(name)
                .bind(owner)
                .fetch_one(&pool)
                .await
                .unwrap(),
            );
        }
        let (org_a, org_b) = (orgs[0], orgs[1]);
        let property: Uuid = sqlx::query_scalar(
            "INSERT INTO app.properties (org_id, name) VALUES ($1, 'P') RETURNING id",
        )
        .bind(org_a)
        .fetch_one(&pool)
        .await
        .unwrap();
        let listing: Uuid = sqlx::query_scalar(
            "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
             VALUES ($1, $2, 'airbnb', 'L', 'USD', $3) RETURNING id",
        )
        .bind(org_a)
        .bind(property)
        .bind("4".repeat(64))
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO app.reservations (org_id, property_id, listing_id, guest_name, check_in, check_out)
             VALUES ($1, $2, $3, 'Guest', $4, $5)",
        )
        .bind(org_a)
        .bind(property)
        .bind(listing)
        .bind(date!(2030 - 01 - 10))
        .bind(date!(2030 - 01 - 12))
        .execute(&pool)
        .await
        .unwrap();

        let span = Span {
            start: date!(2030 - 01 - 11),
            end: date!(2030 - 01 - 13),
        };
        let mut conn = pool.acquire().await.unwrap();
        let own = find_conflicts(&mut conn, org_a, property, span, None)
            .await
            .unwrap();
        assert_eq!(own.len(), 1, "the owning org sees the overlap");
        let foreign = find_conflicts(&mut conn, org_b, property, span, None)
            .await
            .unwrap();
        assert!(
            foreign.is_empty(),
            "another org sees nothing at that property"
        );
    }
}
