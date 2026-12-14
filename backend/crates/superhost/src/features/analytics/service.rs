// The ingest request's IP and user agent are used only to compute the salted visitor hash.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sqlx::PgPool;
use superhost_domain::dates::parse_date;
use time::Duration;
use uuid::Uuid;

use super::dto::{
    Amounted, CancelledAfterPayment, ChatSummary, Counted, CountryRow, CurrencyTotals, DeviceRow,
    FinanceCategory, FinanceCurrency, FinanceDay, FinancePayments, FinanceProperty, FinanceReport,
    Funnel, Losses, OccupancySummary, OperationsReport, PageView, PaymentDay, PaymentsReport,
    PropertiesReport, PropertyRow, RangeQuery, ReferrerRow, RevenueRow, ReviewSummary, SourceCount,
    TIMEZONE, TopPage, TrafficDay, TrafficReport, TrafficTotals, Window,
};
use super::error::invalid_range;
use super::ingest;
use super::repo;
use crate::auth::Actor;
use crate::authz;
use crate::enums::MemberRole;
use crate::error::AppError;
use crate::features::expenses::service as expense_service;
use crate::features::orgs;
use crate::state::AppState;

const REPORTERS: [MemberRole; 3] = [MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];

const DEFAULT_RANGE_DAYS: i64 = 30;

// ---------------------------------------------------------------------------------------------
// Ingest
// ---------------------------------------------------------------------------------------------

pub async fn ingest(state: &AppState, payload: PageView) -> Result<(), AppError> {
    payload.validate()?;
    let db = state.pool()?;
    // No storefront: nothing to attribute the view to. The beacon still sees `204`.
    let Some(org_id) = orgs::service::storefront_org_id(db).await? else {
        return Ok(());
    };

    // `data-model.md` §10.9.6: GPC, an empty user agent and every bot pattern never store a row.
    // The checks run before the salt, so a bot cannot even create one.
    if payload.gpc || payload.user_agent.trim().is_empty() || ingest::is_bot(&payload.user_agent) {
        return Ok(());
    }

    let path = ingest::normalise_path(&payload.path);
    let device = ingest::device_class(&payload.user_agent);
    let country = ingest::country_code(&payload.country);
    let referrer = ingest::referrer_host(&payload.referrer, state.web_url.as_deref());

    repo::ensure_today_salt(db, &fresh_salt()).await?;
    let visitor_hash = repo::visitor_hash(db, &payload.ip, &payload.user_agent).await?;

    // §10.9.6 caps: the 121st event per visitor hash per hour and the 1001st `/other` per day.
    if repo::visitor_events_last_hour(db, org_id, &visitor_hash).await?
        >= ingest::MAX_EVENTS_PER_VISITOR_HOUR
    {
        return Ok(());
    }
    if path == ingest::OTHER
        && repo::other_events_today(db, org_id).await? >= ingest::MAX_OTHER_PER_DAY
    {
        return Ok(());
    }

    let property_id = match ingest::property_slug(&path) {
        Some(slug) => repo::published_property_by_slug(db, org_id, slug).await?,
        None => None,
    };
    repo::insert_event(
        db,
        repo::NewEvent {
            org_id,
            path: &path,
            property_id,
            referrer_host: referrer.as_deref(),
            country_code: country.as_deref(),
            device,
            visitor_hash: &visitor_hash,
        },
    )
    .await?;
    Ok(())
}

fn fresh_salt() -> [u8; 32] {
    let mut salt = [0u8; 32];
    salt[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    salt[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    salt
}

// ---------------------------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------------------------

pub async fn traffic(
    db: &PgPool,
    actor: &Actor,
    query: &RangeQuery,
) -> Result<TrafficReport, AppError> {
    authz::require_role(actor, &REPORTERS)?;
    let window = window(db, query).await?;

    let totals = repo::traffic_totals(db, actor.org_id, window.from, window.to).await?;
    let daily = repo::traffic_daily(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| TrafficDay {
            date: row.date,
            visitors: row.visitors,
            page_views: row.page_views,
        })
        .collect();
    let top_pages = repo::traffic_top_pages(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| TopPage {
            path: row.path,
            page_views: row.page_views,
            visitors: row.visitors,
        })
        .collect();
    let referrers = repo::traffic_referrers(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| ReferrerRow {
            host: row.host,
            visitors: row.visitors,
        })
        .collect();
    let countries = repo::traffic_countries(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| CountryRow {
            country_code: row.country_code,
            visitors: row.visitors,
        })
        .collect();
    let devices = devices(repo::traffic_devices(db, actor.org_id, window.from, window.to).await?);

    Ok(TrafficReport {
        from: window.from,
        to: window.to,
        timezone: TIMEZONE,
        totals: TrafficTotals {
            visitors: totals.visitors,
            page_views: totals.page_views,
        },
        daily,
        top_pages,
        referrers,
        countries,
        devices,
    })
}

fn devices(rows: Vec<repo::DeviceRow>) -> Vec<DeviceRow> {
    let counts: HashMap<String, i64> = rows
        .into_iter()
        .map(|row| (row.device, row.visitors))
        .collect();
    ["mobile", "tablet", "desktop"]
        .into_iter()
        .map(|device| DeviceRow {
            device,
            visitors: counts.get(device).copied().unwrap_or(0),
        })
        .collect()
}

pub async fn properties(
    db: &PgPool,
    actor: &Actor,
    query: &RangeQuery,
) -> Result<PropertiesReport, AppError> {
    authz::require_role(actor, &REPORTERS)?;
    let window = window(db, query).await?;
    let data = repo::property_rows(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| PropertyRow {
            property_id: row.id,
            name: row.name,
            kind: row.kind,
            published: row.published,
            views: row.views,
            visitors: row.visitors,
            booking_starts: row.booking_starts,
            requests: row.requests,
            confirmed: row.confirmed,
            paid: row.paid,
            conversion_percent: percent(row.requests, row.visitors),
        })
        .collect();
    Ok(PropertiesReport {
        from: window.from,
        to: window.to,
        timezone: TIMEZONE,
        data,
    })
}

pub async fn payments(
    db: &PgPool,
    actor: &Actor,
    query: &RangeQuery,
) -> Result<PaymentsReport, AppError> {
    authz::require_role(actor, &REPORTERS)?;
    let window = window(db, query).await?;
    let by_currency = repo::payment_currencies(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| CurrencyTotals {
            currency: row.currency,
            successful: Amounted {
                count: row.successful_count,
                amount_minor: row.successful_minor,
            },
            failed: Counted {
                count: row.failed_count,
            },
            abandoned: Counted {
                count: row.abandoned_count,
            },
            pending: Counted {
                count: row.pending_count,
            },
            refunded: Amounted {
                count: row.refunded_count,
                amount_minor: row.refunded_minor,
            },
            net_minor: row.successful_minor - row.refunded_minor,
        })
        .collect();
    let daily = repo::payment_days(db, actor.org_id, window.from, window.to)
        .await?
        .into_iter()
        .map(|row| PaymentDay {
            date: row.date,
            currency: row.currency,
            paid_minor: row.paid_minor,
            refunded_minor: row.refunded_minor,
        })
        .collect();
    Ok(PaymentsReport {
        from: window.from,
        to: window.to,
        timezone: TIMEZONE,
        by_currency,
        daily,
    })
}

pub async fn operations(
    db: &PgPool,
    actor: &Actor,
    query: &RangeQuery,
) -> Result<OperationsReport, AppError> {
    authz::require_role(actor, &REPORTERS)?;
    let window = window(db, query).await?;
    let org = actor.org_id;

    let events = repo::funnel_events(db, org, window.from, window.to).await?;
    let stays = repo::funnel_stays(db, org, window.from, window.to).await?;
    let sources = repo::requests_by_source(db, org, window.from, window.to).await?;
    let occupancy = repo::occupancy(db, org, window.from, window.to).await?;
    let revenue = repo::revenue(db, org, window.from, window.to).await?;
    let reviews = repo::reviews(db, org, window.from, window.to).await?;
    let requests_sent = repo::review_requests_sent(db, org, window.from, window.to).await?;
    let chat = repo::chat(db, org, window.from, window.to).await?;

    let capacity = occupancy.properties * window.days();
    let available_nights = (capacity - occupancy.blocked_nights).max(0);
    let occupancy_percent = if capacity == 0 {
        0.0
    } else {
        round_one(occupancy.booked_nights as f64 * 100.0 / capacity as f64)
    };

    Ok(OperationsReport {
        from: window.from,
        to: window.to,
        timezone: TIMEZONE,
        funnel: Funnel {
            property_views: events.property_views,
            booking_starts: events.booking_starts,
            requests: stays.requests,
            confirmed: stays.confirmed,
            paid: stays.paid,
            completed: stays.completed,
        },
        requests_by_source: source_counts(sources),
        occupancy: OccupancySummary {
            booked_nights: occupancy.booked_nights,
            available_nights,
            percent: occupancy_percent,
        },
        revenue: revenue
            .into_iter()
            .map(|row| RevenueRow {
                currency: row.currency,
                paid_minor: row.paid_minor,
                refunded_minor: row.refunded_minor,
                net_minor: row.paid_minor - row.refunded_minor,
            })
            .collect(),
        reviews: ReviewSummary {
            submitted: reviews.submitted,
            published: reviews.published,
            hidden: reviews.hidden,
            average: reviews.average.map(round_one),
            requests_sent,
        },
        chat: ChatSummary {
            conversations: chat.conversations,
            visitor_messages: chat.visitor_messages,
            staff_messages: chat.staff_messages,
            median_first_reply_minutes: chat.median_first_reply_minutes,
            escalations: chat.escalations,
        },
    })
}

pub async fn finance(
    db: &PgPool,
    actor: &Actor,
    query: &RangeQuery,
) -> Result<FinanceReport, AppError> {
    authz::require_role(actor, &REPORTERS)?;
    let window = window(db, query).await?;
    let (from, to, org) = (window.from, window.to, actor.org_id);

    let attempts = repo::payment_currencies(db, org, from, to).await?;
    let paid_days = repo::payment_days(db, org, from, to).await?;
    let cancelled = repo::cancelled_after_payment(db, org, from, to).await?;
    let missed = repo::missed(db, org, from, to).await?;
    let outstanding = repo::outstanding(db, org).await?;
    let booked = repo::reservation_currencies(db, org, from, to).await?;
    let property_money = repo::property_money(db, org, from, to).await?;
    let expenses = expense_service::totals(db, actor, from, to).await?;

    // A currency is listed only when it has an attempt, a refund, an expense or a reservation in range
    // (`api.md` §34). Outstanding is point-in-time: it is read for the listed currencies only.
    let mut codes: BTreeSet<String> = BTreeSet::new();
    codes.extend(attempts.iter().map(|row| row.currency.clone()));
    codes.extend(expenses.by_currency.iter().map(|row| row.currency.clone()));
    codes.extend(cancelled.iter().map(|row| row.currency.clone()));
    codes.extend(missed.iter().map(|row| row.currency.clone()));
    codes.extend(booked);

    let mut by_currency = Vec::with_capacity(codes.len());
    for code in &codes {
        let attempt = attempts.iter().find(|row| &row.currency == code);
        let spend = expenses
            .by_currency
            .iter()
            .find(|row| &row.currency == code);
        let cancel = cancelled.iter().find(|row| &row.currency == code);

        let collected = attempt.map_or(0, |row| row.successful_minor);
        let refunded = attempt.map_or(0, |row| row.refunded_minor);
        let successful = attempt.map_or(0, |row| row.successful_count);
        let failed = attempt.map_or(0, |row| row.failed_count);
        let abandoned = attempt.map_or(0, |row| row.abandoned_count);
        let pending = attempt.map_or(0, |row| row.pending_count);
        let expenses_minor = spend.map_or(0, |row| row.total_minor);
        let net_revenue = collected - refunded;

        by_currency.push(FinanceCurrency {
            currency: code.clone(),
            collected_minor: collected,
            refunded_minor: refunded,
            net_revenue_minor: net_revenue,
            expenses_minor,
            expenses_by_group: spend.map(|row| row.by_group).unwrap_or_default(),
            net_after_costs_minor: net_revenue - expenses_minor,
            losses_minor: Losses { refunds: refunded },
            cancelled_after_payment: CancelledAfterPayment {
                count: cancel.map_or(0, |row| row.cancelled_count),
                paid_minor: cancel.map_or(0, |row| row.paid_minor),
                kept_minor: cancel.map_or(0, |row| row.kept_minor),
            },
            missed_minor: amount_of(&missed, code),
            outstanding_minor: amount_of(&outstanding, code),
            payments: FinancePayments {
                successful,
                failed,
                abandoned,
                pending,
                success_rate_percent: success_rate(successful, failed, abandoned),
            },
            average_booking_minor: (successful > 0).then(|| average_minor(collected, successful)),
        });
    }

    // Expenses are read one Accra day at a time, through the same totals the expenses page uses.
    let mut daily = Vec::new();
    let mut day = from;
    while day < to {
        let next = day + Duration::days(1);
        let spent = expense_service::totals(db, actor, day, next).await?;
        for code in &codes {
            let paid = paid_days
                .iter()
                .find(|row| row.date == day && &row.currency == code);
            daily.push(FinanceDay {
                date: day,
                currency: code.clone(),
                collected_minor: paid.map_or(0, |row| row.paid_minor),
                refunded_minor: paid.map_or(0, |row| row.refunded_minor),
                expenses_minor: spent
                    .by_currency
                    .iter()
                    .find(|row| &row.currency == code)
                    .map_or(0, |row| row.total_minor),
            });
        }
        day = next;
    }

    // Keyed by name, then id, then currency, so `byProperty` is sorted by propertyName.
    let mut properties: BTreeMap<(String, Uuid, String), (i64, i64, i64)> = BTreeMap::new();
    for row in &property_money {
        let key = (
            row.property_name.clone(),
            row.property_id,
            row.currency.clone(),
        );
        let entry = properties.entry(key).or_default();
        entry.0 += row.collected_minor;
        entry.1 += row.refunded_minor;
    }
    for currency in &expenses.by_currency {
        for row in &currency.by_property {
            let key = (
                row.property_name.clone(),
                row.property_id,
                currency.currency.clone(),
            );
            properties.entry(key).or_default().2 += row.total_minor;
        }
    }
    let by_property = properties
        .into_iter()
        .map(
            |((property_name, property_id, currency), (collected, refunded, spent))| {
                FinanceProperty {
                    property_id,
                    property_name,
                    currency,
                    collected_minor: collected,
                    refunded_minor: refunded,
                    expenses_minor: spent,
                    net_after_costs_minor: collected - refunded - spent,
                }
            },
        )
        .collect();

    let mut by_category = Vec::new();
    for currency in &expenses.by_currency {
        for row in &currency.by_category {
            by_category.push(FinanceCategory {
                category: row.category,
                group: row.group,
                currency: currency.currency.clone(),
                expenses_minor: row.total_minor,
            });
        }
    }

    Ok(FinanceReport {
        from,
        to,
        timezone: TIMEZONE,
        by_currency,
        daily,
        by_property,
        by_category,
    })
}

fn amount_of(rows: &[repo::CurrencyAmountRow], code: &str) -> i64 {
    rows.iter()
        .find(|row| row.currency == code)
        .map_or(0, |row| row.amount_minor)
}

fn success_rate(successful: i64, failed: i64, abandoned: i64) -> Option<f64> {
    let finals = successful + failed + abandoned;
    (finals > 0).then(|| round_one(successful as f64 * 100.0 / finals as f64))
}

fn average_minor(total: i64, count: i64) -> i64 {
    let (quotient, remainder) = (total / count, total % count);
    if remainder >= count - remainder {
        quotient + 1
    } else {
        quotient
    }
}

fn source_counts(rows: Vec<repo::SourceRow>) -> Vec<SourceCount> {
    let counts: HashMap<String, i64> = rows
        .into_iter()
        .map(|row| (row.source, row.count))
        .collect();
    ["website", "manual", "ical"]
        .into_iter()
        .map(|source| SourceCount {
            source,
            count: counts.get(source).copied().unwrap_or(0),
        })
        .collect()
}

async fn window(db: &PgPool, query: &RangeQuery) -> Result<Window, AppError> {
    let both = (query.from.as_deref(), query.to.as_deref());
    let (from, to) = match both {
        (None, None) => {
            let today = repo::local_today(db).await?;
            (
                today - Duration::days(DEFAULT_RANGE_DAYS - 1),
                today + Duration::days(1),
            )
        }
        (Some(from), Some(to)) => {
            let from = parse_date(from).ok_or_else(invalid_range)?;
            let to = parse_date(to).ok_or_else(invalid_range)?;
            (from, to)
        }
        _ => return Err(invalid_range()),
    };
    let days = (to - from).whole_days();
    if !(1..=400).contains(&days) {
        return Err(invalid_range());
    }
    Ok(Window { from, to })
}

fn round_one(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn percent(requests: i64, visitors: i64) -> f64 {
    if visitors == 0 {
        0.0
    } else {
        round_one(requests as f64 * 100.0 / visitors as f64)
    }
}
