use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use tokio::sync::Mutex as AsyncMutex;

use super::verifier::BoxFuture;

pub const JWKS_TTL: Duration = Duration::from_secs(600);
pub const FORCED_REFRESH_GAP: Duration = Duration::from_secs(60);
pub const FAILURE_BACKOFF: Duration = Duration::from_secs(30);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

pub trait JwksSource: Send + Sync {
    fn keys(&self, force: bool) -> BoxFuture<'_, Result<JwkSet, String>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JwksPolicy {
    pub ttl: Duration,
    pub failure_backoff: Duration,
}

impl Default for JwksPolicy {
    fn default() -> Self {
        Self {
            ttl: JWKS_TTL,
            failure_backoff: FAILURE_BACKOFF,
        }
    }
}

#[derive(Default)]
struct CacheState {
    keys: Option<(Instant, JwkSet)>,
    last_forced: Option<Instant>,
    last_failure: Option<(Instant, String)>,
}

pub struct HttpJwks {
    url: String,
    http: reqwest::Client,
    policy: JwksPolicy,
    state: Mutex<CacheState>,
    fetch_gate: AsyncMutex<()>,
}

impl HttpJwks {
    pub fn new(url: impl Into<String>, http: reqwest::Client) -> Self {
        Self::with_policy(url, http, JwksPolicy::default())
    }

    pub fn with_policy(url: impl Into<String>, http: reqwest::Client, policy: JwksPolicy) -> Self {
        Self {
            url: url.into(),
            http,
            policy,
            state: Mutex::new(CacheState::default()),
            fetch_gate: AsyncMutex::new(()),
        }
    }

    fn cache(&self) -> MutexGuard<'_, CacheState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cached(&self, force: bool, now: Instant) -> Option<Result<JwkSet, String>> {
        let state = self.cache();
        let backing_off = state
            .last_failure
            .as_ref()
            .is_some_and(|(at, _)| now.duration_since(*at) < self.policy.failure_backoff);
        match &state.keys {
            Some((fetched_at, set)) => {
                let fresh = now.duration_since(*fetched_at) < self.policy.ttl;
                let forced_recently = state
                    .last_forced
                    .is_some_and(|at| now.duration_since(at) < FORCED_REFRESH_GAP);
                let serve = (!force && fresh) || (force && forced_recently) || backing_off;
                serve.then(|| Ok(set.clone()))
            }
            None if backing_off => Some(Err(state
                .last_failure
                .as_ref()
                .map(|(_, err)| err.clone())
                .unwrap_or_default())),
            None => None,
        }
    }

    fn stale_keys(&self) -> Option<JwkSet> {
        self.cache().keys.as_ref().map(|(_, set)| set.clone())
    }

    fn record(&self, result: Result<JwkSet, String>) -> Result<JwkSet, String> {
        let now = Instant::now();
        let mut state = self.cache();
        match result {
            Ok(set) => {
                state.keys = Some((now, set.clone()));
                state.last_failure = None;
                Ok(set)
            }
            Err(err) => {
                state.last_failure = Some((now, err.clone()));
                match &state.keys {
                    Some((_, stale)) => {
                        tracing::warn!(error = %err, "JWKS refresh failed; serving cached keys");
                        Ok(stale.clone())
                    }
                    None => Err(err),
                }
            }
        }
    }

    async fn fetch(&self) -> Result<JwkSet, String> {
        let response = self
            .http
            .get(&self.url)
            .timeout(FETCH_TIMEOUT)
            .send()
            .await
            .map_err(|err| err.to_string())?;
        let response = response.error_for_status().map_err(|err| err.to_string())?;
        response
            .json::<JwkSet>()
            .await
            .map_err(|err| err.to_string())
    }
}

impl JwksSource for HttpJwks {
    fn keys(&self, force: bool) -> BoxFuture<'_, Result<JwkSet, String>> {
        Box::pin(async move {
            if let Some(answer) = self.cached(force, Instant::now()) {
                return answer;
            }
            let gate = match self.fetch_gate.try_lock() {
                Ok(gate) => gate,
                Err(_) => {
                    // A refresh is already running. With keys in hand, answer now rather than wait.
                    if let Some(stale) = self.stale_keys() {
                        return Ok(stale);
                    }
                    self.fetch_gate.lock().await
                }
            };
            // The refresh that held the gate may have stored keys while this request waited.
            if let Some(answer) = self.cached(force, Instant::now()) {
                return answer;
            }
            if force {
                self.cache().last_forced = Some(Instant::now());
            }
            let result = self.fetch().await;
            drop(gate);
            self.record(result)
        })
    }
}

pub struct StaticJwks {
    set: JwkSet,
}

impl StaticJwks {
    pub fn new(set: JwkSet) -> Self {
        Self { set }
    }
}

impl JwksSource for StaticJwks {
    fn keys(&self, _force: bool) -> BoxFuture<'_, Result<JwkSet, String>> {
        Box::pin(async move { Ok(self.set.clone()) })
    }
}
