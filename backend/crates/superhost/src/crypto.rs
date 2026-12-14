// No type here implements `Serialize` for a secret, and every `Debug` impl redacts.

use std::collections::BTreeMap;
use std::fmt;

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::Engine as _;
use serde_json::{Map, Value};
use thiserror::Error;
use uuid::Uuid;

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;
pub const KEY_VERSION: i16 = 1;

const KEY_CHECK_AAD: &[u8] = b"superhost-key-check";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CryptoError {
    #[error("APP_ENCRYPTION_KEY is not valid base64")]
    InvalidKeyEncoding,
    #[error("APP_ENCRYPTION_KEY must decode to 32 bytes")]
    InvalidKeyLength,
    #[error("provider setting is malformed")]
    Malformed,
    #[error("provider setting could not be encrypted")]
    Encrypt,
    #[error("provider setting could not be decrypted")]
    Decrypt,
}

#[derive(Clone)]
pub struct EncryptionKey {
    bytes: [u8; KEY_LEN],
}

impl EncryptionKey {
    pub fn from_base64(encoded: &str) -> Result<Self, CryptoError> {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .map_err(|_| CryptoError::InvalidKeyEncoding)?;
        let bytes: [u8; KEY_LEN] = decoded
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength)?;
        Ok(Self { bytes })
    }

    #[must_use]
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self { bytes }
    }

    fn cipher(&self) -> Aes256Gcm {
        let key: Key<Aes256Gcm> = self.bytes.into();
        Aes256Gcm::new(&key)
    }

    pub fn seal(&self, plaintext: &[u8], aad: &Aad) -> Result<Sealed, CryptoError> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let ciphertext = self
            .cipher()
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| CryptoError::Encrypt)?;
        let mut bytes = [0_u8; NONCE_LEN];
        bytes.copy_from_slice(&nonce);
        Ok(Sealed {
            ciphertext,
            nonce: bytes,
        })
    }

    pub fn open(&self, sealed: &Sealed, aad: &Aad) -> Result<Vec<u8>, CryptoError> {
        self.cipher()
            .decrypt(
                &Nonce::from(sealed.nonce),
                Payload {
                    msg: &sealed.ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| CryptoError::Decrypt)
    }

    pub fn seal_secrets(&self, secrets: &SecretMap, aad: &Aad) -> Result<Sealed, CryptoError> {
        let mut plaintext = serde_json::to_vec(&secrets.0).map_err(|_| CryptoError::Encrypt)?;
        let sealed = self.seal(&plaintext, aad);
        plaintext.fill(0);
        sealed
    }

    pub fn open_secrets(&self, sealed: &Sealed, aad: &Aad) -> Result<SecretMap, CryptoError> {
        let mut plaintext = self.open(sealed, aad)?;
        let parsed = serde_json::from_slice::<BTreeMap<String, String>>(&plaintext)
            .map_err(|_| CryptoError::Decrypt);
        plaintext.fill(0);
        parsed.map(SecretMap)
    }

    pub fn key_check(&self) -> Result<String, CryptoError> {
        let tag = self
            .cipher()
            .encrypt(
                &Nonce::from([0_u8; NONCE_LEN]),
                Payload {
                    msg: &[],
                    aad: KEY_CHECK_AAD,
                },
            )
            .map_err(|_| CryptoError::Encrypt)?;
        Ok(tag.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl fmt::Debug for EncryptionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EncryptionKey(<redacted>)")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Sealed {
    ciphertext: Vec<u8>,
    nonce: [u8; NONCE_LEN],
}

impl Sealed {
    pub fn from_parts(ciphertext: Vec<u8>, nonce: &[u8]) -> Result<Self, CryptoError> {
        let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| CryptoError::Malformed)?;
        if ciphertext.len() < TAG_LEN {
            return Err(CryptoError::Malformed);
        }
        Ok(Self { ciphertext, nonce })
    }

    #[must_use]
    pub fn ciphertext(&self) -> &[u8] {
        &self.ciphertext
    }

    #[must_use]
    pub fn nonce(&self) -> &[u8; NONCE_LEN] {
        &self.nonce
    }
}

impl fmt::Debug for Sealed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sealed")
            .field("ciphertext_len", &self.ciphertext.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Aad(String);

impl Aad {
    #[must_use]
    pub fn provider_settings(org_id: Uuid, provider: &str) -> Self {
        Self(format!("provider_settings|{org_id}|{provider}"))
    }

    fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl fmt::Debug for Aad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Aad").field(&self.0).finish()
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct SecretMap(BTreeMap<String, String>);

impl SecretMap {
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self(
            pairs
                .into_iter()
                .map(|(field, value)| (field.into(), value.into()))
                .collect(),
        )
    }

    #[must_use]
    pub fn get(&self, field: &str) -> Option<&str> {
        self.0.get(field).map(String::as_str)
    }

    pub fn fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(field, value)| (field.as_str(), value.as_str()))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    // The last four characters of each value, as the JSON object stored in `secret_last4`.
    // Callers must reject values shorter than eight characters first, so no whole secret shows.
    #[must_use]
    pub fn last4_json(&self) -> Value {
        let map: Map<String, Value> = self
            .0
            .iter()
            .map(|(field, value)| {
                let tail: String = value
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                (field.clone(), Value::String(tail))
            })
            .collect();
        Value::Object(map)
    }
}

impl fmt::Debug for SecretMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for field in self.0.keys() {
            map.entry(field, &"<redacted>");
        }
        map.finish()
    }
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    const SECRET_VALUE: &str = "sk_test_cfg01_example_key";

    fn key() -> EncryptionKey {
        EncryptionKey::from_bytes([0x5a; KEY_LEN])
    }

    fn aad(org: Uuid) -> Aad {
        Aad::provider_settings(org, "plunk")
    }

    fn secrets() -> SecretMap {
        SecretMap::from_pairs([("apiKey", SECRET_VALUE)])
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let org = Uuid::new_v4();
        let sealed = key().seal_secrets(&secrets(), &aad(org)).unwrap();

        let opened = key().open_secrets(&sealed, &aad(org)).unwrap();

        assert_eq!(opened, secrets());
        assert_eq!(opened.get("apiKey"), Some(SECRET_VALUE));
    }

    #[test]
    fn every_seal_draws_a_fresh_nonce() {
        let org = Uuid::new_v4();
        let first = key().seal_secrets(&secrets(), &aad(org)).unwrap();
        let second = key().seal_secrets(&secrets(), &aad(org)).unwrap();

        assert_ne!(first.nonce(), second.nonce());
        assert_ne!(first.ciphertext(), second.ciphertext());
    }

    #[test]
    fn wrong_aad_fails_for_another_org_or_provider() {
        let org = Uuid::new_v4();
        let sealed = key().seal_secrets(&secrets(), &aad(org)).unwrap();

        assert_eq!(
            key()
                .open_secrets(&sealed, &aad(Uuid::new_v4()))
                .unwrap_err(),
            CryptoError::Decrypt
        );
        assert_eq!(
            key()
                .open_secrets(&sealed, &Aad::provider_settings(org, "appstract_sms"))
                .unwrap_err(),
            CryptoError::Decrypt
        );
    }

    #[test]
    fn a_wrong_key_fails() {
        let org = Uuid::new_v4();
        let sealed = key().seal_secrets(&secrets(), &aad(org)).unwrap();
        let other = EncryptionKey::from_bytes([0x11; KEY_LEN]);

        assert_eq!(
            other.open_secrets(&sealed, &aad(org)).unwrap_err(),
            CryptoError::Decrypt
        );
    }

    #[test]
    fn a_tampered_ciphertext_fails() {
        let org = Uuid::new_v4();
        let sealed = key().seal_secrets(&secrets(), &aad(org)).unwrap();
        let mut ciphertext = sealed.ciphertext().to_vec();
        ciphertext[0] ^= 0x01;
        let tampered = Sealed::from_parts(ciphertext, sealed.nonce()).unwrap();

        assert_eq!(
            key().open_secrets(&tampered, &aad(org)).unwrap_err(),
            CryptoError::Decrypt
        );
    }

    #[test]
    fn a_tampered_tag_or_nonce_fails() {
        let org = Uuid::new_v4();
        let sealed = key().seal_secrets(&secrets(), &aad(org)).unwrap();
        let mut ciphertext = sealed.ciphertext().to_vec();
        let last = ciphertext.len() - 1;
        ciphertext[last] ^= 0x80;
        let bad_tag = Sealed::from_parts(ciphertext, sealed.nonce()).unwrap();
        let mut nonce = *sealed.nonce();
        nonce[0] ^= 0x01;
        let bad_nonce = Sealed::from_parts(sealed.ciphertext().to_vec(), &nonce).unwrap();

        assert_eq!(
            key().open_secrets(&bad_tag, &aad(org)).unwrap_err(),
            CryptoError::Decrypt
        );
        assert_eq!(
            key().open_secrets(&bad_nonce, &aad(org)).unwrap_err(),
            CryptoError::Decrypt
        );
    }

    #[test]
    fn a_damaged_row_is_malformed_not_a_panic() {
        assert_eq!(
            Sealed::from_parts(vec![1; 32], &[0; 11]).unwrap_err(),
            CryptoError::Malformed
        );
        assert_eq!(
            Sealed::from_parts(vec![1; 15], &[0; NONCE_LEN]).unwrap_err(),
            CryptoError::Malformed
        );
    }

    #[test]
    fn key_check_is_stable_per_key_and_differs_between_keys() {
        let first = key().key_check().unwrap();
        let again = key().key_check().unwrap();
        let other = EncryptionKey::from_bytes([0x11; KEY_LEN])
            .key_check()
            .unwrap();

        assert_eq!(first, again);
        assert_ne!(first, other);
        assert_eq!(first.len(), 2 * TAG_LEN);
        assert!(
            first
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    #[test]
    fn key_must_be_32_base64_bytes_and_errors_do_not_echo_it() {
        let good = STANDARD.encode([7_u8; KEY_LEN]);
        assert!(EncryptionKey::from_base64(&format!("  {good}\n")).is_ok());

        let not_base64 = EncryptionKey::from_base64("not-base64-hunter2").unwrap_err();
        assert_eq!(not_base64, CryptoError::InvalidKeyEncoding);
        assert!(!not_base64.to_string().contains("hunter2"));

        let short = EncryptionKey::from_base64(&STANDARD.encode([1_u8; 31])).unwrap_err();
        assert_eq!(short, CryptoError::InvalidKeyLength);
        assert!(!short.to_string().contains("[1, 1"));
    }

    #[test]
    fn debug_never_prints_secret_values_or_key_bytes() {
        let rendered = format!("{:?}", secrets());
        assert!(!rendered.contains(SECRET_VALUE), "{rendered}");
        assert!(rendered.contains("apiKey"));

        let rendered = format!("{:?}", key());
        assert!(!rendered.contains("5a"), "{rendered}");
        assert!(rendered.contains("redacted"));

        let sealed = key().seal_secrets(&secrets(), &aad(Uuid::nil())).unwrap();
        let rendered = format!("{sealed:?}");
        assert!(!rendered.contains("apiKey") && !rendered.contains(SECRET_VALUE));
    }

    #[test]
    fn last4_keeps_only_the_tail() {
        let tail = secrets().last4_json();
        assert_eq!(tail["apiKey"], "_key");
        assert!(!tail.to_string().contains(SECRET_VALUE));
    }
}
