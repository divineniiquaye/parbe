use serde::Serialize;
use time::{Date, Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LikelihoodLevel {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LikelihoodInput {
    pub completed_stays: i64,
    pub last_stay_on: Option<Date>,
    pub upcoming: i64,
    pub ratings_count: i64,
    pub ratings_average: Option<f64>,
    pub cancellations_by_guest: i64,
    pub failed_requests: i64,
    pub restricted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LikelihoodReason {
    pub code: &'static str,
    pub points: i32,
    pub text: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Likelihood {
    pub score: i32,
    pub level: LikelihoodLevel,
    pub reasons: Vec<LikelihoodReason>,
}

const BASE: i32 = 20;
const STAYED_BEFORE: i32 = 25;
const RETURNING_GUEST: i32 = 15;
const REGULAR_GUEST: i32 = 10;
const RECENT_STAY: i32 = 10;
const HAS_UPCOMING: i32 = 15;
const RATED_HIGHLY: i32 = 10;
const RATED_POORLY: i32 = -15;
const CANCELS_OFTEN: i32 = -20;
const NEVER_STAYED: i32 = -10;
const RESTRICTED: i32 = 0;

pub const RECENT_STAY_DAYS: i64 = 180;

#[must_use]
pub fn reason_text(code: &str) -> &'static str {
    match code {
        "base" => "Starting estimate for every guest.",
        "stayed_before" => "Has stayed with us before.",
        "returning_guest" => "Has stayed twice or more.",
        "regular_guest" => "Has stayed three times or more.",
        "recent_stay" => "Stayed in the last 6 months.",
        "has_upcoming" => "Has an upcoming booking.",
        "rated_highly" => "Rated their stays 4 or more.",
        "rated_poorly" => "Rated their stays 2 or less.",
        "cancels_often" => "Cancelled two or more requests.",
        "never_stayed" => "Has requests that expired or were declined, and no completed stay.",
        "restricted" => "Restricted from new bookings.",
        _ => "",
    }
}

fn reason(code: &'static str, points: i32) -> LikelihoodReason {
    LikelihoodReason {
        code,
        points,
        text: reason_text(code),
    }
}

#[must_use]
pub fn level_for(score: i32) -> LikelihoodLevel {
    if score >= 65 {
        LikelihoodLevel::High
    } else if score >= 35 {
        LikelihoodLevel::Medium
    } else {
        LikelihoodLevel::Low
    }
}

#[must_use]
pub fn likelihood(input: &LikelihoodInput, today: Date) -> Likelihood {
    if input.restricted {
        return Likelihood {
            score: 0,
            level: LikelihoodLevel::Low,
            reasons: vec![reason("restricted", RESTRICTED)],
        };
    }
    let mut score = 0;
    let mut reasons = Vec::new();
    let mut add = |code: &'static str, points: i32| {
        score += points;
        reasons.push(reason(code, points));
    };

    add("base", BASE);
    if input.completed_stays >= 1 {
        add("stayed_before", STAYED_BEFORE);
    }
    if input.completed_stays >= 2 {
        add("returning_guest", RETURNING_GUEST);
    }
    if input.completed_stays >= 3 {
        add("regular_guest", REGULAR_GUEST);
    }
    if input
        .last_stay_on
        .is_some_and(|last| last >= today - Duration::days(RECENT_STAY_DAYS))
    {
        add("recent_stay", RECENT_STAY);
    }
    if input.upcoming >= 1 {
        add("has_upcoming", HAS_UPCOMING);
    }
    if input.ratings_count >= 1
        && let Some(average) = input.ratings_average
    {
        if average >= 4.0 {
            add("rated_highly", RATED_HIGHLY);
        }
        if average <= 2.0 {
            add("rated_poorly", RATED_POORLY);
        }
    }
    if input.cancellations_by_guest >= 2 {
        add("cancels_often", CANCELS_OFTEN);
    }
    if input.completed_stays == 0 && input.failed_requests >= 1 {
        add("never_stayed", NEVER_STAYED);
    }

    let score = score.clamp(0, 100);
    Likelihood {
        score,
        level: level_for(score),
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn today() -> Date {
        date!(2026 - 12 - 01)
    }

    fn codes(result: &Likelihood) -> Vec<&'static str> {
        result.reasons.iter().map(|reason| reason.code).collect()
    }

    #[test]
    fn base_scores_twenty_and_is_low() {
        let result = likelihood(&LikelihoodInput::default(), today());
        assert_eq!(result.score, 20);
        assert_eq!(result.level, LikelihoodLevel::Low);
        assert_eq!(codes(&result), ["base"]);
        assert_eq!(result.reasons[0].text, "Starting estimate for every guest.");
    }

    #[test]
    fn one_completed_stay_adds_stayed_before() {
        let input = LikelihoodInput {
            completed_stays: 1,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 45);
        assert_eq!(codes(&result), ["base", "stayed_before"]);
        assert_eq!(result.reasons[1].points, 25);
        assert_eq!(result.reasons[1].text, "Has stayed with us before.");
    }

    #[test]
    fn two_completed_stays_add_returning_guest() {
        let input = LikelihoodInput {
            completed_stays: 2,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 60);
        assert_eq!(codes(&result), ["base", "stayed_before", "returning_guest"]);
        assert_eq!(result.level, LikelihoodLevel::Medium);
        assert_eq!(result.reasons[2].text, "Has stayed twice or more.");
    }

    #[test]
    fn three_completed_stays_add_regular_guest() {
        let input = LikelihoodInput {
            completed_stays: 3,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 70);
        assert_eq!(
            codes(&result),
            ["base", "stayed_before", "returning_guest", "regular_guest"]
        );
        assert_eq!(result.level, LikelihoodLevel::High);
        assert_eq!(result.reasons[3].text, "Has stayed three times or more.");
    }

    #[test]
    fn a_stay_within_180_days_adds_recent_stay_at_the_boundary() {
        let recent = LikelihoodInput {
            completed_stays: 1,
            last_stay_on: Some(today() - Duration::days(RECENT_STAY_DAYS)),
            ..LikelihoodInput::default()
        };
        let result = likelihood(&recent, today());
        assert_eq!(result.score, 55);
        assert_eq!(codes(&result), ["base", "stayed_before", "recent_stay"]);
        assert_eq!(result.reasons[2].text, "Stayed in the last 6 months.");

        let stale = LikelihoodInput {
            last_stay_on: Some(today() - Duration::days(RECENT_STAY_DAYS + 1)),
            ..recent
        };
        assert_eq!(
            codes(&likelihood(&stale, today())),
            ["base", "stayed_before"]
        );
    }

    #[test]
    fn an_upcoming_booking_adds_has_upcoming() {
        let input = LikelihoodInput {
            upcoming: 1,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 35);
        assert_eq!(result.level, LikelihoodLevel::Medium);
        assert_eq!(codes(&result), ["base", "has_upcoming"]);
        assert_eq!(result.reasons[1].text, "Has an upcoming booking.");
    }

    #[test]
    fn a_high_average_rating_adds_rated_highly() {
        let input = LikelihoodInput {
            ratings_count: 2,
            ratings_average: Some(4.0),
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 30);
        assert_eq!(codes(&result), ["base", "rated_highly"]);
        assert_eq!(result.reasons[1].text, "Rated their stays 4 or more.");
    }

    #[test]
    fn a_low_average_rating_subtracts_rated_poorly() {
        let input = LikelihoodInput {
            ratings_count: 1,
            ratings_average: Some(2.0),
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 5);
        assert_eq!(codes(&result), ["base", "rated_poorly"]);
        assert_eq!(result.reasons[1].points, -15);
        assert_eq!(result.reasons[1].text, "Rated their stays 2 or less.");
    }

    #[test]
    fn two_guest_cancellations_subtract_cancels_often() {
        let input = LikelihoodInput {
            cancellations_by_guest: 2,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 0, "the sum is clamped");
        assert_eq!(codes(&result), ["base", "cancels_often"]);
        assert_eq!(result.reasons[1].points, -20);
        assert_eq!(result.reasons[1].text, "Cancelled two or more requests.");
    }

    #[test]
    fn a_failed_request_without_a_stay_subtracts_never_stayed() {
        let input = LikelihoodInput {
            failed_requests: 1,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 10);
        assert_eq!(codes(&result), ["base", "never_stayed"]);
        assert_eq!(result.reasons[1].points, -10);
        assert_eq!(
            result.reasons[1].text,
            "Has requests that expired or were declined, and no completed stay."
        );

        // A completed stay makes the rule stop applying.
        let stayed = LikelihoodInput {
            completed_stays: 1,
            ..input
        };
        assert!(!codes(&likelihood(&stayed, today())).contains(&"never_stayed"));
    }

    #[test]
    fn every_positive_rule_clamps_at_one_hundred() {
        let input = LikelihoodInput {
            completed_stays: 3,
            last_stay_on: Some(today() - Duration::days(1)),
            upcoming: 1,
            ratings_count: 2,
            ratings_average: Some(4.5),
            ..LikelihoodInput::default()
        };
        assert_eq!(likelihood(&input, today()).score, 100);
    }

    #[test]
    fn every_negative_rule_clamps_at_zero() {
        let input = LikelihoodInput {
            ratings_count: 1,
            ratings_average: Some(2.0),
            cancellations_by_guest: 2,
            failed_requests: 1,
            ..LikelihoodInput::default()
        };
        assert_eq!(likelihood(&input, today()).score, 0);
    }

    #[test]
    fn levels_change_at_the_contract_boundaries() {
        assert_eq!(level_for(100), LikelihoodLevel::High);
        assert_eq!(level_for(65), LikelihoodLevel::High);
        assert_eq!(level_for(64), LikelihoodLevel::Medium);
        assert_eq!(level_for(35), LikelihoodLevel::Medium);
        assert_eq!(level_for(34), LikelihoodLevel::Low);
        assert_eq!(level_for(0), LikelihoodLevel::Low);
    }

    #[test]
    fn an_active_restriction_forces_zero_with_one_reason() {
        let input = LikelihoodInput {
            completed_stays: 3,
            last_stay_on: Some(today()),
            upcoming: 2,
            ratings_count: 2,
            ratings_average: Some(5.0),
            restricted: true,
            ..LikelihoodInput::default()
        };
        let result = likelihood(&input, today());
        assert_eq!(result.score, 0);
        assert_eq!(result.level, LikelihoodLevel::Low);
        assert_eq!(codes(&result), ["restricted"]);
        assert_eq!(result.reasons[0].points, 0);
        assert_eq!(result.reasons[0].text, "Restricted from new bookings.");
    }
}
