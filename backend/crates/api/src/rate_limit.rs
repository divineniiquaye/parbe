//! Request limits on `/v1`, applied before any handler runs.
//!
//! A request whose bearer token verifies is counted against its person, and its client address is not counted, so
//! people behind one proxy do not share a limit. Any other request is counted against its client address: the peer
//! address, or the first `X-Forwarded-For` address when `API_TRUST_PROXY` is set. The organization limit is counted
//! later, in `parbe::auth::Actor`, after membership is checked. The counting rules are in `parbe::rate_limit`.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use axum::{
    extract::{ConnectInfo, Request, State},
    http::HeaderMap,
    middleware::Next,
    response::Response,
};
use parbe::auth::verified_subject;
use parbe::error::rate_limited_response;
use parbe::rate_limit::{Decision, Limiter};
use parbe::state::AppState;

pub use parbe::rate_limit::{
    DEFAULT_ORG_REQUESTS, DEFAULT_REQUESTS, DEFAULT_WINDOW_SECONDS, RateLimitConfig,
};

/// What the middleware needs: the counters for people and client addresses, and the state that verifies tokens.
#[derive(Clone)]
pub struct Gate {
    pub limiter: Arc<Limiter>,
    pub state: AppState,
}

/// The key a request is counted under when no verified person sends it: the client address.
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

/// Refuses a request with the `RATE_LIMITED` envelope and a `Retry-After` header when its key is over the limit.
///
/// The prefixes keep a person's subject from colliding with an address.
pub async fn enforce(State(gate): State<Gate>, request: Request, next: Next) -> Response {
    let key = match verified_subject(&gate.state, request.headers()).await {
        Some(subject) => format!("person:{subject}"),
        None => {
            let peer = request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| info.0.ip());
            let address = client_key(request.headers(), peer, gate.limiter.config().trust_proxy);
            format!("address:{address}")
        }
    };
    match gate.limiter.check(&key, Instant::now()) {
        Decision::Allowed => next.run(request).await,
        Decision::Limited { retry_after } => rate_limited_response(retry_after),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::Request as HttpRequest, http::header, routing::get};
    use std::time::Duration;
    use tower::ServiceExt;

    fn limiter(requests: u32, window_secs: u64) -> Arc<Limiter> {
        Arc::new(Limiter::new(RateLimitConfig {
            requests,
            org_requests: 0,
            window: Duration::from_secs(window_secs),
            trust_proxy: false,
        }))
    }

    #[test]
    fn the_forwarded_address_is_used_only_when_the_proxy_is_trusted() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("203.0.113.7, 10.0.0.1"),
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
            axum::http::HeaderValue::from_static("not-an-address"),
        );
        let peer = Some("10.0.0.9".parse().expect("ip"));
        assert_eq!(client_key(&headers, peer, true), "10.0.0.9");
        assert_eq!(client_key(&HeaderMap::new(), None, true), "unknown");
    }

    fn app(requests: u32) -> Router {
        let gate = Gate {
            limiter: limiter(requests, 60),
            state: AppState::new(None, None),
        };
        Router::new()
            .route("/ping", get(|| async { "pong" }))
            .layer(axum::middleware::from_fn_with_state(gate, enforce))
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
        let app = app(1);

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
        let app = app(1);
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
