//! Client protocol endpoints (AppKey authenticated).
//!
//! M0 skeleton: handlers for device registration, heartbeat, update check,
//! splash ads and security notices are implemented in milestone M3.

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
