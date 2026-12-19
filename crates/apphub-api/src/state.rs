use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use apphub_db::Database;
use apphub_storage::LocalStorage;

use crate::auth::LoginLimiter;
use crate::counters::ViewTracker;
use crate::rate_limit::RateLimiter;

/// Shared application state for all route handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub storage: LocalStorage,
    pub version: &'static str,
    pub max_body_bytes: usize,
    pub cookie_secure: bool,
    pub session_ttl_hours: i64,
    pub session_idle_hours: i64,
    pub upload_chunk_size_bytes: i64,
    pub upload_max_size_bytes: i64,
    pub upload_session_ttl_hours: i64,
    pub upload_multipart_max_bytes: i64,
    pub public_base_url: String,
    pub online_window_seconds: i64,
    pub heartbeat_interval_seconds: i64,
    pub min_heartbeat_interval_seconds: i64,
    pub max_heartbeat_interval_seconds: i64,
    pub login_limiter: Arc<Mutex<LoginLimiter>>,
    pub rate_limiter: Arc<Mutex<RateLimiter>>,
    pub view_tracker: Arc<Mutex<ViewTracker>>,
    pub nonce_cache: Arc<Mutex<HashMap<String, i64>>>,
}

impl AppState {
    /// Build state with documented defaults for fields not derived from config.
    pub fn with_defaults(
        db: Database,
        storage: LocalStorage,
        version: &'static str,
        max_body_bytes: usize,
    ) -> Self {
        Self {
            db,
            storage,
            version,
            max_body_bytes,
            cookie_secure: true,
            session_ttl_hours: 168,
            session_idle_hours: 12,
            upload_chunk_size_bytes: 8 * 1024 * 1024,
            upload_max_size_bytes: 4 * 1024 * 1024 * 1024,
            upload_session_ttl_hours: 24,
            upload_multipart_max_bytes: 256 * 1024 * 1024,
            public_base_url: String::new(),
            online_window_seconds: 300,
            heartbeat_interval_seconds: 60,
            min_heartbeat_interval_seconds: 30,
            max_heartbeat_interval_seconds: 3600,
            login_limiter: Arc::new(Mutex::new(LoginLimiter::default())),
            rate_limiter: Arc::new(Mutex::new(RateLimiter::default())),
            view_tracker: Arc::new(Mutex::new(ViewTracker::default())),
            nonce_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}
