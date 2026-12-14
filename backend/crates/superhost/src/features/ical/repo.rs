use sqlx::PgExecutor;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct FeedListing {
    pub org_id: Uuid,
    pub listing_id: Uuid,
    pub property_id: Uuid,
}

pub async fn listing_by_token(
    ex: impl PgExecutor<'_>,
    token: &str,
) -> sqlx::Result<Option<FeedListing>> {
    sqlx::query_as(
        "SELECT org_id, id AS listing_id, property_id FROM app.listings WHERE ical_export_token = $1",
    )
    .bind(token)
    .fetch_optional(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExportRow {
    pub kind: String,
    pub id: Uuid,
    pub start_on: Date,
    pub end_on: Date,
}

pub async fn export_rows(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    listing_id: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<ExportRow>> {
    sqlx::query_as(
        "SELECT 'reservation' AS kind, id, check_in AS start_on, check_out AS end_on
           FROM app.reservations
          WHERE org_id = $1 AND property_id = $2
            AND status <> 'cancelled'
            AND stay && daterange($4::date, $5::date, '[)')
            AND NOT (source = 'ical' AND listing_id = $3)
         UNION ALL
         SELECT 'block', id, starts_on, ends_on
           FROM app.blocks
          WHERE org_id = $1 AND property_id = $2
            AND span && daterange($4::date, $5::date, '[)')
            AND NOT (source = 'ical' AND listing_id = $3)
         ORDER BY start_on, kind, id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(listing_id)
    .bind(from)
    .bind(to)
    .fetch_all(ex)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SyncListing {
    pub id: Uuid,
    pub property_id: Uuid,
    pub channel: crate::enums::Channel,
    pub ical_import_url: Option<String>,
}

pub async fn sync_listing(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<SyncListing>> {
    sqlx::query_as(
        "SELECT l.id, l.property_id, l.channel, l.ical_import_url
           FROM app.listings l WHERE l.org_id = $1 AND l.id = $2",
    )
    .bind(org_id)
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn lock_listing(ex: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT true FROM app.listings WHERE org_id = $1 AND id = $2 FOR UPDATE")
        .bind(org_id)
        .bind(id)
        .fetch_optional(ex)
        .await
        .map(|row: Option<bool>| row.is_some())
}

pub async fn record_sync(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    ok: bool,
    error: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.listings
            SET last_synced_at = now(),
                last_sync_status = CASE WHEN $3 THEN 'ok'::app.ical_sync_status ELSE 'error'::app.ical_sync_status END,
                last_sync_error = $4
          WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(id)
    .bind(ok)
    .bind(error)
    .execute(ex)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExistingReservation {
    pub id: Uuid,
    pub check_in: Date,
    pub check_out: Date,
    pub guest_name: String,
    pub notes: String,
    pub status: crate::enums::ReservationStatus,
}

pub async fn reservation_by_uid(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    listing_id: Uuid,
    uid: &str,
) -> sqlx::Result<Option<ExistingReservation>> {
    sqlx::query_as(
        "SELECT id, check_in, check_out, guest_name, notes, status FROM app.reservations
          WHERE org_id = $1 AND listing_id = $2 AND external_uid = $3",
    )
    .bind(org_id)
    .bind(listing_id)
    .bind(uid)
    .fetch_optional(ex)
    .await
}

pub struct ReservationWrite<'a> {
    pub check_in: Date,
    pub check_out: Date,
    pub guest_name: &'a str,
    pub notes: &'a str,
}

pub async fn insert_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    listing_id: Uuid,
    uid: &str,
    w: &ReservationWrite<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.reservations (org_id, property_id, listing_id, source, external_uid, status,
                                       guest_name, guest_count, check_in, check_out, notes)
         VALUES ($1, $2, $3, 'ical', $4, 'confirmed', $5, 1, $6, $7, $8)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(listing_id)
    .bind(uid)
    .bind(w.guest_name)
    .bind(w.check_in)
    .bind(w.check_out)
    .bind(w.notes)
    .fetch_one(ex)
    .await
}

pub async fn update_reservation(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    w: &ReservationWrite<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.reservations
            SET check_in = $2, check_out = $3, guest_name = $4, notes = $5,
                status = CASE WHEN status = 'cancelled' THEN 'confirmed' ELSE status END,
                cancelled_at = NULL
          WHERE id = $1 AND org_id = $6",
    )
    .bind(id)
    .bind(w.check_in)
    .bind(w.check_out)
    .bind(w.guest_name)
    .bind(w.notes)
    .bind(org_id)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn cancel_missing_reservations(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    listing_id: Uuid,
    keep_uids: &[String],
    today: Date,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE app.reservations
            SET status = 'cancelled', cancelled_at = now()
          WHERE org_id = $1 AND listing_id = $2 AND source = 'ical'
            AND status <> 'cancelled' AND check_in >= $4
            AND external_uid <> ALL($3::text[])",
    )
    .bind(org_id)
    .bind(listing_id)
    .bind(keep_uids)
    .bind(today)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExistingBlock {
    pub id: Uuid,
    pub starts_on: Date,
    pub ends_on: Date,
    pub reason: String,
}

pub async fn block_by_uid(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    listing_id: Uuid,
    uid: &str,
) -> sqlx::Result<Option<ExistingBlock>> {
    sqlx::query_as(
        "SELECT id, starts_on, ends_on, reason FROM app.blocks
          WHERE org_id = $1 AND listing_id = $2 AND external_uid = $3",
    )
    .bind(org_id)
    .bind(listing_id)
    .bind(uid)
    .fetch_optional(ex)
    .await
}

pub struct BlockWrite<'a> {
    pub starts_on: Date,
    pub ends_on: Date,
    pub reason: &'a str,
}

pub async fn insert_block(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    property_id: Uuid,
    listing_id: Uuid,
    uid: &str,
    w: &BlockWrite<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO app.blocks (org_id, property_id, listing_id, source, external_uid, starts_on, ends_on, reason)
         VALUES ($1, $2, $3, 'ical', $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(org_id)
    .bind(property_id)
    .bind(listing_id)
    .bind(uid)
    .bind(w.starts_on)
    .bind(w.ends_on)
    .bind(w.reason)
    .fetch_one(ex)
    .await
}

pub async fn update_block(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
    w: &BlockWrite<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE app.blocks SET starts_on = $2, ends_on = $3, reason = $4
          WHERE id = $1 AND org_id = $5",
    )
    .bind(id)
    .bind(w.starts_on)
    .bind(w.ends_on)
    .bind(w.reason)
    .bind(org_id)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn delete_missing_blocks(
    ex: impl PgExecutor<'_>,
    org_id: Uuid,
    listing_id: Uuid,
    keep_uids: &[String],
    today: Date,
) -> sqlx::Result<u64> {
    sqlx::query(
        "DELETE FROM app.blocks
          WHERE org_id = $1 AND listing_id = $2 AND source = 'ical'
            AND starts_on >= $4
            AND external_uid <> ALL($3::text[])",
    )
    .bind(org_id)
    .bind(listing_id)
    .bind(keep_uids)
    .bind(today)
    .execute(ex)
    .await
    .map(|r| r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;
    use time::macros::date;

    async fn fixture(pool: &PgPool) -> (Uuid, Uuid, Uuid, Uuid, Uuid, Uuid) {
        let owner: Uuid = sqlx::query_scalar(
            "INSERT INTO app.users (auth_user_id, email, name) VALUES ('repo-owner', 'repo@example.com', 'R') RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let org_a: Uuid = sqlx::query_scalar(
            "INSERT INTO app.organizations (name, created_by) VALUES ('A', $1) RETURNING id",
        )
        .bind(owner)
        .fetch_one(pool)
        .await
        .unwrap();
        let org_b: Uuid = sqlx::query_scalar(
            "INSERT INTO app.organizations (name, created_by) VALUES ('B', $1) RETURNING id",
        )
        .bind(owner)
        .fetch_one(pool)
        .await
        .unwrap();
        let property: Uuid = sqlx::query_scalar(
            "INSERT INTO app.properties (org_id, name) VALUES ($1, 'P') RETURNING id",
        )
        .bind(org_a)
        .fetch_one(pool)
        .await
        .unwrap();
        let listing: Uuid = sqlx::query_scalar(
            "INSERT INTO app.listings (org_id, property_id, channel, title, currency, ical_export_token)
             VALUES ($1, $2, 'airbnb', 'L', 'USD', $3) RETURNING id",
        )
        .bind(org_a)
        .bind(property)
        .bind("3".repeat(64))
        .fetch_one(pool)
        .await
        .unwrap();
        let stay = insert_reservation(
            pool,
            org_a,
            property,
            listing,
            "UID-STAY",
            &ReservationWrite {
                check_in: date!(2030 - 01 - 10),
                check_out: date!(2030 - 01 - 12),
                guest_name: "Airbnb guest",
                notes: "",
            },
        )
        .await
        .unwrap();
        insert_block(
            pool,
            org_a,
            property,
            listing,
            "UID-BLOCK",
            &BlockWrite {
                starts_on: date!(2030 - 02 - 01),
                ends_on: date!(2030 - 02 - 03),
                reason: "Blocked",
            },
        )
        .await
        .unwrap();
        let block: Uuid =
            sqlx::query_scalar("SELECT id FROM app.blocks WHERE external_uid = 'UID-BLOCK'")
                .fetch_one(pool)
                .await
                .unwrap();
        (org_a, org_b, listing, stay, block, property)
    }

    #[sqlx::test]
    async fn imported_rows_are_only_visible_to_their_own_org(pool: PgPool) {
        let (org_a, org_b, listing, stay, block, _) = fixture(&pool).await;

        assert!(
            reservation_by_uid(&pool, org_a, listing, "UID-STAY")
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            reservation_by_uid(&pool, org_b, listing, "UID-STAY")
                .await
                .unwrap()
                .is_none(),
            "another org's listing id finds nothing"
        );
        assert!(
            block_by_uid(&pool, org_b, listing, "UID-BLOCK")
                .await
                .unwrap()
                .is_none()
        );

        let moved = ReservationWrite {
            check_in: date!(2031 - 05 - 01),
            check_out: date!(2031 - 05 - 02),
            guest_name: "Hijacked",
            notes: "",
        };
        update_reservation(&pool, org_b, stay, &moved)
            .await
            .unwrap();
        let blocked = BlockWrite {
            starts_on: date!(2031 - 06 - 01),
            ends_on: date!(2031 - 06 - 02),
            reason: "Hijacked",
        };
        update_block(&pool, org_b, block, &blocked).await.unwrap();

        let (check_in, guest): (Date, String) =
            sqlx::query_as("SELECT check_in, guest_name FROM app.reservations WHERE id = $1")
                .bind(stay)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            check_in,
            date!(2030 - 01 - 10),
            "the other org cannot move it"
        );
        assert_eq!(guest, "Airbnb guest");
        let reason: String = sqlx::query_scalar("SELECT reason FROM app.blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(reason, "Blocked", "the other org cannot relabel it");
    }
}
