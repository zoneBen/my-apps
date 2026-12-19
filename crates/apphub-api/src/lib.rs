#![recursion_limit = "512"]

//! HTTP layer: Axum router, middleware, response envelope and embedded SPA.

pub mod auth;
pub mod counters;
pub mod dto;
pub mod error;
pub mod files;
pub mod media;
pub mod middleware;
pub mod rate_limit;
pub mod response;
pub mod routes;
pub mod state;
pub mod static_assets;

pub use state::AppState;

use axum::extract::DefaultBodyLimit;
use axum::middleware as axum_middleware;
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;

/// Build the complete application router.
pub fn build_router(state: AppState) -> Router {
    let max_body_bytes = state.max_body_bytes;

    Router::new()
        .merge(routes::router(state.clone()))
        .fallback(static_assets::handler)
        .layer(axum_middleware::from_fn(middleware::request_id))
        .layer(axum_middleware::from_fn(middleware::security_headers))
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .layer(DefaultBodyLimit::max(max_body_bytes))
        .with_state(state)
}
