//! Admin endpoint group: login is public, everything else requires a session
//! cookie (and CSRF token for unsafe methods).

pub mod ads;
pub mod api_keys;
pub mod auth;
pub mod channels;
pub mod dashboard;
pub mod misc;
pub mod notices;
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
        .merge(ads::router())
        .merge(api_keys::router())
        .merge(notices::router())
        .merge(dashboard::router())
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

/// Validated targeting fields shared by splash ads and security notices.
pub(crate) struct Targeting {
    pub product_id: Option<String>,
    pub platform: Option<String>,
    pub channel_id: Option<String>,
    pub min_version: Option<String>,
    pub max_version: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn validate_targeting(
    db: &mut apphub_db::Database,
    product_id: Option<String>,
    platform: Option<String>,
    channel_id: Option<String>,
    min_version: Option<String>,
    max_version: Option<String>,
    start_at: Option<i64>,
    end_at: Option<i64>,
) -> ApiResult<Targeting> {
    let product_id = clean_optional(product_id);
    if let Some(product_id) = product_id.as_deref() {
        let product = apphub_db::repo::products::get_product(db, product_id)
            .await
            .map_err(ApiError::from_db)?;
        if product.is_none() {
            return Err(ApiError::validation_details(
                "产品不存在",
                serde_json::json!({ "field": "product_id" }),
            ));
        }
    }

    let platform = match clean_optional(platform) {
        Some(value) => Some(
            crate::routes::client::guard::normalize_token(&value, "platform", 32).map_err(
                |err| {
                    ApiError::validation_details(
                        err.message,
                        serde_json::json!({ "field": "platform" }),
                    )
                },
            )?,
        ),
        None => None,
    };

    let channel_id = clean_optional(channel_id);
    if let Some(channel_id) = channel_id.as_deref() {
        let channel = apphub_db::repo::channels::get_channel(db, channel_id)
            .await
            .map_err(ApiError::from_db)?;
        let Some(channel) = channel else {
            return Err(ApiError::validation_details(
                "通道不存在",
                serde_json::json!({ "field": "channel_id" }),
            ));
        };
        let Some(owner_product) = product_id.as_deref() else {
            return Err(ApiError::validation_details(
                "指定通道时必须同时指定产品",
                serde_json::json!({ "field": "channel_id" }),
            ));
        };
        if channel.product_id != owner_product {
            return Err(ApiError::validation_details(
                "通道不属于指定产品",
                serde_json::json!({ "field": "channel_id" }),
            ));
        }
    }

    let parse_version = |value: Option<String>, field: &str| -> ApiResult<Option<String>> {
        match clean_optional(value) {
            Some(raw) => {
                apphub_core::Version::parse(&raw).map_err(|_| {
                    ApiError::validation_details(
                        "版本号必须是合法的 SemVer",
                        serde_json::json!({ "field": field }),
                    )
                })?;
                Ok(Some(raw))
            }
            None => Ok(None),
        }
    };
    let min_version = parse_version(min_version, "min_version")?;
    let max_version = parse_version(max_version, "max_version")?;
    if let (Some(min), Some(max)) = (min_version.as_deref(), max_version.as_deref()) {
        let min = apphub_core::Version::parse(min)
            .map_err(|_| ApiError::validation("min_version 不合法"))?;
        let max = apphub_core::Version::parse(max)
            .map_err(|_| ApiError::validation("max_version 不合法"))?;
        if min > max {
            return Err(ApiError::validation_details(
                "min_version 不能大于 max_version",
                serde_json::json!({ "field": "min_version" }),
            ));
        }
    }

    if let (Some(start), Some(end)) = (start_at, end_at) {
        if start >= end {
            return Err(ApiError::validation_details(
                "结束时间必须晚于开始时间",
                serde_json::json!({ "field": "end_at" }),
            ));
        }
    }

    Ok(Targeting {
        product_id,
        platform,
        channel_id,
        min_version,
        max_version,
        start_at,
        end_at,
    })
}
