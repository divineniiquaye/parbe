use std::sync::Arc;

use super::Job;

#[must_use]
pub fn jobs() -> Vec<Arc<dyn Job>> {
    // Every compiled job, in the §26 order: the per-tick jobs first, then the daily purges
    // (`chat.purge`, `guests.purge`, `analytics.purge`). A card appends its job at its position.
    #[cfg(test)]
    let jobs: Vec<Arc<dyn Job>> = vec![
        Arc::new(test_only::TestJob),
        Arc::new(crate::features::chat::jobs::EscalateJob),
        Arc::new(crate::features::reviews::jobs::AutoRequestsJob),
        Arc::new(crate::features::chat::jobs::VisitorFollowupJob),
        Arc::new(crate::features::payments::jobs::AbandonJob),
        Arc::new(crate::features::payments::jobs::RefundReconcileJob),
        Arc::new(crate::features::chat::jobs::PurgeJob),
        Arc::new(crate::features::guests::jobs::PurgeJob),
        Arc::new(crate::features::analytics::jobs::PurgeJob),
        Arc::new(crate::features::notifications::jobs::ReconcileJob),
        Arc::new(crate::features::notifications::jobs::PurgeJob),
    ];
    #[cfg(not(test))]
    let jobs: Vec<Arc<dyn Job>> = vec![
        Arc::new(crate::features::chat::jobs::EscalateJob),
        Arc::new(crate::features::reviews::jobs::AutoRequestsJob),
        Arc::new(crate::features::chat::jobs::VisitorFollowupJob),
        Arc::new(crate::features::payments::jobs::AbandonJob),
        Arc::new(crate::features::payments::jobs::RefundReconcileJob),
        Arc::new(crate::features::chat::jobs::PurgeJob),
        Arc::new(crate::features::guests::jobs::PurgeJob),
        Arc::new(crate::features::analytics::jobs::PurgeJob),
        Arc::new(crate::features::notifications::jobs::ReconcileJob),
        Arc::new(crate::features::notifications::jobs::PurgeJob),
    ];
    jobs
}

#[cfg(test)]
mod test_only {
    use tokio::time::Instant;

    use super::super::{Cadence, Job, JobContext, JobFuture};

    pub(super) struct TestJob;

    impl Job for TestJob {
        fn name(&self) -> &'static str {
            "test.only"
        }

        fn cadence(&self) -> Cadence {
            Cadence::EveryTick
        }

        fn run<'a>(&'a self, _ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
            Box::pin(async { Ok(0) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Cadence;

    #[test]
    fn the_registry_carries_the_cfg_test_job_and_names_stay_unique() {
        let jobs = jobs();
        let names: Vec<_> = jobs.iter().map(|job| job.name()).collect();
        assert!(names.contains(&"test.only"), "{names:?}");
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "duplicate job names: {names:?}");
    }

    #[test]
    fn the_guest_purge_is_registered_as_a_daily_job() {
        let jobs = jobs();
        let purge = jobs
            .iter()
            .find(|job| job.name() == "guests.purge")
            .expect("guests.purge is in the build");
        assert_eq!(purge.cadence(), Cadence::Daily);
    }

    #[test]
    fn the_review_auto_requests_run_on_every_tick_before_the_daily_purges() {
        let jobs = jobs();
        let names: Vec<_> = jobs.iter().map(|job| job.name()).collect();
        let review = names
            .iter()
            .position(|name| *name == "reviews.auto_requests")
            .expect("reviews.auto_requests is in the build");
        let purge = names
            .iter()
            .position(|name| *name == "guests.purge")
            .expect("guests.purge is in the build");
        assert!(review < purge, "per-tick jobs run before the daily purges");
        assert_eq!(jobs[review].cadence(), Cadence::EveryTick);
    }

    #[test]
    fn the_payment_jobs_are_registered_for_every_tick_before_the_purges() {
        let jobs = jobs();
        let names: Vec<_> = jobs.iter().map(|job| job.name()).collect();
        let abandon = names
            .iter()
            .position(|name| *name == "payments.abandon")
            .expect("payments.abandon is in the build");
        let reconcile = names
            .iter()
            .position(|name| *name == "payments.refund_reconcile")
            .expect("payments.refund_reconcile is in the build");
        assert!(abandon < reconcile, "{names:?}");
        for (position, name) in names.iter().enumerate() {
            if name.ends_with(".purge") {
                assert!(reconcile < position, "{names:?}");
            }
        }
        for job in jobs
            .iter()
            .filter(|job| job.name().starts_with("payments."))
        {
            assert_eq!(job.cadence(), Cadence::EveryTick, "{}", job.name());
        }
    }

    #[test]
    fn the_chat_jobs_take_their_documented_order_and_cadences() {
        let jobs = jobs();
        let names: Vec<_> = jobs.iter().map(|job| job.name()).collect();
        let position = |name: &str| {
            names
                .iter()
                .position(|candidate| *candidate == name)
                .unwrap_or_else(|| panic!("{name} is in the build: {names:?}"))
        };

        // `api.md` §26: chat.escalate, reviews.auto_requests, chat.visitor_followup, then the daily
        // purges, where chat.purge comes before guests.purge and analytics.purge.
        let escalate = position("chat.escalate");
        let review = position("reviews.auto_requests");
        let followup = position("chat.visitor_followup");
        let abandon = position("payments.abandon");
        let reconcile = position("payments.refund_reconcile");
        let chat_purge = position("chat.purge");
        let guest_purge = position("guests.purge");
        let analytics_purge = position("analytics.purge");
        assert!(escalate < review, "chat.escalate runs first");
        assert!(
            review < followup,
            "the review requests precede the follow-up"
        );
        assert!(
            followup < abandon && abandon < reconcile,
            "the payment jobs follow the follow-up and keep their order"
        );
        assert!(
            reconcile < chat_purge,
            "per-tick jobs run before the daily purges"
        );
        assert!(chat_purge < guest_purge && guest_purge < analytics_purge);

        assert_eq!(jobs[escalate].cadence(), Cadence::EveryTick);
        assert_eq!(jobs[followup].cadence(), Cadence::EveryTick);
        assert_eq!(jobs[chat_purge].cadence(), Cadence::Daily);
    }
}
