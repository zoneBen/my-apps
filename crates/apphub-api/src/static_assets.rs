//! Embedded Vue SPA and fallback handling.
//!
//! The frontend build output (`web/dist`) is compiled into the binary at build
//! time. Unknown `/api/*` paths return a JSON 404; other unknown paths without
//! a file extension fall back to `index.html` for client-side routing.

use axum::body::Body;
use axum::extract::Extension;
use axum::http::header::{HeaderValue, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

use crate::middleware::RequestId;
use crate::response::api_error;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct Assets;

fn asset_response(path: &str) -> Option<Response> {
    let asset = Assets::get(path)?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache_control = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };

    let mut response = Response::new(Body::from(asset.data.into_owned()));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
        headers.insert(CONTENT_TYPE, value);
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    Some(response)
}

pub async fn handler(Extension(request_id): Extension<RequestId>, uri: Uri) -> Response {
    let raw_path = uri.path();

    if raw_path == "/api" || raw_path.starts_with("/api/") {
        return api_error(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            "API route not found",
            Some(request_id.0),
        );
    }

    let path = raw_path.trim_start_matches('/');
    if path.is_empty() {
        return asset_response("index.html").unwrap_or_else(not_found_html);
    }

    if let Some(response) = asset_response(path) {
        return response;
    }

    // SPA history-mode fallback: paths without a file extension are routes.
    let last_segment = path.rsplit('/').next().unwrap_or(path);
    if !last_segment.contains('.') {
        if let Some(response) = asset_response("index.html") {
            return response;
        }
    }

    not_found_html()
}

fn not_found_html() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}
