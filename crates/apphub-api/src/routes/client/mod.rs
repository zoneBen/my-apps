//! Client protocol endpoints guarded by AppKey (and optional HMAC signatures).

pub mod ads;
pub mod devices;
pub mod guard;
pub mod notices;
pub mod updates;

use apphub_core::Version;
use axum::middleware::from_fn_with_state;
use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(devices::router())
        .merge(updates::router())
        .merge(ads::router())
        .merge(notices::router())
        .route_layer(from_fn_with_state(state, guard::client_guard))
}

/// Absolute public file URL when `public_base_url` is configured, otherwise relative.
pub fn public_file_url(state: &AppState, file_id: &str) -> String {
    let base = state.public_base_url.trim_end_matches('/');
    if base.is_empty() {
        format!("/api/v1/public/files/{file_id}")
    } else {
        format!("{base}/api/v1/public/files/{file_id}")
    }
}

/// `true` when the request version is inside `[min_version, max_version]`.
/// Ads/notices declaring a version range require a valid request version.
pub fn version_in_range(
    min_version: Option<&str>,
    max_version: Option<&str>,
    request_version: Option<&Version>,
) -> bool {
    if min_version.is_none() && max_version.is_none() {
        return true;
    }
    let Some(version) = request_version else {
        return false;
    };
    if let Some(min) = min_version {
        match Version::parse(min) {
            Ok(min) if version >= &min => {}
            _ => return false,
        }
    }
    if let Some(max) = max_version {
        match Version::parse(max) {
            Ok(max) if version <= &max => {}
            _ => return false,
        }
    }
    true
}

/// Parse a version header/query value; invalid values are treated as absent.
pub fn parse_version_header(value: Option<&str>) -> Option<Version> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| Version::parse(value).ok())
}
