//! Request limits for the `/v1` API: a sliding window per key.
//!
//! A key is a client address, a person or an organization. A key may make `requests` calls in any `window`.
//! Counters live in this process, so each instance counts its own requests and a fleet of N instances allows up to
//! N times the limit. Sign-in and code requests are limited separately, in Better Auth, with counters in the
//! database; add a shared store here when one instance's count is not enough.
//!
//! Who is counted, and when:
//! - A request with a bearer token that verifies is counted against its person, before any handler runs. Its
//!   client address is not counted, so many people behind one proxy do not share a limit.
//! - Any other request is counted against its client address.
//! - An organization is counted in `Actor`, after the membership check, so only members can spend its limit.
//!
//! At most `MAX_TRACKED_KEYS` keys are tracked per limiter. When the table is full, idle keys are swept out, at most
//! once per window so a flood of new keys cannot make every request scan the table. A new key that arrives while the
//! table is still full is refused until the next sweep; keys already tracked keep their counts.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Requests allowed per key in one window when `API_RATE_LIMIT_REQUESTS` is unset.
pub const DEFAULT_REQUESTS: u32 = 120;
/// Requests allowed per organization in one window when `API_RATE_LIMIT_ORG_REQUESTS` is unset. Five people at the
/// per-person default fill it.
pub const DEFAULT_ORG_REQUESTS: u32 = 600;
/// The window length, in seconds, when `API_RATE_LIMIT_WINDOW_SECONDS` is unset.
pub const DEFAULT_WINDOW_SECONDS: u64 = 60;
/// The most keys tracked at once by one limiter, so memory stays bounded.
const MAX_TRACKED_KEYS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// Requests allowed per person, or per client address for a request with no verified token, in one window.
    /// `0` turns the limit off.
    pub requests: u32,
    /// Requests allowed per organization in one window, counted after membership is checked. `0` turns it off.
    pub org_requests: u32,
    pub window: Duration,
    /// Read the client address from `X-Forwarded-For` instead of the peer address.
    pub trust_proxy: bool,
}

impl RateLimitConfig {
    /// The same window, with the organization count as the limit.
    #[must_use]
    pub fn for_orgs(&self) -> Self {
        Self {
            requests: self.org_requests,
            ..self.clone()
        }
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests: DEFAULT_REQUESTS,
            org_requests: DEFAULT_ORG_REQUESTS,
            window: Duration::from_secs(DEFAULT_WINDOW_SECONDS),
            trust_proxy: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    /// Refused. The caller may retry after this long.
    Limited {
        retry_after: Duration,
    },
}

#[derive(Debug)]
pub struct Limiter {
    config: RateLimitConfig,
    capacity: usize,
    state: Mutex<Keys>,
}

#[derive(Debug, Default)]
struct Keys {
    hits: HashMap<String, VecDeque<Instant>>,
    /// Idle keys are not swept again before this instant.
    next_sweep: Option<Instant>,
}

impl Limiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self::with_capacity(config, MAX_TRACKED_KEYS)
    }

    fn with_capacity(config: RateLimitConfig, capacity: usize) -> Self {
        Self {
            config,
            capacity,
            state: Mutex::new(Keys::default()),
        }
    }

    pub fn config(&self) -> &RateLimitConfig {
        &self.config
    }

    /// Counts one request under `key` at `now`, or refuses it when the key's window is full.
    pub fn check(&self, key: &str, now: Instant) -> Decision {
        if self.config.requests == 0 {
            return Decision::Allowed;
        }
        let window = self.config.window;
        let limit = self.config.requests as usize;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Keys { hits, next_sweep } = &mut *state;

        if !hits.contains_key(key) && hits.len() >= self.capacity {
            if next_sweep.is_none_or(|at| now >= at) {
                hits.retain(|_, queue| {
                    queue
                        .back()
                        .is_some_and(|last| now.saturating_duration_since(*last) < window)
                });
                *next_sweep = Some(now + window);
            }
            if hits.len() >= self.capacity {
                let at = next_sweep.unwrap_or(now + window);
                return Decision::Limited {
                    retry_after: at.saturating_duration_since(now),
                };
            }
        }

        let queue = hits.entry(key.to_owned()).or_default();
        while queue
            .front()
            .is_some_and(|first| now.saturating_duration_since(*first) >= window)
        {
            queue.pop_front();
        }

        if queue.len() >= limit {
            let oldest = queue.front().copied().unwrap_or(now);
            let elapsed = now.saturating_duration_since(oldest);
            return Decision::Limited {
                retry_after: window.saturating_sub(elapsed),
            };
        }
        queue.push_back(now);
        Decision::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter(requests: u32, window_secs: u64) -> Limiter {
        Limiter::new(RateLimitConfig {
            requests,
            org_requests: 0,
            window: Duration::from_secs(window_secs),
            trust_proxy: false,
        })
    }

    fn small(requests: u32, window_secs: u64, capacity: usize) -> Limiter {
        Limiter::with_capacity(
            RateLimitConfig {
                requests,
                org_requests: 0,
                window: Duration::from_secs(window_secs),
                trust_proxy: false,
            },
            capacity,
        )
    }

    #[test]
    fn allows_the_limit_then_refuses() {
        let l = limiter(2, 60);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);
        assert_eq!(l.check("a", t0), Decision::Allowed);
        assert!(matches!(l.check("a", t0), Decision::Limited { .. }));
    }

    #[test]
    fn the_window_slides_so_old_hits_stop_counting() {
        let l = limiter(1, 10);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);
        assert!(matches!(
            l.check("a", t0 + Duration::from_secs(5)),
            Decision::Limited { .. }
        ));
        assert_eq!(
            l.check("a", t0 + Duration::from_secs(10)),
            Decision::Allowed
        );
    }

    #[test]
    fn retry_after_is_the_time_until_the_oldest_hit_expires() {
        let l = limiter(1, 60);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);
        let later = t0 + Duration::from_secs(15);
        assert_eq!(
            l.check("a", later),
            Decision::Limited {
                retry_after: Duration::from_secs(45)
            }
        );
    }

    #[test]
    fn keys_are_counted_separately() {
        let l = limiter(1, 60);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);
        assert_eq!(l.check("b", t0), Decision::Allowed);
        assert!(matches!(l.check("a", t0), Decision::Limited { .. }));
    }

    #[test]
    fn zero_turns_the_limit_off() {
        let l = limiter(0, 60);
        let t0 = Instant::now();
        for _ in 0..1000 {
            assert_eq!(l.check("a", t0), Decision::Allowed);
        }
    }

    #[test]
    fn the_organization_limit_is_the_org_count_in_the_same_window() {
        let config = RateLimitConfig {
            requests: 120,
            org_requests: 3,
            window: Duration::from_secs(30),
            trust_proxy: true,
        };
        let orgs = config.for_orgs();
        assert_eq!(orgs.requests, 3);
        assert_eq!(orgs.window, Duration::from_secs(30));
        assert!(orgs.trust_proxy);
        assert_eq!(config.requests, 120, "the person limit is unchanged");
    }

    #[test]
    fn a_full_table_refuses_new_keys_and_keeps_counting_the_tracked_ones() {
        let l = small(2, 60, 2);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);
        assert_eq!(l.check("b", t0), Decision::Allowed);

        let t1 = t0 + Duration::from_secs(10);
        assert!(matches!(l.check("c", t1), Decision::Limited { .. }));
        // "a" was not reset by the sweep: its first hit still counts.
        assert_eq!(l.check("a", t1), Decision::Allowed);
        assert!(matches!(l.check("a", t1), Decision::Limited { .. }));
    }

    #[test]
    fn idle_keys_are_swept_at_most_once_per_window() {
        let l = small(5, 60, 1);
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Decision::Allowed);

        // The table is full and "a" is active, so the sweep frees nothing and the next is a window away.
        let t1 = t0 + Duration::from_secs(30);
        assert_eq!(
            l.check("b", t1),
            Decision::Limited {
                retry_after: Duration::from_secs(60)
            }
        );

        // "a" is idle by now, but no sweep runs before the window has passed.
        let t2 = t0 + Duration::from_secs(70);
        assert!(matches!(l.check("c", t2), Decision::Limited { .. }));

        let t3 = t1 + Duration::from_secs(60);
        assert_eq!(l.check("c", t3), Decision::Allowed);
    }
}
