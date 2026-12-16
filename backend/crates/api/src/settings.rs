use std::env;
use std::time::Duration;

use crate::rate_limit::{
    DEFAULT_ORG_REQUESTS, DEFAULT_REQUESTS, DEFAULT_WINDOW_SECONDS, RateLimitConfig,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub port: u16,
    pub app_env: String,
    pub cors_origins: Vec<String>,
    /// `VERCEL_GIT_COMMIT_SHA` when the platform sets it (`/health` `commit`); not a secret.
    pub commit: Option<String>,
    /// The `/v1` limits: `API_RATE_LIMIT_REQUESTS` (per person, or per address without a token),
    /// `API_RATE_LIMIT_ORG_REQUESTS` (per organization), `API_RATE_LIMIT_WINDOW_SECONDS`, `API_TRUST_PROXY`.
    pub rate_limit: RateLimitConfig,
}

impl Settings {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| env::var(key).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let non_empty = |key: &str| {
            lookup(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Self {
            port: non_empty("PORT")
                .and_then(|p| p.parse().ok())
                .unwrap_or(8080),
            // Fail closed, as `parbe::config::Config`: only the exact names are kept.
            app_env: parbe::config::app_env_or_production(non_empty("APP_ENV").as_deref()),
            cors_origins: non_empty("API_CORS_ORIGINS")
                .map(|raw| {
                    raw.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            commit: non_empty("VERCEL_GIT_COMMIT_SHA"),
            rate_limit: RateLimitConfig {
                // A value that does not parse keeps the default: a typo must not turn the limit off.
                requests: non_empty("API_RATE_LIMIT_REQUESTS")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(DEFAULT_REQUESTS),
                org_requests: non_empty("API_RATE_LIMIT_ORG_REQUESTS")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(DEFAULT_ORG_REQUESTS),
                window: Duration::from_secs(
                    non_empty("API_RATE_LIMIT_WINDOW_SECONDS")
                        .and_then(|v| v.parse::<u64>().ok())
                        .filter(|secs| *secs > 0)
                        .unwrap_or(DEFAULT_WINDOW_SECONDS),
                ),
                trust_proxy: matches!(non_empty("API_TRUST_PROXY").as_deref(), Some("1" | "true")),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_unset() {
        let s = Settings::from_lookup(|_| None);
        assert_eq!(s.port, 8080);
        assert_eq!(s.app_env, "production", "unset APP_ENV fails closed");
        assert!(s.cors_origins.is_empty());
        assert_eq!(s.commit, None);
    }

    #[test]
    fn reads_the_vercel_commit_sha_when_set() {
        let s = Settings::from_lookup(|k| match k {
            "VERCEL_GIT_COMMIT_SHA" => Some(" 0f8db485106d8d066d4e98aa31f0e6a90bb063b5 ".into()),
            _ => None,
        });
        assert_eq!(
            s.commit.as_deref(),
            Some("0f8db485106d8d066d4e98aa31f0e6a90bb063b5")
        );
        let blank = Settings::from_lookup(|k| (k == "VERCEL_GIT_COMMIT_SHA").then(|| "  ".into()));
        assert_eq!(blank.commit, None);
    }

    #[test]
    fn reads_port_env_and_cors_list() {
        let s = Settings::from_lookup(|k| match k {
            "PORT" => Some("80".into()),
            "API_CORS_ORIGINS" => Some("https://a.test, https://b.test ,".into()),
            _ => None,
        });
        assert_eq!(s.port, 80);
        assert_eq!(s.cors_origins, vec!["https://a.test", "https://b.test"]);
    }

    #[test]
    fn the_rate_limits_default_to_120_per_person_and_600_per_org_without_a_proxy() {
        let s = Settings::from_lookup(|_| None);
        assert_eq!(s.rate_limit, RateLimitConfig::default());
        assert_eq!(s.rate_limit.requests, 120);
        assert_eq!(s.rate_limit.org_requests, 600);
        assert_eq!(s.rate_limit.window, Duration::from_secs(60));
        assert!(!s.rate_limit.trust_proxy);
    }

    #[test]
    fn reads_the_rate_limit_and_the_proxy_switch() {
        let s = Settings::from_lookup(|k| match k {
            "API_RATE_LIMIT_REQUESTS" => Some("30".into()),
            "API_RATE_LIMIT_ORG_REQUESTS" => Some("300".into()),
            "API_RATE_LIMIT_WINDOW_SECONDS" => Some("10".into()),
            "API_TRUST_PROXY" => Some("1".into()),
            _ => None,
        });
        assert_eq!(s.rate_limit.requests, 30);
        assert_eq!(s.rate_limit.org_requests, 300);
        assert_eq!(s.rate_limit.window, Duration::from_secs(10));
        assert!(s.rate_limit.trust_proxy);
    }

    #[test]
    fn a_malformed_rate_limit_keeps_the_default_instead_of_turning_it_off() {
        let s = Settings::from_lookup(|k| match k {
            "API_RATE_LIMIT_REQUESTS" => Some("lots".into()),
            "API_RATE_LIMIT_ORG_REQUESTS" => Some("many".into()),
            "API_RATE_LIMIT_WINDOW_SECONDS" => Some("0".into()),
            _ => None,
        });
        assert_eq!(s.rate_limit.requests, DEFAULT_REQUESTS);
        assert_eq!(s.rate_limit.org_requests, DEFAULT_ORG_REQUESTS);
        assert_eq!(
            s.rate_limit.window,
            Duration::from_secs(DEFAULT_WINDOW_SECONDS)
        );
    }

    #[test]
    fn zero_requests_is_the_explicit_way_to_turn_the_limit_off() {
        let s = Settings::from_lookup(|k| match k {
            "API_RATE_LIMIT_REQUESTS" => Some("0".into()),
            "API_RATE_LIMIT_ORG_REQUESTS" => Some("0".into()),
            _ => None,
        });
        assert_eq!(s.rate_limit.requests, 0);
        assert_eq!(s.rate_limit.org_requests, 0);
    }
}
