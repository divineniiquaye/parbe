use std::fmt;

// A configuration value that must never be printed.
// `Debug` shows `<redacted>`, so a derived `Debug` on [`Config`] cannot leak it.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    #[must_use]
    pub fn from_raw(value: String) -> Self {
        Self(value)
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

pub const APP_ENVS: [&str; 3] = ["development", "preview", "production"];

// Reads `APP_ENV` fail-closed: only the exact names in [`APP_ENVS`] are kept.
// Unset, empty, misspelt (`Development`, `dev`) and unknown values become `production`, so a code
// is printed only when the value is exactly `development`.
#[must_use]
pub fn app_env_or_production(raw: Option<&str>) -> String {
    match raw {
        Some(value) if APP_ENVS.contains(&value) => value.to_owned(),
        _ => "production".to_owned(),
    }
}

#[must_use]
pub fn origin_list(raw: Option<&str>) -> Vec<String> {
    raw.map(|value| {
        value
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect()
    })
    .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub app_env: String,
    pub database_url: Option<String>,
    pub database_url_unpooled: Option<String>,
    pub jwks_url: Option<String>,
    pub issuer: Option<String>,
    pub audience: Option<String>,
    pub app_encryption_key: Option<Secret>,
    pub internal_service_token: Option<Secret>,
    // `CRON_SECRET`: the only bearer token `GET /internal/cron/tick` accepts (`api.md` §26).
    pub cron_secret: Option<Secret>,
    pub web_service_token: Option<Secret>,
    pub chat_socket_url: Option<String>,
    pub chat_allowed_origins: Vec<String>,
    pub admin_url: Option<String>,
    pub web_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let get = |key: &str| {
            lookup(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Self {
            app_env: app_env_or_production(get("APP_ENV").as_deref()),
            database_url: get("DATABASE_URL"),
            database_url_unpooled: get("DATABASE_URL_UNPOOLED"),
            jwks_url: get("BETTER_AUTH_JWKS_URL"),
            issuer: get("BETTER_AUTH_ISSUER"),
            audience: get("BETTER_AUTH_AUDIENCE"),
            app_encryption_key: get("APP_ENCRYPTION_KEY").map(Secret),
            internal_service_token: get("INTERNAL_SERVICE_TOKEN").map(Secret),
            cron_secret: get("CRON_SECRET").map(Secret),
            web_service_token: get("WEB_SERVICE_TOKEN").map(Secret),
            chat_socket_url: get("CHAT_SOCKET_URL"),
            chat_allowed_origins: origin_list(get("CHAT_ALLOWED_ORIGINS").as_deref()),
            admin_url: get("ADMIN_URL"),
            web_url: get("WEB_URL"),
        }
    }

    pub fn database_url_preferred(&self) -> Option<&str> {
        self.database_url_unpooled
            .as_deref()
            .or(self.database_url.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpooled_url_is_preferred() {
        let c = Config::from_lookup(|k| match k {
            "DATABASE_URL" => Some("postgres://pooled".into()),
            "DATABASE_URL_UNPOOLED" => Some("postgres://direct".into()),
            _ => None,
        });
        assert_eq!(c.database_url_preferred(), Some("postgres://direct"));
    }

    #[test]
    fn falls_back_to_pooled_url() {
        let c = Config::from_lookup(|k| (k == "DATABASE_URL").then(|| "postgres://pooled".into()));
        assert_eq!(c.database_url_preferred(), Some("postgres://pooled"));
    }

    #[test]
    fn secrets_are_read_but_never_printed() {
        let c = Config::from_lookup(|k| match k {
            "APP_ENCRYPTION_KEY" => Some("c2VjcmV0LWtleS1tYXRlcmlhbC1oZXJlLTMyLWJ5dGVz".into()),
            "INTERNAL_SERVICE_TOKEN" => Some("internal-token-value-that-is-long-enough".into()),
            "CRON_SECRET" => Some("cron-secret-value-that-is-long-enough".into()),
            "WEB_SERVICE_TOKEN" => Some("web-service-token-value-that-is-long".into()),
            _ => None,
        });
        assert_eq!(
            c.app_encryption_key.as_ref().map(Secret::expose),
            Some("c2VjcmV0LWtleS1tYXRlcmlhbC1oZXJlLTMyLWJ5dGVz")
        );
        assert_eq!(
            c.cron_secret.as_ref().map(Secret::expose),
            Some("cron-secret-value-that-is-long-enough")
        );
        assert_eq!(
            c.web_service_token.as_ref().map(Secret::expose),
            Some("web-service-token-value-that-is-long")
        );
        let shown = format!("{c:?}");
        assert!(!shown.contains("c2VjcmV0"), "{shown}");
        assert!(!shown.contains("internal-token-value"), "{shown}");
        assert!(!shown.contains("cron-secret-value"), "{shown}");
        assert!(!shown.contains("web-service-token-value"), "{shown}");
        assert!(shown.contains("<redacted>"));
    }

    #[test]
    fn the_scheduler_and_socket_settings_are_read_separately() {
        let c = Config::from_lookup(|key| match key {
            "CHAT_SOCKET_URL" => Some(" ws://localhost:8080/v1/chat/socket ".into()),
            "CHAT_ALLOWED_ORIGINS" => {
                Some(" http://localhost:3000 , http://localhost:3001 ,".into())
            }
            "CRON_SECRET" => Some(" ".into()),
            _ => None,
        });
        assert_eq!(
            c.chat_socket_url.as_deref(),
            Some("ws://localhost:8080/v1/chat/socket")
        );
        assert_eq!(
            c.chat_allowed_origins,
            vec!["http://localhost:3000", "http://localhost:3001"]
        );
        assert_eq!(c.cron_secret, None, "an empty value is missing");
        assert_eq!(c.web_service_token, None);
    }

    #[test]
    fn allowed_origins_are_exact_and_empty_means_none() {
        assert!(origin_list(None).is_empty());
        assert!(origin_list(Some("   ")).is_empty());
        assert!(origin_list(Some(", ,")).is_empty());
        assert_eq!(
            origin_list(Some("https://ebaarhomes.com")),
            vec!["https://ebaarhomes.com"]
        );
        // No normalisation: a trailing slash is a different origin and is kept as written.
        assert_eq!(
            origin_list(Some("https://ebaarhomes.com/")),
            vec!["https://ebaarhomes.com/"]
        );
        assert!(
            Config::from_lookup(|_| None)
                .chat_allowed_origins
                .is_empty()
        );
    }

    #[test]
    fn empty_values_are_missing_and_nothing_panics() {
        let c = Config::from_lookup(|_| Some("   ".into()));
        assert_eq!(c.database_url_preferred(), None);
        assert_eq!(c.jwks_url, None);
        assert_eq!(c.app_env, "production");
    }

    #[test]
    fn link_bases_are_read_separately() {
        let c = Config::from_lookup(|key| match key {
            "WEB_URL" => Some(" https://ebaarhomes.com ".into()),
            "ADMIN_URL" => Some("https://app.ebaarhomes.com".into()),
            _ => None,
        });
        assert_eq!(c.web_url.as_deref(), Some("https://ebaarhomes.com"));
        assert_eq!(c.admin_url.as_deref(), Some("https://app.ebaarhomes.com"));
        assert_eq!(Config::from_lookup(|_| None).web_url, None);
    }

    #[test]
    fn app_env_is_development_only_when_it_says_exactly_development() {
        assert_eq!(
            app_env_or_production(None),
            "production",
            "unset fails closed"
        );
        assert_eq!(app_env_or_production(Some("")), "production");
        assert_eq!(app_env_or_production(Some("Development")), "production");
        assert_eq!(app_env_or_production(Some("dev")), "production");
        assert_eq!(app_env_or_production(Some("staging")), "production");
        assert_eq!(app_env_or_production(Some("development")), "development");
        assert_eq!(app_env_or_production(Some("preview")), "preview");
        let from_env =
            Config::from_lookup(|key| (key == "APP_ENV").then(|| " development ".into()));
        assert_eq!(
            from_env.app_env, "development",
            "surrounding spaces are trimmed"
        );
        let unset = Config::from_lookup(|_| None);
        assert_eq!(unset.app_env, "production");
    }
}
