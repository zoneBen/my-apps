//! Admin endpoint group: login is public, everything else requires a session
//! cookie (and CSRF token for unsafe methods).

pub mod auth;
pub mod channels;
pub mod misc;
pub mod products;
pub mod releases;
pub mod uploads;

use axum::middleware::from_fn_with_state;
use axum::Router;
use serde_json::Value;

use crate::auth::{admin_guard, AdminContext};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use apphub_db::models::NewAudit;
use uuid::Uuid;

pub fn router(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .merge(auth::protected_router())
        .merge(uploads::router())
        .merge(products::router())
        .merge(channels::router())
        .merge(releases::router())
        .merge(misc::router())
        .route_layer(from_fn_with_state(state, admin_guard));

    Router::new().merge(auth::public_router()).merge(protected)
}

pub(crate) fn audit_entry(
    context: &AdminContext,
    action: &str,
    resource_type: &str,
    resource_id: Option<String>,
    summary: impl Into<String>,
    detail: Option<Value>,
    now: i64,
) -> NewAudit {
    NewAudit {
        id: Uuid::now_v7().to_string(),
        actor_type: "admin".to_owned(),
        actor_id: Some(context.admin_id.clone()),
        action: action.to_owned(),
        resource_type: resource_type.to_owned(),
        resource_id,
        summary: summary.into(),
        detail_json: detail.map(|value| value.to_string()),
        ip_hash: None,
        created_at: now,
    }
}

pub(crate) fn validate_slug(value: &str, min_len: usize, max_len: usize) -> ApiResult<String> {
    let slug = value.trim();
    let bytes = slug.as_bytes();
    let valid = bytes.len() >= min_len
        && bytes.len() <= max_len
        && bytes
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-');
    if !valid {
        return Err(ApiError::validation_details(
            format!("slug 格式不合法（{min_len}-{max_len} 位小写字母、数字或连字符，且以字母或数字开头）"),
            serde_json::json!({ "field": "slug" }),
        ));
    }
    Ok(slug.to_owned())
}
