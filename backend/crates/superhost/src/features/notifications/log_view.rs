use std::collections::HashMap;

use sqlx::PgPool;
use superhost_domain::dates::parse_date;
use superhost_domain::pagination::{Page, SortKey, clamp_limit, decode_cursor, page_from_rows};
use superhost_domain::{ApiError, FieldErrors};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::dto::{
    AttemptView, CostAmount, CostView, EventView, LogDetailView, LogQuery, LogView, StatsGroup,
    StatsQuery, StatsView,
};
use super::repo::{self, LogFilter, LogRow};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::MemberRole;
use crate::error::AppError;

pub const TIMEZONE: &str = "Africa/Accra";
const MAX_RANGE_DAYS: i64 = 400;
const DEFAULT_STATS_DAYS: i64 = 7;
const PROVIDERS: [&str; 4] = ["plunk", "appstract_sms", "onesignal", "log"];

fn require_staff_log_role(actor: &Actor) -> Result<(), AppError> {
    require_role(
        actor,
        &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager],
    )
}

pub async fn list(db: &PgPool, actor: &Actor, query: LogQuery) -> Result<Page<LogView>, AppError> {
    require_staff_log_role(actor)?;
    let limit = clamp_limit(query.limit);
    let after = match query.cursor.as_deref() {
        None => None,
        Some(raw) => {
            let key: SortKey<OffsetDateTime, Uuid> = decode_cursor(raw)?;
            Some((key.t, key.i))
        }
    };
    let window = parse_window(query.from.as_deref(), query.to.as_deref())?;
    let filter = LogFilter {
        channel: query.channel,
        status: query.status,
        template: query.template,
        reservation_id: query.reservation_id,
        provider: provider_filter(query.provider.as_deref())?,
        event: event_filter(query.event.as_deref())?,
        route: query.route.map(|route| route.as_str().to_owned()),
        from: window.map(|(from, _)| from),
        to: window.map(|(_, to)| to),
        after,
        fetch: limit + 1,
    };
    let rows = repo::list(db, actor.org_id, &filter).await?;
    let page = page_from_rows(rows, limit, |row: &LogRow| SortKey {
        t: row.created_at,
        i: row.id,
    });
    Ok(Page {
        data: page.data.into_iter().map(LogView::from).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn detail(db: &PgPool, actor: &Actor, id: Uuid) -> Result<LogDetailView, AppError> {
    require_staff_log_role(actor)?;
    let Some(row) = repo::find(db, actor.org_id, id).await? else {
        return Err(ApiError::not_found().into());
    };
    let attempts = repo::attempts_of(db, actor.org_id, row.id).await?;
    let attempt_ids: Vec<Uuid> = attempts.iter().map(|attempt| attempt.id).collect();
    let mut history: HashMap<Uuid, Vec<EventView>> = HashMap::new();
    for event in repo::events_of(db, actor.org_id, &attempt_ids).await? {
        history
            .entry(event.attempt_id)
            .or_default()
            .push(EventView {
                source: event.source,
                status: event.status,
                error_code: event.error_code,
                occurred_at: event.occurred_at,
                applied: event.applied,
            });
    }
    let attempts = attempts
        .into_iter()
        .map(|attempt| AttemptView {
            seq: attempt.seq,
            provider: attempt.provider,
            status: attempt.status,
            provider_message_id: attempt.provider_message_id,
            delivered_via: attempt.delivered_via,
            error_code: attempt.error_code,
            error: attempt.error,
            segments: attempt.segments,
            encoding: attempt.encoding,
            cost: match (attempt.cost_minor, attempt.cost_currency) {
                (Some(amount_minor), Some(currency)) => Some(CostView {
                    amount_minor,
                    currency,
                }),
                _ => None,
            },
            refunded: attempt.refunded,
            test: attempt.test,
            created_at: attempt.created_at,
            sent_at: attempt.sent_at,
            delivered_at: attempt.delivered_at,
            final_at: attempt.final_at,
            events: history.remove(&attempt.id).unwrap_or_default(),
        })
        .collect();
    Ok(LogDetailView {
        entry: LogView::from(row),
        attempts,
    })
}

pub async fn stats(db: &PgPool, actor: &Actor, query: StatsQuery) -> Result<StatsView, AppError> {
    require_staff_log_role(actor)?;
    let (from, to) = match parse_window(query.from.as_deref(), query.to.as_deref())? {
        Some(window) => window,
        None => {
            let today = OffsetDateTime::now_utc().date();
            (
                today - Duration::days(DEFAULT_STATS_DAYS - 1),
                today + Duration::days(1),
            )
        }
    };
    let counts = repo::stats_counts(db, actor.org_id, from, to).await?;
    let costs = repo::stats_costs(db, actor.org_id, from, to).await?;
    let by_channel = counts
        .into_iter()
        .map(|row| StatsGroup {
            cost: costs
                .iter()
                .filter(|cost| cost.channel == row.channel && cost.provider == row.provider)
                .map(|cost| CostAmount {
                    currency: cost.currency.clone(),
                    amount_minor: cost.amount_minor,
                })
                .collect(),
            channel: row.channel,
            provider: row.provider,
            total: row.total,
            delivered: row.delivered,
            failed: row.failed,
            suppressed: row.suppressed,
            pending: row.pending,
            skipped: row.skipped,
            delivered_via_rcs: row.delivered_via_rcs,
            delivered_via_sms: row.delivered_via_sms,
        })
        .collect();
    Ok(StatsView {
        from: iso_date(from),
        to: iso_date(to),
        timezone: TIMEZONE,
        by_channel,
    })
}

fn parse_window(from: Option<&str>, to: Option<&str>) -> Result<Option<(Date, Date)>, AppError> {
    let mut fields = FieldErrors::new();
    let window = match (from, to) {
        (None, None) => return Ok(None),
        (Some(from), Some(to)) => {
            let from = parse_date(from);
            let to = parse_date(to);
            if from.is_none() {
                fields.add("from", "must be a date YYYY-MM-DD");
            }
            if to.is_none() {
                fields.add("to", "must be a date YYYY-MM-DD");
            }
            match (from, to) {
                (Some(from), Some(to)) => {
                    let days = (to - from).whole_days();
                    if !(1..=MAX_RANGE_DAYS).contains(&days) {
                        fields.add("to", "must be after from, by at most 400 days");
                    }
                    Some((from, to))
                }
                _ => None,
            }
        }
        (Some(_), None) => {
            fields.add("to", "must come with from");
            None
        }
        (None, Some(_)) => {
            fields.add("from", "must come with to");
            None
        }
    };
    fields.into_result().map_err(AppError::from)?;
    Ok(window)
}

fn field_error(field: &str, reason: &str) -> AppError {
    let mut fields = FieldErrors::new();
    fields.add(field, reason);
    match fields.into_result() {
        Err(error) => error.into(),
        Ok(()) => ApiError::validation(reason).into(),
    }
}

fn provider_filter(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(provider) if PROVIDERS.contains(&provider) => Ok(Some(provider.to_owned())),
        Some(_) => Err(field_error(
            "provider",
            "must be plunk, appstract_sms, onesignal or log",
        )),
    }
}

fn event_filter(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(event) = raw else {
        return Ok(None);
    };
    let well_formed = event.split('.').count() >= 2
        && event.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        });
    if well_formed {
        return Ok(Some(event.to_owned()));
    }
    Err(field_error(
        "event",
        "must be an event name such as booking.confirmed",
    ))
}

fn iso_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}
