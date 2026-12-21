//! TOTP (RFC 6238) helpers for optional administrator MFA.

use hmac::{Hmac, Mac};
use sha1::Sha1;

use crate::crypto::{random_bytes, CryptoError};

type HmacSha1 = Hmac<Sha1>;

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const PERIOD_SECONDS: i64 = 30;

pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn base32_decode(value: &str) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = value
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != b'=')
        .map(|byte| byte.to_ascii_uppercase())
        .collect();
    let mut out = Vec::with_capacity(cleaned.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for byte in cleaned {
        let index = BASE32_ALPHABET.iter().position(|item| *item == byte)?;
        buffer = (buffer << 5) | index as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

pub fn generate_secret() -> Result<String, CryptoError> {
    Ok(base32_encode(&random_bytes(20)?))
}

pub fn totp_code(secret: &str, timestamp_ms: i64) -> Option<String> {
    let key = base32_decode(secret)?;
    let counter = timestamp_ms.div_euclid(PERIOD_SECONDS * 1000) as u64;
    let mut mac = HmacSha1::new_from_slice(&key).ok()?;
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[19] & 0x0f);
    let binary = (u32::from(digest[offset] & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    Some(format!("{:06}", binary % 1_000_000))
}

/// Verify a 6-digit TOTP code allowing ±1 time step (30s) clock skew.
pub fn verify_totp(secret: &str, code: &str, timestamp_ms: i64) -> bool {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    (-1..=1).any(|step| {
        totp_code(secret, timestamp_ms + step * PERIOD_SECONDS * 1000)
            .is_some_and(|expected| expected == code)
    })
}

pub fn otpauth_uri(issuer: &str, account: &str, secret: &str) -> String {
    let label = format!("{issuer}:{account}").replace(' ', "%20");
    format!(
        "otpauth://totp/{label}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits=6&period={PERIOD_SECONDS}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_round_trip_and_rfc6238_vector() {
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        assert_eq!(base32_decode(secret).expect("decode").len(), 20);
        assert_eq!(totp_code(secret, 59_000).as_deref(), Some("287082"));
        assert!(verify_totp(secret, "287082", 59_000));
        assert!(verify_totp(secret, "287082", 59_000 + 29_000));
        assert!(!verify_totp(secret, "000000", 59_000));
        assert!(!verify_totp(secret, "abc", 59_000));
    }

    #[test]
    fn generated_secret_is_valid_base32_and_verifiable() {
        let secret = generate_secret().expect("secret");
        assert_eq!(secret.len(), 32);
        assert!(base32_decode(&secret).is_some());
        let now = 1_760_000_000_000;
        let code = totp_code(&secret, now).expect("code");
        assert!(verify_totp(&secret, &code, now));
        assert!(otpauth_uri("AppHub", "admin", &secret).starts_with("otpauth://totp/AppHub:admin?"));
    }
}
