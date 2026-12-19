use apphub_core::scope::Scope;
use apphub_db::models::ProductFilter;
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use super::OpenContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OverviewQuery {
    pub product_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OpenProductMetricsItem {
    pub product_id: String,
    pub slug: String,
    pub name: String,
    pub status: String,
    pub online: i64,
    pub installed: i64,
    pub total_installs: i64,
    pub total_uninstalls: i64,
    pub today_views: i64,
    pub today_likes_delta: i64,
    pub today_downloads: i64,
}

#[derive(Debug, Serialize)]
pub struct OpenMetricsOverview {
    pub generated_at: i64,
    pub items: Vec<OpenProductMetricsItem>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/open/metrics/overview", get(overview))
}

async fn overview(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<OverviewQuery>,
) -> ApiResult<Json<ApiResponse<OpenMetricsOverview>>> {
    context.require(Scope::MetricsRead)?;
    let mut db = state.db.clone();
    let products = if let Some(product_id) = query
        .product_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        vec![repo::products::get_product(&mut db, product_id)
            .await
            .map_err(ApiError::from_db)?
            .ok_or_else(|| ApiError::not_found("产品不存在"))?]
    } else {
        let mut all = Vec::new();
        let mut page = 1;
        loop {
            let filter = ProductFilter {
                page,
                page_size: 100,
                ..Default::default()
            };
            let (items, total) = repo::products::list_admin_products(&mut db, &filter)
                .await
                .map_err(ApiError::from_db)?;
            all.extend(items);
            if all.len() as i64 >= total || page >= 100 {
                break;
            }
            page += 1;
        }
        all
    };

    let now = now_ms();
    let cutoff = now - state.online_window_seconds.max(1) * 1000;
    let day_start = now - now.rem_euclid(86_400_000);
    let mut items = Vec::with_capacity(products.len());
    for product in products {
        let stats = repo::devices::product_live_stats(&mut db, &product.id, cutoff)
            .await
            .map_err(ApiError::from_db)?;
        let (today_views, today_likes_delta, today_downloads) =
            repo::metrics::product_today_totals(&mut db, &product.id, day_start)
                .await
                .map_err(ApiError::from_db)?;
        items.push(OpenProductMetricsItem {
            product_id: product.id,
            slug: product.slug,
            name: product.name,
            status: product.status,
            online: stats.online,
            installed: stats.installed,
            total_installs: stats.total_installs,
            total_uninstalls: stats.total_uninstalls,
            today_views,
            today_likes_delta,
            today_downloads,
        });
    }
    Ok(ok(
        OpenMetricsOverview {
            generated_at: now,
            items,
        },
        Some(request_id.0),
    ))
}
