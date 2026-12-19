//! Password hashing and random token helpers shared by the API and CLI.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use thiserror::Error;

// Argon2id parameters from docs/08-security-operations.md.
const ARGON2_MEMORY_KIB: u32 = 19_456;
const ARGON2_ITERATIONS: u32 = 2;
const ARGON2_PARALLELISM: u32 = 1;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CryptoError {
    #[error("password hashing failed: {0}")]
    Hash(String),
    #[error("invalid password hash: {0}")]
    InvalidHash(String),
    #[error("weak password: {0}")]
    WeakPassword(String),
    #[error("random generation failed: {0}")]
    Random(String),
}

/// Password policy: at least 12 characters, containing both ASCII letters and digits.
pub fn validate_password_policy(password: &str) -> Result<(), CryptoError> {
    if password.chars().count() < 12 {
        return Err(CryptoError::WeakPassword(
            "密码长度至少为 12 个字符".to_owned(),
        ));
    }
    let has_letter = password.chars().any(|ch| ch.is_ascii_alphabetic());
    let has_digit = password.chars().any(|ch| ch.is_ascii_digit());
    if !has_letter || !has_digit {
        return Err(CryptoError::WeakPassword(
            "密码需同时包含字母和数字".to_owned(),
        ));
    }
    Ok(())
}

fn argon2() -> Result<Argon2<'static>, CryptoError> {
    let params = Params::new(
        ARGON2_MEMORY_KIB,
        ARGON2_ITERATIONS,
        ARGON2_PARALLELISM,
        None,
    )
    .map_err(|err| CryptoError::Hash(err.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn random_bytes(len: usize) -> Result<Vec<u8>, CryptoError> {
    let mut bytes = vec![0u8; len];
    let mut rng = OsRng;
    rng.try_fill_bytes(&mut bytes)
        .map_err(|err| CryptoError::Random(err.to_string()))?;
    Ok(bytes)
}

pub fn random_base64url(len: usize) -> Result<String, CryptoError> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes(len)?))
}

/// Uniform base62 string (rejection sampling avoids modulo bias).
pub fn random_base62(len: usize) -> Result<String, CryptoError> {
    const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    const LIMIT: u8 = 248; // 256 - (256 % 62)
    let mut out = String::with_capacity(len);
    while out.len() < len {
        let bytes = random_bytes(64)?;
        for byte in bytes {
            if byte < LIMIT && out.len() < len {
                out.push(ALPHABET[(byte % 62) as usize] as char);
            }
        }
    }
    Ok(out)
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub fn hash_password(password: &str) -> Result<String, CryptoError> {
    let salt_bytes = random_bytes(16)?;
    let salt =
        SaltString::encode_b64(&salt_bytes).map_err(|err| CryptoError::Hash(err.to_string()))?;
    let argon2 = argon2()?;
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| CryptoError::Hash(err.to_string()))
}

pub fn verify_password(password: &str, password_hash: &str) -> Result<bool, CryptoError> {
    let parsed = PasswordHash::new(password_hash)
        .map_err(|err| CryptoError::InvalidHash(err.to_string()))?;
    let argon2 = argon2()?;
    match argon2.verify_password(password.as_bytes(), &parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(err) => Err(CryptoError::InvalidHash(err.to_string())),
    }
}

type HmacSha256 = Hmac<Sha256>;

/// Hex-encoded HMAC-SHA256 used for optional client request signing.
pub fn hmac_sha256_hex(secret: &str, message: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(message);
    let bytes = mac.finalize().into_bytes();
    let mut out = String::with_capacity(64);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Constant-time verification of a hex-encoded HMAC-SHA256 signature.
pub fn verify_hmac_sha256_hex(secret: &str, message: &[u8], provided_hex: &str) -> bool {
    let Some(provided) = decode_hex(provided_hex.trim()) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(message);
    mac.verify_slice(&provided).is_ok()
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if !value.len().is_multiple_of(2) {
        return None;
    }
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = (bytes[index] as char).to_digit(16)?;
        let low = (bytes[index + 1] as char).to_digit(16)?;
        out.push(((high << 4) | low) as u8);
        index += 2;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies_passwords() {
        let hash = hash_password("correct horse battery").expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery", &hash).expect("verify"));
        assert!(!verify_password("wrong password", &hash).expect("verify wrong"));
    }

    #[test]
    fn random_tokens_have_expected_shape() {
        let a = random_base64url(32).expect("token");
        let b = random_base64url(32).expect("token");
        assert_eq!(a.len(), 43);
        assert_ne!(a, b);
        let key = random_base62(20).expect("base62");
        assert_eq!(key.len(), 20);
        assert!(key.bytes().all(|b| b.is_ascii_alphanumeric()));
    }

    #[test]
    fn hashes_sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_sha256_matches_reference_vector_and_verifies() {
        let expected = "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8";
        let message = b"The quick brown fox jumps over the lazy dog";
        assert_eq!(hmac_sha256_hex("key", message), expected);
        assert!(verify_hmac_sha256_hex("key", message, expected));
        assert!(verify_hmac_sha256_hex(
            "key",
            message,
            &expected.to_ascii_uppercase()
        ));
        assert!(!verify_hmac_sha256_hex("other", message, expected));
        assert!(!verify_hmac_sha256_hex("key", message, "not-hex"));
    }

    #[test]
    fn validates_password_policy() {
        assert!(validate_password_policy("admin1234567").is_ok());
        assert!(validate_password_policy("short1").is_err());
        assert!(validate_password_policy("onlyletterslong").is_err());
        assert!(validate_password_policy("1234567890123").is_err());
    }
}
