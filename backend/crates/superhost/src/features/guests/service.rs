use serde_json::json;
use sqlx::PgExecutor;
use superhost_domain::dates::{format_date, format_instant};
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::dto::{
    AffectedBooking, Cancellations, ConversationRef, FavouriteProperty, GuestBase, GuestDetail,
    GuestKind, GuestQuery, GuestReservation, GuestSort, GuestStats, GuestSummary, LiftInput,
    LikelihoodDetail, LikelihoodReasonView, LikelihoodSummary, MoneyAmount, RatingsGiven,
    RestrictionCreated, RestrictionInput, RestrictionSummary, RestrictionView, UserRef,
};
use super::error;
use super::likelihood::{self, LikelihoodInput};
use super::repo::{
    self, After, GuestRow, ListFilter, NewRestriction, RestrictionRow, SetParams, UserRow,
};
use super::restrictions::{self, RestrictionKind};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;

pub const READERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

#[derive(Debug, Clone, Copy, Default)]
pub struct ContactMatch<'a> {
    pub user_id: Option<Uuid>,
    pub email: Option<&'a str>,
    pub phone: Option<&'a str>,
}

fn not_found() -> AppError {
    ApiError::not_found().into()
}

fn internal(detail: &str) -> AppError {
    AppError::internal(detail)
}

fn kind_from_db(raw: &str) -> Result<RestrictionKind, AppError> {
    RestrictionKind::parse(raw).ok_or_else(|| internal("unknown restriction kind in the database"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestKey {
    User(Uuid),
    Email(String),
    Phone(String),
}

impl GuestKey {
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        if let Some(rest) = raw.strip_prefix("u_") {
            return Uuid::parse_str(rest)
                .map(Self::User)
                .map_err(|_| error::malformed_key());
        }
        for (prefix, variant) in [
            ("e_", Self::Email as fn(String) -> Self),
            ("p_", Self::Phone),
        ] {
            if let Some(rest) = raw.strip_prefix(prefix) {
                let hash_ok = rest.len() == 32
                    && rest
                        .chars()
                        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
                return if hash_ok {
                    Ok(variant(rest.to_owned()))
                } else {
                    Err(error::malformed_key())
                };
            }
        }
        Err(error::malformed_key())
    }

    #[must_use]
    pub fn as_key(&self) -> String {
        match self {
            Self::User(id) => format!("u_{id}"),
            Self::Email(hash) => format!("e_{hash}"),
            Self::Phone(hash) => format!("p_{hash}"),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Public service functions for later cards (GE-08, GE-11 and the staff views).
// ---------------------------------------------------------------------------------------------

pub async fn active_restriction_kind(
    ctx: impl PgExecutor<'_>,
    org_id: Uuid,
    contact: &ContactMatch<'_>,
) -> Result<Option<RestrictionKind>, AppError> {
    let mut kinds = active_restriction_kinds(ctx, org_id, std::slice::from_ref(contact)).await?;
    Ok(kinds.pop().flatten())
}

pub async fn active_restriction_kinds(
    ctx: impl PgExecutor<'_>,
    org_id: Uuid,
    contacts: &[ContactMatch<'_>],
) -> Result<Vec<Option<RestrictionKind>>, AppError> {
    if contacts.is_empty() {
        return Ok(Vec::new());
    }
    let user_ids: Vec<Option<Uuid>> = contacts.iter().map(|c| c.user_id).collect();
    let emails: Vec<Option<String>> = contacts
        .iter()
        .map(|c| c.email.map(str::to_owned))
        .collect();
    let phones: Vec<Option<String>> = contacts
        .iter()
        .map(|c| c.phone.map(str::to_owned))
        .collect();
    let rows = repo::active_kinds(ctx, org_id, &user_ids, &emails, &phones).await?;
    let mut kinds = vec![None; contacts.len()];
    for (idx, kind) in rows {
        // `WITH ORDINALITY` numbers rows from 1; the slots are 0-based.
        let index = usize::try_from(idx.saturating_sub(1)).unwrap_or(usize::MAX);
        if let Some(slot) = kinds.get_mut(index) {
            *slot = Some(kind_from_db(&kind)?);
        }
    }
    Ok(kinds)
}

pub async fn guest_key_for_user(
    ctx: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Option<String>, AppError> {
    Ok(repo::guest_key_for_user(ctx, org_id, user_id).await?)
}

pub async fn restriction_for_reservation(
    ctx: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Option<Uuid>,
    email: Option<&str>,
    phone: Option<&str>,
) -> Result<Option<RestrictionKind>, AppError> {
    active_restriction_kind(
        ctx,
        org_id,
        &ContactMatch {
            user_id,
            email,
            phone,
        },
    )
    .await
}

// ---------------------------------------------------------------------------------------------
// List and detail.
// ---------------------------------------------------------------------------------------------

pub async fn list(
    db: &sqlx::PgPool,
    actor: &Actor,
    query: GuestQuery,
) -> Result<Page<GuestSummary>, AppError> {
    require_role(actor, READERS)?;
    let limit = clamp_limit(query.limit);
    let status = query.status.unwrap_or_default();
    let sort = query.sort.unwrap_or_default();
    let q = query.q.as_deref().map(like_pattern).transpose()?;
    let after = decode_after(sort, query.cursor.as_deref())?;
    let rows = repo::list(
        db,
        actor.org_id,
        &ListFilter {
            q,
            status,
            sort,
            after,
            fetch: limit + 1,
        },
    )
    .await?;
    let page = page_from_rows(rows, limit, |row: &GuestRow| cursor_key(sort, row));
    let data = page
        .data
        .iter()
        .map(summary)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Page {
        data,
        next_cursor: page.next_cursor,
    })
}

pub async fn get(db: &sqlx::PgPool, actor: &Actor, raw_key: &str) -> Result<GuestDetail, AppError> {
    require_role(actor, READERS)?;
    let key = GuestKey::parse(raw_key)?;
    let row = repo::get(db, actor.org_id, &key.as_key())
        .await?
        .ok_or_else(not_found)?;
    detail(db, actor.org_id, row).await
}

async fn detail(db: &sqlx::PgPool, org_id: Uuid, row: GuestRow) -> Result<GuestDetail, AppError> {
    let today = row.today;
    let set = set_params(&row);
    let currencies = repo::currency_totals(db, org_id, &row.key).await?;
    let mut paid_spend = Vec::with_capacity(currencies.len());
    let mut refunded = Vec::with_capacity(currencies.len());
    for total in currencies {
        paid_spend.push(MoneyAmount {
            currency: total.currency.clone(),
            amount_minor: total.paid_minor - total.refunded_minor,
        });
        refunded.push(MoneyAmount {
            currency: total.currency,
            amount_minor: total.refunded_minor,
        });
    }
    let favourite_property =
        repo::favourite_property(db, org_id, &row.key)
            .await?
            .map(|favourite| FavouriteProperty {
                id: favourite.property_id,
                name: favourite.name,
                stays: favourite.stays,
            });
    let restrictions = repo::restrictions_for(db, org_id, &set)
        .await?
        .into_iter()
        .map(|restriction| restriction_view(restriction, today))
        .collect::<Result<Vec<_>, _>>()?;
    let reservations = repo::detail_reservations(db, org_id, &row.key)
        .await?
        .into_iter()
        .map(|reservation| GuestReservation {
            id: reservation.id,
            booking_ref: reservation.booking_ref,
            property_id: reservation.property_id,
            property_name: reservation.property_name,
            source: reservation.source,
            status: reservation.status,
            check_in: reservation.check_in,
            check_out: reservation.check_out,
            total_minor: reservation.total_minor,
            currency: reservation.currency,
            payment_status: reservation.payment_status,
            cancelled_by: reservation.cancelled_by,
        })
        .collect();
    let conversations = match row.user_id {
        Some(user_id) => repo::conversations(db, org_id, user_id)
            .await?
            .into_iter()
            .map(|conversation| ConversationRef {
                id: conversation.id,
                status: conversation.status,
                last_message_at: conversation.last_message_at,
            })
            .collect(),
        None => Vec::new(),
    };
    let estimate = likelihood::likelihood(&likelihood_input(&row), today);
    Ok(GuestDetail {
        base: base(&row)?,
        stats: GuestStats {
            nights: row.nights,
            cancellations: Cancellations {
                by_guest: row.cancels_by_guest,
                by_staff: row.cancels_by_staff,
                expired: row.cancels_expired,
            },
            paid_spend,
            refunded,
            ratings_given: RatingsGiven {
                count: row.ratings_count.unwrap_or(0),
                average: row.ratings_average.map(round_one_decimal),
            },
            favourite_property,
        },
        likelihood: LikelihoodDetail {
            score: estimate.score,
            level: estimate.level,
            estimate: true,
            reasons: estimate
                .reasons
                .into_iter()
                .map(|reason| LikelihoodReasonView {
                    code: reason.code,
                    points: reason.points,
                    text: reason.text,
                })
                .collect(),
        },
        reservations,
        restrictions,
        conversations,
    })
}

fn summary(row: &GuestRow) -> Result<GuestSummary, AppError> {
    let estimate = likelihood::likelihood(&likelihood_input(row), row.today);
    Ok(GuestSummary {
        base: base(row)?,
        likelihood: LikelihoodSummary {
            score: estimate.score,
            level: estimate.level,
        },
    })
}

fn base(row: &GuestRow) -> Result<GuestBase, AppError> {
    let restriction = match (
        row.strongest_id,
        row.strongest_kind.as_deref(),
        row.active_count,
    ) {
        (Some(id), Some(kind), count) if count > 0 => Some(RestrictionSummary {
            id,
            kind: kind_from_db(kind)?,
            until_on: row.strongest_until,
        }),
        _ => None,
    };
    let kind = match row.kind.as_str() {
        "registered" => GuestKind::Registered,
        "contact" => GuestKind::Contact,
        _ => return Err(internal("unknown guest kind in the query")),
    };
    Ok(GuestBase {
        id: row.key.clone(),
        kind,
        name: row.name.clone(),
        email: row.email.clone(),
        email_verified: row.email_verified,
        phone: row.phone.clone(),
        phone_verified: row.phone_verified,
        bookings: row.bookings,
        completed_stays: row.completed_stays,
        upcoming: row.upcoming,
        last_stay_on: row.last_stay_on,
        first_seen_at: row.first_seen_at,
        last_seen_at: row.last_seen_at,
        restriction,
    })
}

fn likelihood_input(row: &GuestRow) -> LikelihoodInput {
    LikelihoodInput {
        completed_stays: row.completed_stays,
        last_stay_on: row.last_stay_on,
        upcoming: row.upcoming,
        ratings_count: row.ratings_count.unwrap_or(0),
        ratings_average: row.ratings_average.map(round_one_decimal),
        cancellations_by_guest: row.cancels_by_guest,
        failed_requests: row.failed_requests,
        restricted: row.active_count > 0,
    }
}

fn round_one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn set_params(row: &GuestRow) -> SetParams {
    if row.kind == "registered" {
        SetParams {
            user_id: row.user_id,
            email_norm: row.email_verified.then(|| row.email.clone()).flatten(),
            phone_norm: row.phone_verified.then(|| row.phone.clone()).flatten(),
        }
    } else {
        SetParams {
            user_id: None,
            email_norm: row.contact_email.clone(),
            phone_norm: row.contact_phone.clone(),
        }
    }
}

fn restriction_view(row: RestrictionRow, today: Date) -> Result<RestrictionView, AppError> {
    let kind = kind_from_db(&row.kind)?;
    let active = kind.is_active(row.until_on, row.lifted_at.is_some(), today);
    Ok(RestrictionView {
        id: row.id,
        kind,
        until_on: row.until_on,
        reason: row.reason,
        active,
        created_by: UserRef {
            user_id: row.created_by,
            name: row.created_by_name,
        },
        created_at: row.created_at,
        lifted_at: row.lifted_at,
        lifted_by: row
            .lifted_by
            .zip(row.lifted_by_name)
            .map(|(user_id, name)| UserRef { user_id, name }),
        lift_reason: row.lift_reason,
    })
}

fn like_pattern(raw: &str) -> Result<String, AppError> {
    let value = raw.trim();
    if !(1..=120).contains(&value.chars().count()) {
        let mut fields = FieldErrors::new();
        fields.add("q", "must be 1-120 characters");
        return Err(ApiError::fields(fields).into());
    }
    let escaped = value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Ok(format!("%{escaped}%"))
}

fn invalid_cursor() -> AppError {
    let mut fields = FieldErrors::new();
    fields.add("cursor", "invalid cursor");
    ApiError::fields(fields).into()
}

fn cursor_key(sort: GuestSort, row: &GuestRow) -> SortKey<String, String> {
    let t = match sort {
        GuestSort::LastSeen => format_instant(row.last_seen_at),
        GuestSort::Bookings => row.bookings.to_string(),
        GuestSort::Spend => row.spend_default.to_string(),
    };
    SortKey {
        t,
        i: row.key.clone(),
    }
}

fn decode_after(sort: GuestSort, raw: Option<&str>) -> Result<Option<After>, AppError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let key: SortKey<String, String> = decode_cursor(raw)?;
    match sort {
        GuestSort::LastSeen => {
            let instant = OffsetDateTime::parse(&key.t, &Rfc3339).map_err(|_| invalid_cursor())?;
            Ok(Some(After::LastSeen(instant, key.i)))
        }
        GuestSort::Bookings => {
            let count = key.t.parse::<i64>().map_err(|_| invalid_cursor())?;
            Ok(Some(After::Bookings(count, key.i)))
        }
        GuestSort::Spend => {
            let amount = key.t.parse::<i64>().map_err(|_| invalid_cursor())?;
            Ok(Some(After::Spend(amount, key.i)))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Restrictions.
// ---------------------------------------------------------------------------------------------

pub async fn restrict(
    db: &sqlx::PgPool,
    actor: &Actor,
    raw_key: &str,
    input: RestrictionInput,
) -> Result<RestrictionCreated, AppError> {
    require_role(actor, READERS)?;
    let key = GuestKey::parse(raw_key)?;
    let key_string = key.as_key();
    let mut tx = db.begin().await?;
    let today = repo::org_today(&mut *tx, actor.org_id)
        .await?
        .ok_or_else(|| internal("the organization is missing"))?;
    let values =
        restrictions::validate(input.kind, input.until_on.as_deref(), &input.reason, today)?;
    let (user_id, email_norm, phone_norm, set) = match &key {
        GuestKey::User(user_id) => {
            let user: UserRow = repo::user(&mut *tx, *user_id)
                .await?
                .ok_or_else(not_found)?;
            if repo::is_staff(&mut *tx, actor.org_id, *user_id).await? {
                return Err(error::staff_member());
            }
            // A placeholder phone-account address is no contact at all: never store or match it.
            let email = (user.email_verified
                && !crate::features::notifications::recipient::is_placeholder(&user.email))
            .then(|| user.email.clone());
            let phone = user.phone_verified.then(|| user.phone.clone()).flatten();
            if repo::staff_contact_exists(
                &mut *tx,
                actor.org_id,
                email.as_deref(),
                phone.as_deref(),
            )
            .await?
            {
                return Err(error::staff_member());
            }
            let set = SetParams {
                user_id: Some(user.id),
                email_norm: email.clone(),
                phone_norm: phone.clone(),
            };
            (Some(user.id), email, phone, set)
        }
        GuestKey::Email(_) | GuestKey::Phone(_) => {
            let row = repo::get(&mut *tx, actor.org_id, &key_string)
                .await?
                .ok_or_else(not_found)?;
            if row.kind != "contact" {
                return Err(not_found());
            }
            let email = row.contact_email.clone();
            let phone = row.contact_phone.clone();
            if repo::staff_contact_exists(
                &mut *tx,
                actor.org_id,
                email.as_deref(),
                phone.as_deref(),
            )
            .await?
            {
                return Err(error::staff_member());
            }
            let set = SetParams {
                user_id: None,
                email_norm: email.clone(),
                phone_norm: phone.clone(),
            };
            (None, email, phone, set)
        }
    };
    // Close every open but expired suspension in the set first, then refuse a second active one.
    repo::close_expired_suspensions(&mut *tx, actor.org_id, &set, actor.user_id).await?;
    if repo::active_in_set(&mut *tx, actor.org_id, &set)
        .await?
        .is_some()
    {
        return Err(error::already_restricted());
    }
    let id = repo::insert_restriction(
        &mut *tx,
        actor.org_id,
        &NewRestriction {
            guest_key: &key_string,
            user_id,
            email_norm: email_norm.as_deref(),
            phone_norm: phone_norm.as_deref(),
            kind: values.kind.as_str(),
            until_on: values.until_on,
            reason: &values.reason,
            created_by: actor.user_id,
        },
    )
    .await?;
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "guest.restrict",
            entity_type: "guest_restriction",
            entity_id: Some(id),
            before: None,
            after: Some(restriction_audit(values.kind, values.until_on, &key_string)),
        },
    )
    .await?;
    let affected_bookings = repo::affected_bookings(&mut *tx, actor.org_id, &key_string)
        .await?
        .into_iter()
        .map(|row| AffectedBooking {
            id: row.id,
            booking_ref: row.booking_ref,
            check_in: row.check_in,
            status: row.status,
        })
        .collect();
    let restriction = repo::restriction_by_id(&mut *tx, actor.org_id, id)
        .await?
        .ok_or_else(not_found)?;
    let restriction = restriction_view(restriction, today)?;
    tx.commit().await?;
    Ok(RestrictionCreated {
        restriction,
        affected_bookings,
    })
}

pub async fn lift(
    db: &sqlx::PgPool,
    actor: &Actor,
    raw_key: &str,
    raw_restriction_id: &str,
    input: LiftInput,
) -> Result<RestrictionView, AppError> {
    require_role(actor, READERS)?;
    let key = GuestKey::parse(raw_key)?;
    let restriction_id = Uuid::parse_str(raw_restriction_id.trim())
        .map_err(|_| error::malformed_restriction_id())?;
    let reason = restrictions::validate_lift_reason(&input.reason)?;
    let key_string = key.as_key();
    let mut tx = db.begin().await?;
    let guest = repo::get(&mut *tx, actor.org_id, &key_string)
        .await?
        .ok_or_else(not_found)?;
    let set = set_params(&guest);
    let before = repo::restriction_for_update(&mut *tx, actor.org_id, restriction_id, &set)
        .await?
        .ok_or_else(not_found)?;
    if before.lifted_at.is_some() {
        return Err(error::restriction_already_lifted());
    }
    let kind = kind_from_db(&before.kind)?;
    repo::lift_restriction(
        &mut *tx,
        actor.org_id,
        restriction_id,
        actor.user_id,
        &reason,
    )
    .await?;
    audit::write(
        &mut tx,
        actor.org_id,
        Some(actor.user_id),
        Change {
            action: "guest.lift",
            entity_type: "guest_restriction",
            entity_id: Some(restriction_id),
            before: None,
            after: Some(restriction_audit(kind, before.until_on, &key_string)),
        },
    )
    .await?;
    let after = repo::restriction_by_id(&mut *tx, actor.org_id, restriction_id)
        .await?
        .ok_or_else(not_found)?;
    let view = restriction_view(after, guest.today)?;
    tx.commit().await?;
    Ok(view)
}

fn restriction_audit(
    kind: RestrictionKind,
    until_on: Option<Date>,
    guest_key: &str,
) -> serde_json::Value {
    json!({
        "kind": kind.as_str(),
        "untilOn": until_on.map(format_date),
        "guestKey": guest_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn guest_keys_parse_and_canonicalise() {
        let id = Uuid::new_v4();
        assert_eq!(
            GuestKey::parse(&format!("u_{id}")).unwrap().as_key(),
            format!("u_{id}")
        );
        assert_eq!(
            GuestKey::parse(&format!("u_{}", id.to_string().to_uppercase()))
                .unwrap()
                .as_key(),
            format!("u_{id}"),
            "a user id is canonicalised"
        );
        let hash = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            GuestKey::parse(&format!("e_{hash}")).unwrap().as_key(),
            format!("e_{hash}")
        );
        assert_eq!(
            GuestKey::parse(&format!("p_{hash}")).unwrap().as_key(),
            format!("p_{hash}")
        );
    }

    #[test]
    fn malformed_guest_keys_are_rejected() {
        for raw in [
            "",
            "u_",
            "u_not-a-uuid",
            "e_short",
            "e_0123456789ABCDEF0123456789ABCDEF",
            "p_0123456789abcdef0123456789abcdezz",
            "x_0123456789abcdef0123456789abcdef",
        ] {
            assert!(GuestKey::parse(raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn search_patterns_escape_the_ilike_wildcards() {
        assert_eq!(like_pattern("Ama").unwrap(), "%Ama%");
        assert_eq!(like_pattern("100%").unwrap(), "%100\\%%");
        assert_eq!(like_pattern("a_b").unwrap(), "%a\\_b%");
        assert_eq!(like_pattern("c\\d").unwrap(), "%c\\\\d%");
        assert!(like_pattern("   ").is_err());
        assert!(like_pattern(&"x".repeat(121)).is_err());
    }

    #[test]
    fn averages_round_to_one_decimal() {
        assert_eq!(round_one_decimal(4.25), 4.3);
        assert_eq!(round_one_decimal(4.0), 4.0);
        assert_eq!(round_one_decimal(4.444), 4.4);
    }

    #[test]
    fn restriction_summary_uses_the_strongest_row_only_when_active() {
        let mut row = GuestRow {
            key: "u_00000000-0000-0000-0000-000000000000".to_owned(),
            kind: "registered".to_owned(),
            user_id: None,
            name: "Ama".to_owned(),
            email: Some("ama@example.com".to_owned()),
            email_verified: true,
            phone: None,
            phone_verified: false,
            contact_email: None,
            contact_phone: None,
            bookings: 0,
            completed_stays: 0,
            upcoming: 0,
            nights: 0,
            last_stay_on: None,
            first_seen_at: OffsetDateTime::now_utc(),
            last_seen_at: OffsetDateTime::now_utc(),
            cancels_by_guest: 0,
            cancels_by_staff: 0,
            cancels_expired: 0,
            failed_requests: 0,
            spend_default: 0,
            ratings_count: None,
            ratings_average: None,
            active_count: 1,
            strongest_id: Some(Uuid::nil()),
            strongest_kind: Some("banned".to_owned()),
            strongest_until: None,
            today: date!(2026 - 12 - 01),
        };
        let summary = base(&row).unwrap();
        let restriction = summary.restriction.expect("the ban shows");
        assert_eq!(restriction.kind, RestrictionKind::Banned);

        row.active_count = 0;
        assert!(base(&row).unwrap().restriction.is_none());
    }
}
