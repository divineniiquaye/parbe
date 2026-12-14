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
// Unset, empty, misspelt (`Development`, `dev`) and unknown values become `production`, so a
// development-only behaviour runs only when the value is exactly `development`.
#[must_use]
pub fn app_env_or_production(raw: Option<&str>) -> String {
    match raw {
        Some(value) if APP_ENVS.contains(&value) => value.to_owned(),
        _ => "production".to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub app_env: String,
    pub database_url: Option<String>,
    pub database_url_unpooled: Option<String>,
    pub jwks_url: Option<String>,
    pub issuer: Option<String>,
    pub audience: Option<String>,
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
    fn secrets_are_redacted_when_printed() {
        let secret = Secret::from_raw("a-value-that-must-not-print".to_owned());
        assert_eq!(secret.expose(), "a-value-that-must-not-print");
        let shown = format!("{secret:?}");
        assert!(!shown.contains("must-not-print"), "{shown}");
        assert_eq!(shown, "<redacted>");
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
            "WEB_URL" => Some(" https://parbe.example ".into()),
            "ADMIN_URL" => Some("https://app.parbe.example".into()),
            _ => None,
        });
        assert_eq!(c.web_url.as_deref(), Some("https://parbe.example"));
        assert_eq!(c.admin_url.as_deref(), Some("https://app.parbe.example"));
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
