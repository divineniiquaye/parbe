use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;

use super::jwks::JwksSource;

pub const LEEWAY_SECONDS: u64 = 30;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedToken {
    pub sub: String,
    pub email: String,
    pub name: String,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    #[error("token rejected")]
    Rejected,
    #[error("signing keys unavailable: {0}")]
    KeysUnavailable(String),
}

pub trait TokenVerifier: Send + Sync {
    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<VerifiedToken, AuthError>>;
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    name: Option<String>,
    #[serde(rename = "emailVerified")]
    email_verified: Option<bool>,
    #[serde(rename = "phoneNumber")]
    phone_number: Option<String>,
    #[serde(rename = "phoneNumberVerified")]
    phone_number_verified: Option<bool>,
}

fn e164(raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_owned();
    let digits = trimmed.strip_prefix('+')?;
    let valid = (7..=15).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0');
    valid.then_some(trimmed)
}

pub struct JwtVerifier {
    keys: Arc<dyn JwksSource>,
    issuer: String,
    audience: String,
}

impl JwtVerifier {
    pub fn new(
        keys: Arc<dyn JwksSource>,
        issuer: impl Into<String>,
        audience: impl Into<String>,
    ) -> Self {
        Self {
            keys,
            issuer: issuer.into(),
            audience: audience.into(),
        }
    }

    async fn decoding_key(&self, kid: &str) -> Result<DecodingKey, AuthError> {
        let set = self
            .keys
            .keys(false)
            .await
            .map_err(AuthError::KeysUnavailable)?;
        let jwk = match set.find(kid) {
            Some(jwk) => jwk.clone(),
            None => {
                let refreshed = self
                    .keys
                    .keys(true)
                    .await
                    .map_err(AuthError::KeysUnavailable)?;
                refreshed.find(kid).cloned().ok_or(AuthError::Rejected)?
            }
        };
        DecodingKey::from_jwk(&jwk).map_err(|_| AuthError::Rejected)
    }
}

impl TokenVerifier for JwtVerifier {
    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<VerifiedToken, AuthError>> {
        Box::pin(async move {
            let header = decode_header(token).map_err(|_| AuthError::Rejected)?;
            if header.alg != Algorithm::EdDSA {
                return Err(AuthError::Rejected);
            }
            let kid = header.kid.ok_or(AuthError::Rejected)?;
            let key = self.decoding_key(&kid).await?;

            let mut validation = Validation::new(Algorithm::EdDSA);
            validation.leeway = LEEWAY_SECONDS;
            validation.validate_exp = true;
            validation.required_spec_claims = ["exp", "iss", "aud", "sub"]
                .into_iter()
                .map(str::to_owned)
                .collect();
            validation.set_issuer(&[self.issuer.as_str()]);
            validation.set_audience(&[self.audience.as_str()]);

            let claims = decode::<Claims>(token, &key, &validation)
                .map_err(|_| AuthError::Rejected)?
                .claims;
            let email = claims
                .email
                .map(|e| e.trim().to_lowercase())
                .filter(|e| !e.is_empty())
                .ok_or(AuthError::Rejected)?;
            let phone = e164(claims.phone_number);
            let phone_verified = phone.is_some() && claims.phone_number_verified.unwrap_or(false);
            Ok(VerifiedToken {
                sub: claims.sub,
                email,
                name: claims.name.unwrap_or_default().trim().to_owned(),
                email_verified: claims.email_verified.unwrap_or(false),
                phone,
                phone_verified,
            })
        })
    }
}
