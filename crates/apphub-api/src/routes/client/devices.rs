use apphub_core::Version;
use apphub_db::models::{NewDevice, NewDeviceEvent};
use apphub_db::{now_ms, repo, DbAccess};
use axum::extract::{Extension, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::guard::{normalize_optional, required_device_id, ClientContext};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DeviceReportBody {
    pub app_version: String,
    pub channel: Option<String>,
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub os_version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegisterData {
    pub device_id: String,
    pub product_id: String,
    pub channel: String,
    pub server_time: i64,
    pub heartbeat_interval_sec: i64,
}

#[derive(Debug, Serialize)]
pub struct HeartbeatData {
    pub server_time: i64,
    pub next_heartbeat_seconds: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/client/devices/register", post(register))
        .route("/api/v1/client/devices/uninstall", post(uninstall))
        .route("/api/v1/client/heartbeat", post(heartbeat))
}

/// Resolve a device channel: requested slug if found, otherwise the existing
/// channel or the product's default channel.
pub(crate) async fn resolve_device_channel<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    requested_slug: Option<&str>,
    existing_channel_id: Option<&str>,
) -> ApiResult<(String, String)> {
    let channels = repo::channels::list_channels(exec, product_id)
        .await
        .map_err(ApiError::from_db)?;
    let requested = requested_slug
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let chosen = if let Some(slug) = requested {
        channels
            .iter()
            .find(|channel| channel.slug.eq_ignore_ascii_case(slug))
            .or_else(|| channels.iter().find(|channel| channel.is_default))
            .or_else(|| channels.first())
    } else if let Some(existing) = existing_channel_id {
        channels
            .iter()
            .find(|channel| channel.id == existing)
            .or_else(|| channels.iter().find(|channel| channel.is_default))
            .or_else(|| channels.first())
    } else {
        channels
            .iter()
            .find(|channel| channel.is_default)
            .or_else(|| channels.first())
    };
    chosen
        .map(|channel| (channel.id.clone(), channel.slug.clone()))
        .ok_or_else(|| ApiError::validation("产品尚未配置升级通道"))
}

struct ReportOutcome {
    channel_slug: String,
    now: i64,
}

async fn process_report(
    state: &AppState,
    context: &ClientContext,
    headers: &HeaderMap,
    body: DeviceReportBody,
    require_platform_in_body: bool,
) -> ApiResult<ReportOutcome> {
    let device_id = required_device_id(headers)?;
    let app_version = body.app_version.trim().to_owned();
    Version::parse(&app_version).map_err(|_| {
        ApiError::validation_details(
            "app_version 必须是合法的 SemVer 版本号",
            json!({ "field": "app_version" }),
        )
    })?;

    let platform_in = normalize_optional(body.platform.as_deref(), "platform", 32)?;
    let arch_in = normalize_optional(body.arch.as_deref(), "arch", 32)?;
    if require_platform_in_body && (platform_in.is_none() || arch_in.is_none()) {
        let field = if platform_in.is_none() {
            "platform"
        } else {
            "arch"
        };
        return Err(ApiError::validation_details(
            "platform 与 arch 为必填项",
            json!({ "field": field }),
        ));
    }

    let now = now_ms();
    let mut db = state.db.clone();
    let existing = repo::devices::get_device_by_device_id(&mut db, &context.product_id, &device_id)
        .await
        .map_err(ApiError::from_db)?;

    let platform = platform_in
        .or_else(|| existing.as_ref().map(|device| device.platform.clone()))
        .ok_or_else(|| {
            ApiError::validation_details("platform 为必填项", json!({ "field": "platform" }))
        })?;
    let arch = arch_in
        .or_else(|| existing.as_ref().map(|device| device.arch.clone()))
        .ok_or_else(|| ApiError::validation_details("arch 为必填项", json!({ "field": "arch" })))?;
    let os_version = body
        .os_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(100).collect::<String>())
        .or_else(|| {
            existing
                .as_ref()
                .and_then(|device| device.os_version.clone())
        });
    let requested_channel = body
        .channel
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let (channel_id, channel_slug) = resolve_device_channel(
        &mut db,
        &context.product_id,
        requested_channel,
        existing
            .as_ref()
            .and_then(|device| device.channel_id.as_deref()),
    )
    .await?;

    let hour_bucket = repo::metrics::hour_bucket(now);
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;

    match existing {
        None => {
            repo::devices::insert_device(
                &mut tx,
                &NewDevice {
                    id: Uuid::now_v7().to_string(),
                    product_id: context.product_id.clone(),
                    device_id: device_id.clone(),
                    platform,
                    arch,
                    os_version,
                    channel_id: Some(channel_id),
                    current_version: Some(app_version.clone()),
                    now,
                },
            )
            .await
            .map_err(ApiError::from_db)?;
            repo::devices::insert_device_event(
                &mut tx,
                &NewDeviceEvent {
                    id: Uuid::now_v7().to_string(),
                    product_id: context.product_id.clone(),
                    device_id: device_id.clone(),
                    event_type: "install".to_owned(),
                    from_version: None,
                    to_version: Some(app_version),
                    occurred_at: now,
                },
            )
            .await
            .map_err(ApiError::from_db)?;
            repo::metrics::increment_hourly_new_installs(
                &mut tx,
                &context.product_id,
                hour_bucket,
                1,
            )
            .await
            .map_err(ApiError::from_db)?;
        }
        Some(existing) => {
            let update = repo::devices::DeviceUpdate {
                id: &existing.id,
                platform: &platform,
                arch: &arch,
                os_version,
                channel_id: Some(channel_id),
                current_version: Some(app_version.clone()),
                now,
            };
            if existing.uninstalled_at.is_some() {
                repo::devices::reinstall_device(&mut tx, &update)
                    .await
                    .map_err(ApiError::from_db)?;
                repo::devices::insert_device_event(
                    &mut tx,
                    &NewDeviceEvent {
                        id: Uuid::now_v7().to_string(),
                        product_id: context.product_id.clone(),
                        device_id: device_id.clone(),
                        event_type: "install".to_owned(),
                        from_version: None,
                        to_version: Some(app_version),
                        occurred_at: now,
                    },
                )
                .await
                .map_err(ApiError::from_db)?;
                repo::metrics::increment_hourly_new_installs(
                    &mut tx,
                    &context.product_id,
                    hour_bucket,
                    1,
                )
                .await
                .map_err(ApiError::from_db)?;
            } else {
                if existing.current_version.as_deref() != Some(app_version.as_str()) {
                    repo::devices::insert_device_event(
                        &mut tx,
                        &NewDeviceEvent {
                            id: Uuid::now_v7().to_string(),
                            product_id: context.product_id.clone(),
                            device_id: device_id.clone(),
                            event_type: "upgrade".to_owned(),
                            from_version: existing.current_version.clone(),
                            to_version: Some(app_version.clone()),
                            occurred_at: now,
                        },
                    )
                    .await
                    .map_err(ApiError::from_db)?;
                }
                repo::devices::update_device_active(&mut tx, &update)
                    .await
                    .map_err(ApiError::from_db)?;
            }
        }
    }

    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ReportOutcome { channel_slug, now })
}

fn heartbeat_interval(state: &AppState) -> i64 {
    state.heartbeat_interval_seconds.clamp(
        state.min_heartbeat_interval_seconds,
        state.max_heartbeat_interval_seconds,
    )
}

async fn register(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<DeviceReportBody>,
) -> ApiResult<Json<ApiResponse<RegisterData>>> {
    let device_id = required_device_id(&headers)?;
    let outcome = process_report(&state, &context, &headers, body, true).await?;
    Ok(ok(
        RegisterData {
            device_id,
            product_id: context.product_id,
            channel: outcome.channel_slug,
            server_time: outcome.now,
            heartbeat_interval_sec: heartbeat_interval(&state),
        },
        Some(request_id.0),
    ))
}

async fn heartbeat(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<DeviceReportBody>,
) -> ApiResult<Json<ApiResponse<HeartbeatData>>> {
    let outcome = process_report(&state, &context, &headers, body, false).await?;
    Ok(ok(
        HeartbeatData {
            server_time: outcome.now,
            next_heartbeat_seconds: heartbeat_interval(&state),
        },
        Some(request_id.0),
    ))
}

async fn uninstall(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let device_id = required_device_id(&headers)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let device = repo::devices::get_device_by_device_id(&mut db, &context.product_id, &device_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("设备不存在"))?;
    if device.uninstalled_at.is_some() {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let updated = repo::devices::mark_device_uninstalled(&mut tx, &device.id, now)
        .await
        .map_err(ApiError::from_db)?;
    if updated > 0 {
        repo::devices::insert_device_event(
            &mut tx,
            &NewDeviceEvent {
                id: Uuid::now_v7().to_string(),
                product_id: context.product_id.clone(),
                device_id,
                event_type: "uninstall".to_owned(),
                from_version: device.current_version.clone(),
                to_version: None,
                occurred_at: now,
            },
        )
        .await
        .map_err(ApiError::from_db)?;
        repo::metrics::increment_hourly_uninstalls(
            &mut tx,
            &context.product_id,
            repo::metrics::hour_bucket(now),
            1,
        )
        .await
        .map_err(ApiError::from_db)?;
    }
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
