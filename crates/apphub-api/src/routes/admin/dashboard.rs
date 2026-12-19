use apphub_db::models::{
    DashboardOverview, Device, DeviceEvent, DeviceListFilter, MetricPoint, ProductFilter,
};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct LiveProductItem {
    pub product_id: String,
    pub slug: String,
    pub name: String,
    pub status: String,
    pub online: i64,
    pub installed: i64,
    pub total_installs: i64,
    pub total_uninstalls: i64,
}

#[derive(Debug, Serialize)]
pub struct DashboardLiveData {
    pub generated_at: i64,
    pub items: Vec<LiveProductItem>,
}

#[derive(Debug, Serialize)]
pub struct ProductLiveStatsData {
    pub product_id: String,
    pub generated_at: i64,
    pub online: i64,
    pub installed: i64,
    pub total_installs: i64,
    pub total_uninstalls: i64,
}

#[derive(Debug, Serialize)]
pub struct ProductMetricsData {
    pub product_id: String,
    pub interval: String,
    pub from: i64,
    pub to: i64,
    pub items: Vec<MetricPoint>,
}

#[derive(Debug, Serialize)]
pub struct DeviceItemDto {
    #[serde(flatten)]
    pub device: Device,
    pub online: bool,
    pub state: &'static str,
}

#[derive(Debug, Serialize)]
pub struct DeviceListData {
    pub items: Vec<DeviceItemDto>,
}

#[derive(Debug, Serialize)]
pub struct EventListData {
    pub items: Vec<DeviceEvent>,
}

#[derive(Debug, Deserialize)]
pub struct MetricsQuery {
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub interval: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeviceQuery {
    pub online: Option<bool>,
    pub version: Option<String>,
    pub channel_id: Option<String>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PageQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/dashboard", get(overview))
        .route("/api/v1/admin/dashboard/live", get(dashboard_live))
        .route(
            "/api/v1/admin/products/{id}/stats/live",
            get(product_stats_live),
        )
        .route("/api/v1/admin/products/{id}/metrics", get(product_metrics))
        .route("/api/v1/admin/products/{id}/devices", get(product_devices))
        .route("/api/v1/admin/products/{id}/events", get(product_events))
}

async fn overview(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<DashboardOverview>>> {
    let now = now_ms();
    let cutoff = now - state.online_window_seconds.max(1) * 1000;
    let day_start = now - now.rem_euclid(86_400_000);
    let mut db = state.db.clone();
    let overview = repo::devices::global_overview(&mut db, cutoff, day_start)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(overview, Some(request_id.0)))
}

async fn dashboard_live(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<DashboardLiveData>>> {
    let now = now_ms();
    let cutoff = now - state.online_window_seconds.max(1) * 1000;
    let mut db = state.db.clone();
    let filter = ProductFilter {
        page: 1,
        page_size: 100,
        ..Default::default()
    };
    let (products, _) = repo::products::list_admin_products(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;

    let mut items = Vec::with_capacity(products.len());
    for product in products {
        let stats = repo::devices::product_live_stats(&mut db, &product.id, cutoff)
            .await
            .map_err(ApiError::from_db)?;
        items.push(LiveProductItem {
            product_id: product.id,
            slug: product.slug,
            name: product.name,
            status: product.status,
            online: stats.online,
            installed: stats.installed,
            total_installs: stats.total_installs,
            total_uninstalls: stats.total_uninstalls,
        });
    }
    Ok(ok(
        DashboardLiveData {
            generated_at: now,
            items,
        },
        Some(request_id.0),
    ))
}

async fn product_stats_live(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ProductLiveStatsData>>> {
    let now = now_ms();
    let cutoff = now - state.online_window_seconds.max(1) * 1000;
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(
        ProductLiveStatsData {
            product_id,
            generated_at: now,
            online: stats.online,
            installed: stats.installed,
            total_installs: stats.total_installs,
            total_uninstalls: stats.total_uninstalls,
        },
        Some(request_id.0),
    ))
}

async fn product_metrics(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Query(query): Query<MetricsQuery>,
) -> ApiResult<Json<ApiResponse<ProductMetricsData>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }

    let now = now_ms();
    let to = query.to.unwrap_or(now);
    let from = query.from.unwrap_or(to - 7 * 86_400_000);
    if from > to {
        return Err(ApiError::validation_details(
            "from 不能大于 to",
            serde_json::json!({ "field": "from" }),
        ));
    }
    let interval = query
        .interval
        .unwrap_or_else(|| "hour".to_owned())
        .trim()
        .to_ascii_lowercase();
    let items = match interval.as_str() {
        "hour" => repo::metrics::list_hourly_points(&mut db, &product_id, from, to)
            .await
            .map_err(ApiError::from_db)?,
        "day" => repo::metrics::list_daily_points(&mut db, &product_id, from, to)
            .await
            .map_err(ApiError::from_db)?,
        _ => {
            return Err(ApiError::validation_details(
                "interval 只能是 hour 或 day",
                serde_json::json!({ "field": "interval" }),
            ));
        }
    };
    Ok(ok(
        ProductMetricsData {
            product_id,
            interval,
            from,
            to,
            items,
        },
        Some(request_id.0),
    ))
}

async fn product_devices(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Query(query): Query<DeviceQuery>,
) -> ApiResult<Json<ApiResponse<DeviceListData>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let now = now_ms();
    let window_ms = state.online_window_seconds.max(1) * 1000;
    let filter = DeviceListFilter {
        product_id: product_id.clone(),
        online: query.online,
        version: query.version,
        channel_id: query.channel_id,
        q: query.q,
        page,
        page_size,
        now,
        online_window_ms: window_ms,
    };
    let (devices, total) = repo::devices::list_devices(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let cutoff = now - window_ms;
    let items = devices
        .into_iter()
        .map(|device| {
            let online = device.uninstalled_at.is_none() && device.last_seen_at >= cutoff;
            let state = if device.uninstalled_at.is_some() {
                "uninstalled"
            } else if online {
                "online"
            } else {
                "offline"
            };
            DeviceItemDto {
                device,
                online,
                state,
            }
        })
        .collect();
    Ok(ok_paginated(
        DeviceListData { items },
        Some(request_id.0),
        PaginationMeta {
            page: page as u32,
            page_size: page_size as u32,
            total: total.max(0) as u64,
            total_pages: repo::total_pages(total, page_size) as u32,
        },
    ))
}

async fn product_events(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<ApiResponse<EventListData>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (events, total) = repo::devices::list_device_events(&mut db, &product_id, page, page_size)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok_paginated(
        EventListData { items: events },
        Some(request_id.0),
        PaginationMeta {
            page: page as u32,
            page_size: page_size as u32,
            total: total.max(0) as u64,
            total_pages: repo::total_pages(total, page_size) as u32,
        },
    ))
}
