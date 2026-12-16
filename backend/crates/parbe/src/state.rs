use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;

use crate::auth::{HttpJwks, JwtVerifier, TokenVerifier};
use crate::config::Config;
use crate::db;
use crate::error::AppError;
use crate::rate_limit::{Limiter, RateLimitConfig};

#[derive(Clone)]
pub struct AppState {
    pub db: Option<PgPool>,
    pub verifier: Option<Arc<dyn TokenVerifier>>,
    pub http: Option<reqwest::Client>,
    pub app_env: String,
    pub admin_url: Option<String>,
    pub web_url: Option<String>,
    /// Counts requests per organization, after membership is checked. `None` leaves organizations unlimited.
    pub org_limiter: Option<Arc<Limiter>>,
}

impl AppState {
    pub fn new(db: Option<PgPool>, verifier: Option<Arc<dyn TokenVerifier>>) -> Self {
        Self {
            db,
            verifier,
            http: jwks_client(),
            // Fail closed: a state built without configuration never reports development behaviour.
            app_env: "production".to_owned(),
            admin_url: None,
            web_url: None,
            org_limiter: None,
        }
    }

    #[must_use]
    pub fn with_app_env(mut self, app_env: &str) -> Self {
        self.app_env = app_env.to_owned();
        self
    }

    #[must_use]
    pub fn with_admin_url(mut self, admin_url: Option<&str>) -> Self {
        self.admin_url = admin_url.map(str::to_owned);
        self
    }

    /// Limits organizations by `config.org_requests` in `config.window`. A limit of `0` leaves them unlimited.
    #[must_use]
    pub fn with_org_limit(mut self, config: &RateLimitConfig) -> Self {
        self.org_limiter =
            (config.org_requests > 0).then(|| Arc::new(Limiter::new(config.for_orgs())));
        self
    }

    pub fn from_config(config: &Config) -> Self {
        let db = config
            .database_url_preferred()
            .and_then(|url| match db::connect_lazy(url) {
                Ok(pool) => Some(pool),
                Err(err) => {
                    tracing::error!(error = %err, "database URL rejected; running without a database");
                    None
                }
            });
        if db.is_none() {
            tracing::warn!("no database configured; /v1 routes will return 500");
        }

        let http = jwks_client();
        let verifier: Option<Arc<dyn TokenVerifier>> = match (
            config.jwks_url.as_deref(),
            config.issuer.as_deref(),
            config.audience.as_deref(),
            http.as_ref(),
        ) {
            (Some(jwks), Some(issuer), Some(audience), Some(client)) => {
                let source = HttpJwks::new(jwks, client.clone());
                Some(Arc::new(JwtVerifier::new(
                    Arc::new(source),
                    issuer,
                    audience,
                )))
            }
            _ => {
                tracing::warn!(
                    "BETTER_AUTH_JWKS_URL/ISSUER/AUDIENCE not all set, or the HTTP client is unavailable; authenticated routes will fail"
                );
                None
            }
        };

        Self {
            db,
            verifier,
            http,
            app_env: config.app_env.clone(),
            admin_url: config.admin_url.clone(),
            web_url: config.web_url.clone(),
            org_limiter: None,
        }
    }

    pub fn pool(&self) -> Result<&PgPool, AppError> {
        self.db
            .as_ref()
            .ok_or_else(|| AppError::internal("database is not configured"))
    }

    pub fn verifier(&self) -> Result<&Arc<dyn TokenVerifier>, AppError> {
        self.verifier
            .as_ref()
            .ok_or_else(|| AppError::internal("token verifier is not configured"))
    }
}

// Redirects are never followed.
fn jwks_client() -> Option<reqwest::Client> {
    match reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    {
        Ok(client) => Some(client),
        Err(err) => {
            tracing::error!(error = %err, "could not build the JWKS HTTP client; token verification is unavailable");
            None
        }
    }
}
