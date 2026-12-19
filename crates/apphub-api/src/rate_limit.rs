//! Simple in-memory fixed-window rate limiter (single instance).

use std::collections::HashMap;

use apphub_db::now_ms;
use axum::http::HeaderMap;

use crate::auth::ip_key;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Debug, Default)]
pub struct RateLimiter {
    entries: HashMap<String, (i64, u32)>,
}

impl RateLimiter {
    /// Returns `true` if the request is allowed, `false` when the limit is exceeded.
    pub fn check(&mut self, key: &str, limit: u32, window_ms: i64, now: i64) -> bool {
        if let Some((window_start, count)) = self.entries.get_mut(key) {
            if now - *window_start >= window_ms {
                *window_start = now;
                *count = 0;
            }
            if *count >= limit {
                return false;
            }
            *count += 1;
            return true;
        }

        self.entries.insert(key.to_owned(), (now, 1));
        if self.entries.len() > 4096 {
            self.entries
                .retain(|_, (start, _)| now - *start < 15 * 60 * 1000);
        }
        true
    }
}

/// Enforce a limit keyed by an arbitrary bucket string.
pub fn enforce_bucket(state: &AppState, bucket: &str, limit: u32, window_ms: i64) -> ApiResult<()> {
    let now = now_ms();
    let allowed = {
        let mut limiter = state
            .rate_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        limiter.check(bucket, limit, window_ms, now)
    };
    if allowed {
        Ok(())
    } else {
        Err(ApiError::rate_limited("请求过于频繁，请稍后再试"))
    }
}

/// Enforce a per-IP limit for a scope; returns `429 RATE_LIMITED` when exceeded.
pub fn enforce(
    state: &AppState,
    scope: &str,
    headers: &HeaderMap,
    limit: u32,
    window_ms: i64,
) -> ApiResult<()> {
    enforce_bucket(
        state,
        &format!("{scope}:{}", ip_key(headers)),
        limit,
        window_ms,
    )
}
