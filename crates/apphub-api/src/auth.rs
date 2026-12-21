//! Admin session authentication, CSRF protection and login throttling.

use std::collections::HashMap;

use apphub_core::crypto::sha256_hex;
use apphub_db::{now_ms, repo};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;

use crate::error::ApiError;
use crate::middleware::RequestId;
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "apphub_session";
const LOGIN_WINDOW_MS: i64 = 15 * 60 * 1000;
const LOGIN_MAX_FAILURES: u32 = 5;

#[derive(Debug, Clone)]
pub struct AdminContext {
    pub session_id: String,
    pub admin_id: String,
    pub username: String,
    pub csrf_token: String,
}

#[derive(Debug, Clone, Default)]
struct FailureEntry {
    count: u32,
    locked_until: i64,
    last_failure: i64,
}

/// In-memory login failure tracker keyed by hashed client IP (single instance).
#[derive(Debug, Default)]
pub struct LoginLimiter {
    failures: HashMap<String, FailureEntry>,
}

impl LoginLimiter {
    pub fn is_locked(&mut self, key: &str, now: i64) -> bool {
        let Some(entry) = self.failures.get(key) else {
            return false;
        };
        entry.locked_until > now
    }

    /// Record a failed login attempt; returns `true` when the key becomes locked.
    pub fn record_failure(&mut self, key: &str, now: i64) -> bool {
        let entry = self.failures.entry(key.to_owned()).or_default();
        if now - entry.last_failure > LOGIN_WINDOW_MS {
            entry.count = 0;
        }
        entry.count = entry.count.saturating_add(1);
        entry.last_failure = now;
        let mut locked = entry.locked_until > now;
        if entry.count >= LOGIN_MAX_FAILURES {
            entry.locked_until = now + LOGIN_WINDOW_MS;
            entry.count = 0;
            locked = true;
        }
        // Opportunistic cleanup to bound memory usage.
        if self.failures.len() > 4096 {
            self.failures.retain(|_, value| {
                value.locked_until > now || now - value.last_failure < LOGIN_WINDOW_MS
            });
        }
        locked
    }

    pub fn reset(&mut self, key: &str) {
        self.failures.remove(key);
    }
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let header = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for pair in header.split(';') {
        let pair = pair.trim();
        if let Some((key, value)) = pair.split_once('=') {
            if key.trim() == name {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_owned());
                }
            }
        }
    }
    None
}

pub fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
    cookie_value(headers, SESSION_COOKIE)
}

pub fn request_id_from_request(req: &Request) -> Option<String> {
    req.extensions().get::<RequestId>().map(|id| id.0.clone())
}

pub fn ip_key(headers: &HeaderMap) -> String {
    let forwarded = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match forwarded {
        Some(ip) => sha256_hex(ip.as_bytes()),
        None => "local".to_owned(),
    }
}

pub fn optional_ip_key(headers: &HeaderMap) -> Option<String> {
    let forwarded = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    Some(sha256_hex(forwarded.as_bytes()))
}

pub fn user_agent(headers: &HeaderMap) -> Option<String> {
    let value = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|value| value.to_str().ok())?
        .trim();
    if value.is_empty() {
        None
    } else {
        Some(value.chars().take(512).collect())
    }
}

pub fn session_cookie(token: &str, max_age_secs: i64, secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure_flag}"
    )
}

/// Reject cross-origin unsafe requests when an `Origin` header is present.
/// Requests without `Origin` (curl, same-origin non-browser tools) are allowed.
pub fn origin_matches_host(headers: &HeaderMap) -> bool {
    let Some(origin) = headers
        .get("origin")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
    else {
        return true;
    };
    if origin.is_empty() || origin.eq_ignore_ascii_case("null") {
        return false;
    }
    let Some(host) = headers
        .get("host")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
    else {
        return true;
    };
    let origin_host = origin
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(origin);
    let origin_host = origin_host.split('/').next().unwrap_or("");
    !host.is_empty() && origin_host.eq_ignore_ascii_case(host)
}

pub fn clear_session_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure_flag}")
}

/// Middleware protecting all admin routes except login: validates the session
/// cookie, checks CSRF for unsafe methods and injects [`AdminContext`].
pub async fn admin_guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let rid = request_id_from_request(&req).unwrap_or_default();
    let fail = |err: ApiError| err.respond(&rid);

    let Some(token) = session_token_from_headers(req.headers()) else {
        return fail(ApiError::unauthorized("未登录或会话已过期"));
    };
    let session_id = sha256_hex(token.as_bytes());
    let mut db = state.db.clone();
    let session = match repo::auth::find_session_with_admin(&mut db, &session_id).await {
        Ok(Some(session)) => session,
        Ok(None) => return fail(ApiError::unauthorized("未登录或会话已过期")),
        Err(err) => return fail(ApiError::from_db(err)),
    };

    let now = now_ms();
    let idle_ms = state.session_idle_hours.max(1) * 3_600_000;
    if session.expires_at <= now || session.last_seen_at + idle_ms <= now {
        let _ = repo::auth::delete_session(&mut db, &session_id).await;
        return fail(ApiError::unauthorized("会话已过期，请重新登录"));
    }

    let method = req.method().clone();
    if !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS) {
        if !origin_matches_host(req.headers()) {
            return fail(ApiError::csrf_invalid());
        }
        let provided = req
            .headers()
            .get("x-csrf-token")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        if provided.is_empty() || provided != session.csrf_token {
            return fail(ApiError::csrf_invalid());
        }
    }

    if now - session.last_seen_at > 60_000 {
        let _ = repo::auth::touch_session(&mut db, &session_id, now).await;
    }

    req.extensions_mut().insert(AdminContext {
        session_id,
        admin_id: session.admin_id,
        username: session.username,
        csrf_token: session.csrf_token,
    });
    next.run(req).await
}

/// Extract the authenticated admin from request extensions (for handlers).
pub fn admin_from_extensions(
    extensions: &axum::http::Extensions,
) -> Result<AdminContext, ApiError> {
    extensions.get::<AdminContext>().cloned().ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "未登录或会话已过期",
        )
    })
}
