use std::env;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub port: u16,
    pub app_env: String,
    pub cors_origins: Vec<String>,
    /// `VERCEL_GIT_COMMIT_SHA` when the platform sets it (`/health` `commit`); not a secret.
    pub commit: Option<String>,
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
            // Fail closed, as `superhost::config::Config`: only the exact names are kept.
            app_env: superhost::config::app_env_or_production(non_empty("APP_ENV").as_deref()),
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
}
