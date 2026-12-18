//! Admin endpoints (session cookie authentication + CSRF).
//!
//! M0 skeleton: route groups are mounted but business handlers are added in
//! milestone M1 (auth, products, uploads, releases, ads, notices, API keys).

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
