//! AppKey authentication, optional HMAC request signing and shared validation
//! helpers for `/api/v1/client/*`.

use apphub_core::crypto::{sha256_hex, verify_hmac_sha256_hex};
use apphub_db::{now_ms, repo};
use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const MAX_SIGNATURE_BODY_BYTES: usize = 1024 * 1024;
const SIGNATURE_TOLERANCE_MS: i64 = 5 * 60 * 1000;
const NONCE_TTL_MS: i64 = 5 * 60 * 1000;

#[derive(Debug, Clone)]
pub struct ClientContext {
    pub product_id: String,
}

fn app_key_error() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "APP_KEY_INVALID", "无效的 AppKey")
}

fn signature_error(message: &str) -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "SIGNATURE_INVALID", message)
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Middleware guarding client endpoints with `X-App-Key` and optional HMAC
/// signatures (`X-Timestamp`, `X-Nonce`, `X-Signature`).
pub async fn client_guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let Some(app_key) = header_str(req.headers(), "x-app-key").map(str::to_owned) else {
        return app_key_error().into_response();
    };

    let mut db = state.db.clone();
    let product = match repo::products::get_product_by_app_key(&mut db, &app_key).await {
        Ok(product) => product,
        Err(err) => return ApiError::from_db(err).into_response(),
    };
    let Some(product) = product.filter(|product| product.status == "published") else {
        return app_key_error().into_response();
    };

    let is_safe_method = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if product.require_client_signature && !is_safe_method {
        let timestamp_raw = header_str(req.headers(), "x-timestamp").map(str::to_owned);
        let nonce = header_str(req.headers(), "x-nonce").map(str::to_owned);
        let signature = header_str(req.headers(), "x-signature").map(str::to_owned);

        let (Some(timestamp_raw), Some(nonce), Some(signature)) = (timestamp_raw, nonce, signature)
        else {
            return signature_error("缺少签名请求头").into_response();
        };
        let Ok(timestamp) = timestamp_raw.parse::<i64>() else {
            return signature_error("X-Timestamp 不合法").into_response();
        };
        let now = now_ms();
        if (now - timestamp).abs() > SIGNATURE_TOLERANCE_MS {
            return signature_error("请求时间戳超出允许范围").into_response();
        }
        if nonce.len() < 8 || nonce.len() > 64 || !nonce.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return signature_error("X-Nonce 不合法").into_response();
        }

        let method = req.method().clone();
        let path = req.uri().path().to_owned();
        let (parts, body) = req.into_parts();
        let bytes = match to_bytes(body, MAX_SIGNATURE_BODY_BYTES).await {
            Ok(bytes) => bytes,
            Err(_) => return ApiError::payload_too_large("请求体过大").into_response(),
        };
        let body_hash = sha256_hex(&bytes);
        let canonical = format!(
            "{timestamp_raw}\n{nonce}\n{}\n{path}\n{body_hash}",
            method.as_str()
        );
        if !verify_hmac_sha256_hex(&product.app_secret, canonical.as_bytes(), &signature) {
            return signature_error("请求签名校验失败").into_response();
        }

        {
            let mut cache = state
                .nonce_cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.retain(|_, expires_at| *expires_at > now);
            let key = format!("{}:{nonce}", product.app_key);
            if cache.contains_key(&key) {
                return signature_error("请求 nonce 已被使用").into_response();
            }
            cache.insert(key, now + NONCE_TTL_MS);
        }

        req = Request::from_parts(parts, Body::from(bytes));
    }

    req.extensions_mut().insert(ClientContext {
        product_id: product.id,
    });
    next.run(req).await
}

/// Optional header lookup helper for client handlers.
pub fn optional_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    header_str(headers, name)
}

pub fn valid_device_id(value: &str) -> bool {
    (8..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'))
}

pub fn required_device_id(headers: &HeaderMap) -> ApiResult<String> {
    let value = header_str(headers, "x-device-id").unwrap_or("");
    if valid_device_id(value) {
        Ok(value.to_owned())
    } else {
        Err(ApiError::validation_details(
            "缺少或非法的 X-Device-Id 请求头",
            serde_json::json!({ "field": "device_id" }),
        ))
    }
}

pub fn optional_device_id(headers: &HeaderMap) -> Option<String> {
    header_str(headers, "x-device-id")
        .filter(|value| valid_device_id(value))
        .map(str::to_owned)
}

/// Normalize a lowercase token such as `platform`, `arch` or `channel`.
pub fn normalize_token(value: &str, field: &str, max_len: usize) -> ApiResult<String> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty()
        || normalized.len() > max_len
        || !normalized
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        return Err(ApiError::validation_details(
            format!("{field} 格式不合法"),
            serde_json::json!({ "field": field }),
        ));
    }
    Ok(normalized)
}

/// Normalize an optional value: empty strings become `None`.
pub fn normalize_optional(
    value: Option<&str>,
    field: &str,
    max_len: usize,
) -> ApiResult<Option<String>> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => Ok(Some(normalize_token(value, field, max_len)?)),
        None => Ok(None),
    }
}
