use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;

use crate::auth::{HttpJwks, JwtVerifier, TokenVerifier};
use crate::config::{Config, Secret};
use crate::crypto::EncryptionKey;
use crate::db;
use crate::error::AppError;
use crate::features::chat::socket::{ChatHub, ChatLimits, hub::IDLE_STOP};
use crate::features::ical::fetch::{self, SystemResolver};
use crate::features::integrations::{ProviderEndpoints, ProviderRegistry};

#[derive(Clone)]
pub struct AppState {
    pub db: Option<PgPool>,
    pub verifier: Option<Arc<dyn TokenVerifier>>,
    pub http: Option<reqwest::Client>,
    pub ical: Option<reqwest::Client>,
    pub allow_private_hosts: bool,
    pub providers: Arc<ProviderRegistry>,
    pub provider_endpoints: ProviderEndpoints,
    pub internal_token: Option<Secret>,
    pub cron_secret: Option<Secret>,
    pub web_service_token: Option<Secret>,
    pub chat_socket_url: Option<String>,
    pub chat_allowed_origins: Vec<String>,
    pub chat_limits: ChatLimits,
    pub chat: Arc<ChatHub>,
    pub app_env: String,
    pub admin_url: Option<String>,
    pub web_url: Option<String>,
}

impl AppState {
    pub fn new(db: Option<PgPool>, verifier: Option<Arc<dyn TokenVerifier>>) -> Self {
        Self {
            db,
            verifier,
            http: jwks_client(),
            ical: ical_client(),
            allow_private_hosts: false,
            providers: Arc::new(ProviderRegistry::new(None)),
            provider_endpoints: ProviderEndpoints::default(),
            internal_token: None,
            cron_secret: None,
            web_service_token: None,
            chat_socket_url: None,
            chat_allowed_origins: Vec::new(),
            chat_limits: ChatLimits::default(),
            chat: Arc::new(ChatHub::new(None, IDLE_STOP)),
            // Fail closed: a state built without configuration never prints a code.
            app_env: "production".to_owned(),
            admin_url: None,
            web_url: None,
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

    #[must_use]
    pub fn with_internal_token(mut self, token: Option<&str>) -> Self {
        self.internal_token = token.map(|value| Secret::from_raw(value.to_owned()));
        self
    }

    #[must_use]
    pub fn with_cron_secret(mut self, secret: Option<&str>) -> Self {
        self.cron_secret = secret.map(|value| Secret::from_raw(value.to_owned()));
        self
    }

    #[must_use]
    pub fn with_web_service_token(mut self, token: Option<&str>) -> Self {
        self.web_service_token = token.map(|value| Secret::from_raw(value.to_owned()));
        self
    }

    #[must_use]
    pub fn with_chat_socket_url(mut self, url: Option<&str>) -> Self {
        self.chat_socket_url = url.map(str::to_owned);
        self
    }

    #[must_use]
    pub fn with_chat_allowed_origins(mut self, origins: Vec<String>) -> Self {
        self.chat_allowed_origins = origins;
        self
    }

    #[must_use]
    pub fn with_chat_limits(mut self, limits: ChatLimits) -> Self {
        self.chat_limits = limits;
        self
    }

    #[must_use]
    pub fn with_chat_fanout(mut self, unpooled_url: Option<&str>, idle_stop: Duration) -> Self {
        self.chat = Arc::new(ChatHub::new(unpooled_url.map(str::to_owned), idle_stop));
        self
    }

    #[must_use]
    pub fn with_encryption_key(mut self, key: Option<EncryptionKey>) -> Self {
        self.providers = Arc::new(ProviderRegistry::new(key));
        self
    }

    #[must_use]
    pub fn with_provider_endpoints(mut self, endpoints: ProviderEndpoints) -> Self {
        self.provider_endpoints = endpoints;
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

        let encryption_key = match config.app_encryption_key.as_ref() {
            None => {
                tracing::error!(
                    "APP_ENCRYPTION_KEY is not set: provider credentials are unavailable and every provider uses the log sender"
                );
                None
            }
            Some(raw) => match EncryptionKey::from_base64(raw.expose()) {
                Ok(key) => Some(key),
                Err(_) => {
                    tracing::error!(
                        "APP_ENCRYPTION_KEY is malformed (32 bytes, standard base64): every provider uses the log sender"
                    );
                    None
                }
            },
        };

        if let Some(token) = config.internal_service_token.as_ref()
            && crate::internal::token_state(Some(token)) != crate::internal::TokenState::Configured
        {
            tracing::error!(
                "INTERNAL_SERVICE_TOKEN is shorter than 32 characters: every /internal call is refused"
            );
        }
        if let Some(token) = config.cron_secret.as_ref()
            && crate::internal::token_state(Some(token)) != crate::internal::TokenState::Configured
        {
            tracing::error!(
                "CRON_SECRET is shorter than 32 characters: every /internal/cron/tick call is refused"
            );
        }
        if let Some(token) = config.web_service_token.as_ref()
            && crate::internal::token_state(Some(token)) != crate::internal::TokenState::Configured
        {
            tracing::error!(
                "WEB_SERVICE_TOKEN is shorter than 32 characters: every web-service call is refused"
            );
        }

        Self {
            db,
            verifier,
            http,
            ical: ical_client(),
            allow_private_hosts: false,
            providers: Arc::new(ProviderRegistry::new(encryption_key)),
            provider_endpoints: ProviderEndpoints::default(),
            internal_token: config.internal_service_token.clone(),
            cron_secret: config.cron_secret.clone(),
            web_service_token: config.web_service_token.clone(),
            chat_socket_url: config.chat_socket_url.clone(),
            chat_allowed_origins: config.chat_allowed_origins.clone(),
            chat_limits: ChatLimits::default(),
            // The Neon pooler cannot LISTEN (`api.md` §24.4): prefer the unpooled URL, fall back to
            // the pooled one for single-URL local deployments.
            chat: Arc::new(ChatHub::new(
                config
                    .database_url_unpooled
                    .clone()
                    .or_else(|| config.database_url.clone()),
                IDLE_STOP,
            )),
            app_env: config.app_env.clone(),
            admin_url: config.admin_url.clone(),
            web_url: config.web_url.clone(),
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

fn ical_client() -> Option<reqwest::Client> {
    match fetch::client(Arc::new(SystemResolver)) {
        Ok(client) => Some(client),
        Err(err) => {
            tracing::error!(error = %err, "could not build the iCal client; iCal sync is unavailable");
            None
        }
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
