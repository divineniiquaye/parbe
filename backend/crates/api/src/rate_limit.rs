//! Per-client request limits for the `/v1` API.
//!
//! A sliding window: a client may make `limit` requests in any `window`. Counters live in this process, so each
//! instance counts its own requests and a fleet of N instances allows up to N times the limit. Sign-in and code
//! requests are limited separately, in Better Auth, with counters in the database; use this layer for the API's
//! own abuse protection, and add a shared store when a single instance count is not enough.
//!
//! The client is the peer address. Behind a proxy that sets `X-Forwarded-For`, set `API_TRUST_PROXY=1`; the first
//! address in that header is then the client. Only enable it when the proxy overwrites the header, or a caller can
//! pick its own key and escape the limit.
//!
//! At most `MAX_TRACKED_CLIENTS` clients are tracked. When the table is full, idle clients are swept out, at most
//! once per window so a flood of new addresses cannot make every request scan the table. A new client that arrives
//! while the table is still full is refused until the next sweep; clients already tracked keep their counts.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, header},
    middleware::Next,
    response::Response,
};
use parbe::error::envelope_response;
use parbe_domain::ApiError;

/// Requests allowed per client in one window when `API_RATE_LIMIT_REQUESTS` is unset.
pub const DEFAULT_REQUESTS: u32 = 120;
/// The window length, in seconds, when `API_RATE_LIMIT_WINDOW_SECONDS` is unset.
pub const DEFAULT_WINDOW_SECONDS: u64 = 60;
/// The most clients tracked at once, so memory stays bounded.
const MAX_TRACKED_CLIENTS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// Requests allowed per window. `0` turns the limit off.
    pub requests: u32,
    pub window: Duration,
    /// Read the client address from `X-Forwarded-For` instead of the peer address.
    pub trust_proxy: bool,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests: DEFAULT_REQUESTS,
            window: Duration::from_secs(DEFAULT_WINDOW_SECONDS),
            trust_proxy: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    /// Refused. The client may retry after this long.
    Limited {
        retry_after: Duration,
    },
}

#[derive(Debug)]
pub struct Limiter {
    config: RateLimitConfig,
    capacity: usize,
    state: Mutex<Clients>,
}

#[derive(Debug, Default)]
struct Clients {
    hits: HashMap<String, VecDeque<Instant>>,
    /// Idle clients are not swept again before this instant.
    next_sweep: Option<Instant>,
}

impl Limiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self::with_capacity(config, MAX_TRACKED_CLIENTS)
    }

    fn with_capacity(config: RateLimitConfig, capacity: usize) -> Self {
        Self {
            config,
            capacity,
            state: Mutex::new(Clients::default()),
        }
    }

    pub fn config(&self) -> &RateLimitConfig {
        &self.config
    }

    /// Counts one request from `key` at `now`, or refuses it when the window is full.
    pub fn check(&self, key: &str, now: Instant) -> Decision {
        if self.config.requests == 0 {
            return Decision::Allowed;
        }
        let window = self.config.window;
        let limit = self.config.requests as usize;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Clients { hits, next_sweep } = &mut *state;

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

/// The key a request is counted under.
pub fn client_key(headers: &HeaderMap, peer: Option<IpAddr>, trust_proxy: bool) -> String {
    if trust_proxy {
        let forwarded = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .and_then(|first| first.parse::<IpAddr>().ok());
        if let Some(ip) = forwarded {
            return ip.to_string();
        }
    }
    peer.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string())
}

/// Refuses a request with the `RATE_LIMITED` envelope and a `Retry-After` header when its client is over the limit.
pub async fn enforce(
    State(limiter): State<Arc<Limiter>>,
    request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let key = client_key(request.headers(), peer, limiter.config().trust_proxy);
    match limiter.check(&key, Instant::now()) {
        Decision::Allowed => next.run(request).await,
        Decision::Limited { retry_after } => refused(retry_after),
    }
}

fn refused(retry_after: Duration) -> Response {
    let mut response = envelope_response(&ApiError::rate_limited());
    let seconds = retry_after_seconds(retry_after);
    if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// Whole seconds for `Retry-After`, rounded up so a client that waits that long is not refused again, and at least 1.
fn retry_after_seconds(retry_after: Duration) -> u64 {
    let whole = retry_after.as_secs();
    let rounded = if retry_after.subsec_nanos() > 0 {
        whole.saturating_add(1)
    } else {
        whole
    };
    rounded.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::Request as HttpRequest, routing::get};
    use tower::ServiceExt;

    fn limiter(requests: u32, window_secs: u64) -> Limiter {
        Limiter::new(RateLimitConfig {
            requests,
            window: Duration::from_secs(window_secs),
            trust_proxy: false,
        })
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
    fn clients_are_counted_separately() {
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
    fn the_forwarded_address_is_used_only_when_the_proxy_is_trusted() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.7, 10.0.0.1"),
        );
        let peer = Some("10.0.0.9".parse().expect("ip"));
        assert_eq!(client_key(&headers, peer, false), "10.0.0.9");
        assert_eq!(client_key(&headers, peer, true), "203.0.113.7");
    }

    #[test]
    fn an_unreadable_forwarded_header_falls_back_to_the_peer() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("not-an-address"),
        );
        let peer = Some("10.0.0.9".parse().expect("ip"));
        assert_eq!(client_key(&headers, peer, true), "10.0.0.9");
        assert_eq!(client_key(&HeaderMap::new(), None, true), "unknown");
    }

    fn small(requests: u32, window_secs: u64, capacity: usize) -> Limiter {
        Limiter::with_capacity(
            RateLimitConfig {
                requests,
                window: Duration::from_secs(window_secs),
                trust_proxy: false,
            },
            capacity,
        )
    }

    #[test]
    fn a_full_table_refuses_new_clients_and_keeps_counting_the_tracked_ones() {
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
    fn idle_clients_are_swept_at_most_once_per_window() {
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

    #[test]
    fn retry_after_seconds_round_up_and_are_at_least_one() {
        assert_eq!(retry_after_seconds(Duration::ZERO), 1);
        assert_eq!(retry_after_seconds(Duration::from_millis(1)), 1);
        assert_eq!(retry_after_seconds(Duration::from_millis(1_500)), 2);
        assert_eq!(retry_after_seconds(Duration::from_secs(45)), 45);
        assert_eq!(retry_after_seconds(Duration::from_millis(44_001)), 45);
    }

    fn app(limiter: Arc<Limiter>) -> Router {
        Router::new()
            .route("/ping", get(|| async { "pong" }))
            .layer(axum::middleware::from_fn_with_state(limiter, enforce))
    }

    fn request_from(peer: &str) -> HttpRequest<Body> {
        let mut request = HttpRequest::builder()
            .uri("/ping")
            .body(Body::empty())
            .expect("request");
        let addr: SocketAddr = peer.parse().expect("socket address");
        request.extensions_mut().insert(ConnectInfo(addr));
        request
    }

    #[tokio::test]
    async fn over_the_limit_the_api_answers_429_with_retry_after_and_the_envelope() {
        let app = app(Arc::new(limiter(1, 60)));

        let first = app
            .clone()
            .oneshot(request_from("192.0.2.1:5000"))
            .await
            .expect("response");
        assert_eq!(first.status(), 200);

        let refused = app
            .oneshot(request_from("192.0.2.1:5001"))
            .await
            .expect("response");
        assert_eq!(refused.status(), 429);
        let retry = refused
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .expect("retry-after header");
        assert!((1..=60).contains(&retry));

        let body = axum::body::to_bytes(refused.into_body(), 4096)
            .await
            .expect("body");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
        assert_eq!(json["error"]["code"], "RATE_LIMITED");
    }

    #[tokio::test]
    async fn a_different_peer_is_not_refused() {
        let app = app(Arc::new(limiter(1, 60)));
        let first = app
            .clone()
            .oneshot(request_from("192.0.2.1:5000"))
            .await
            .expect("response");
        assert_eq!(first.status(), 200);
        let other = app
            .oneshot(request_from("192.0.2.2:5000"))
            .await
            .expect("response");
        assert_eq!(other.status(), 200);
    }
}
