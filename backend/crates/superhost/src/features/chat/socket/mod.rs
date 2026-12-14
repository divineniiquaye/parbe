pub mod hub;
mod listener;
mod protocol;
mod session;
mod store;

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use superhost_domain::ApiError;

use super::error::{self, ChatError};
use crate::state::AppState;

pub use hub::{ChatHub, IdentityKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatLimits {
    pub auth_timeout: Duration,
    pub heartbeat: Duration,
    pub pong_timeout: Duration,
    pub lifetime: Duration,
    pub max_frames: usize,
    pub frame_window: Duration,
    pub max_frame_bytes: usize,
    pub visitor_sockets: usize,
    pub staff_sockets: usize,
    pub instance_sockets: usize,
    pub resume_limit: i64,
}

impl Default for ChatLimits {
    fn default() -> Self {
        Self {
            auth_timeout: Duration::from_secs(5),
            heartbeat: Duration::from_secs(25),
            pong_timeout: Duration::from_secs(60),
            lifetime: Duration::from_secs(270),
            max_frames: 20,
            frame_window: Duration::from_secs(10),
            max_frame_bytes: 4_096,
            visitor_sockets: 3,
            staff_sockets: 5,
            instance_sockets: 500,
            resume_limit: 200,
        }
    }
}

pub async fn upgrade(
    State(state): State<AppState>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !origin_allowed(&headers, &state.chat_allowed_origins) {
        return ChatError(ApiError::forbidden().into()).into_response();
    }
    if !state.chat.has_room(state.chat_limits.instance_sockets) {
        return ChatError(error::socket_unavailable()).into_response();
    }
    upgrade.on_upgrade(move |socket| session::run(state, socket))
}

fn origin_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    match origin {
        Some(origin) => allowed.iter().any(|entry| entry == origin),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_allow_list_is_an_exact_match() {
        let allowed = vec!["http://localhost:3000".to_owned()];
        let mut headers = HeaderMap::new();
        assert!(!origin_allowed(&headers, &allowed), "missing origin");
        headers.insert(header::ORIGIN, "http://localhost:3000".parse().unwrap());
        assert!(origin_allowed(&headers, &allowed));
        headers.insert(header::ORIGIN, "http://localhost:3000/".parse().unwrap());
        assert!(
            !origin_allowed(&headers, &allowed),
            "trailing slash differs"
        );
        headers.insert(header::ORIGIN, "http://evil.test".parse().unwrap());
        assert!(!origin_allowed(&headers, &allowed));
        assert!(!origin_allowed(&headers, &[]), "an empty list allows none");
    }

    #[test]
    fn the_production_limits_are_the_contract_values() {
        let limits = ChatLimits::default();
        assert_eq!(limits.auth_timeout, Duration::from_secs(5));
        assert_eq!(limits.heartbeat, Duration::from_secs(25));
        assert_eq!(limits.lifetime, Duration::from_secs(270));
        assert_eq!(limits.max_frames, 20);
        assert_eq!(limits.frame_window, Duration::from_secs(10));
        assert_eq!(limits.max_frame_bytes, 4_096);
        assert_eq!(limits.visitor_sockets, 3);
        assert_eq!(limits.staff_sockets, 5);
        assert_eq!(limits.instance_sockets, 500);
    }
}
