//! Public (anonymous) endpoints.
//!
//! M0 skeleton: `/api/v1/public/home` and `/api/v1/public/products` exist so
//! the embedded frontend and the request pipeline can be verified end-to-end.
//! Full product, search, like and download endpoints are implemented in M2.

use axum::extract::Extension;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use serde_json::Value;

use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/public/home", get(home))
        .route("/api/v1/public/products", get(list_products))
}

#[derive(Debug, Serialize)]
pub struct HomeData {
    pub featured: Vec<Value>,
    pub latest: Vec<Value>,
    pub hot: Vec<Value>,
}

#[derive(Debug, Serialize)]
pub struct ProductListData {
    pub items: Vec<Value>,
}

async fn home(Extension(request_id): Extension<RequestId>) -> Json<ApiResponse<HomeData>> {
    let data = HomeData {
        featured: Vec::new(),
        latest: Vec::new(),
        hot: Vec::new(),
    };
    ok(data, Some(request_id.0))
}

async fn list_products(
    Extension(request_id): Extension<RequestId>,
) -> Json<ApiResponse<ProductListData>> {
    // Query parameters (q, type, sort, page, page_size) are wired in M2.
    ok_paginated(
        ProductListData { items: Vec::new() },
        Some(request_id.0),
        PaginationMeta {
            page: 1,
            page_size: 20,
            total: 0,
            total_pages: 0,
        },
    )
}
