use std::time::Duration;

use serde_json::json;
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::time::Instant;

use super::dto::first_name;
use super::repo::{self, NewRequest};
use super::service::{REVIEW_LINK_DAYS, new_token};
use crate::audit::{self, Change};
use crate::enums::NotificationStatus;
use crate::features::notifications::service::{
    self as notifications, Context, ReviewRequestMessage, is_ghana_mobile,
};
use crate::features::orgs;
use crate::jobs::{Cadence, Job, JobContext, JobError, JobFuture};

pub const JOB_NAME: &str = "reviews.auto_requests";
pub const BATCH: i64 = 20;
const STOP_MARGIN: Duration = Duration::from_secs(3);
const WRITE_MARGIN: Duration = Duration::from_secs(1);

pub struct AutoRequestsJob;

impl Job for AutoRequestsJob {
    fn name(&self) -> &'static str {
        JOB_NAME
    }

    fn cadence(&self) -> Cadence {
        Cadence::EveryTick
    }

    fn run<'a>(&'a self, ctx: JobContext<'a>, deadline: Instant) -> JobFuture<'a> {
        Box::pin(async move {
            let Some(org_id) = orgs::service::storefront_org_id(ctx.pool)
                .await
                .map_err(failure)?
            else {
                // No storefront yet: there is nothing to request and no org to audit against.
                return Ok(0);
            };
            let notif = Context::from_state(ctx.state).map_err(failure)?;
            let candidates = repo::auto_request_candidates(ctx.pool, org_id, BATCH)
                .await
                .map_err(failure)?;
            let mut processed = 0_u32;
            for candidate in candidates {
                if deadline.saturating_duration_since(Instant::now()) < STOP_MARGIN {
                    // The rest stays unclaimed and is due again on the next tick.
                    break;
                }
                let email = candidate.email.as_deref();
                let sms = candidate
                    .phone
                    .as_deref()
                    .filter(|phone| is_ghana_mobile(phone));
                if email.is_none() && sms.is_none() {
                    // `data-model.md` §10.4 rule 3: no usable contact means the job skips the stay.
                    continue;
                }
                let token = new_token();
                let token_hash = repo::token_hash(ctx.pool, &token).await.map_err(failure)?;
                let expires_at = OffsetDateTime::now_utc() + TimeDuration::days(REVIEW_LINK_DAYS);
                let mut tx = ctx.pool.begin().await.map_err(failure)?;
                let claimed = repo::claim_auto_request(
                    &mut *tx,
                    &NewRequest {
                        org_id,
                        reservation_id: candidate.reservation_id,
                        kind: "auto",
                        token_hash: &token_hash,
                        requested_by: None,
                        expires_at,
                    },
                )
                .await
                .map_err(failure)?;
                tx.commit().await.map_err(failure)?;
                // Another tick won the claim (or a crash before the send left the row): never send.
                let Some(request_id) = claimed else {
                    continue;
                };

                let message = ReviewRequestMessage {
                    org_id,
                    reservation_id: candidate.reservation_id,
                    request_id,
                    token: &token,
                    email,
                    sms,
                    guest_first_name: first_name(&candidate.guest_name),
                    property_name: &candidate.property_title,
                    check_in: candidate.check_in,
                    check_out: candidate.check_out,
                    same_day: candidate.same_day,
                    expires_on: expires_at.date(),
                };
                let send_budget = deadline
                    .saturating_duration_since(Instant::now())
                    .saturating_sub(WRITE_MARGIN);
                let sent = tokio::time::timeout(
                    send_budget,
                    notifications::send_review_request(&notif, &message),
                )
                .await;
                let (email_status, sms_status, timed_out) = match sent {
                    Ok(sent) => (sent.email, sent.sms, false),
                    Err(_) => (
                        email.map(|_| NotificationStatus::Failed),
                        sms.map(|_| NotificationStatus::Failed),
                        true,
                    ),
                };

                let mut tx = ctx.pool.begin().await.map_err(failure)?;
                repo::set_request_statuses(&mut *tx, org_id, request_id, email_status, sms_status)
                    .await
                    .map_err(failure)?;
                audit::write(
                    &mut tx,
                    org_id,
                    None,
                    Change {
                        action: "review.request",
                        entity_type: "review_request",
                        entity_id: Some(request_id),
                        before: None,
                        after: Some(json!({
                            "kind": "auto",
                            "channels": channels(email, sms),
                            "emailStatus": email_status,
                            "smsStatus": sms_status,
                        })),
                    },
                )
                .await
                .map_err(failure)?;
                tx.commit().await.map_err(failure)?;
                processed += 1;
                if timed_out {
                    // The budget is gone; the remaining stays wait for the next tick.
                    break;
                }
            }
            Ok(processed)
        })
    }
}

fn channels(email: Option<&str>, sms: Option<&str>) -> Vec<&'static str> {
    let mut channels = Vec::with_capacity(2);
    if email.is_some() {
        channels.push("email");
    }
    if sms.is_some() {
        channels.push("sms");
    }
    channels
}

fn failure(error: impl std::fmt::Display) -> JobError {
    JobError::failed(format!("{JOB_NAME}: {error}"))
}
