//! Public (anonymous) endpoints: home feed, catalog, product details, releases
//! and public file downloads.

use apphub_db::models::{Product, ProductFilter};
use apphub_db::{now_ms, repo, Database};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::admin::products::CategoryDto;
use crate::counters::register_view;
use crate::dto::{public_product_card, public_product_detail, ProductCardDto, ProductDetailDto};
use crate::error::{ApiError, ApiResult};
use crate::files::file_response;
use crate::middleware::RequestId;
use crate::rate_limit::enforce;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/public/home", get(home))
        .route("/api/v1/public/products", get(list_products))
        .route("/api/v1/public/products/{slug}", get(product_detail))
        .route(
            "/api/v1/public/products/{slug}/like",
            post(like_product).delete(unlike_product),
        )
        .route("/api/v1/public/products/{slug}/view", post(view_product))
        .route(
            "/api/v1/public/products/{slug}/releases",
            get(product_releases),
        )
        .route("/api/v1/public/categories", get(list_categories))
        .route("/api/v1/public/files/{id}", get(public_file))
        .route("/robots.txt", get(robots_txt))
        .route("/sitemap.xml", get(sitemap_xml))
}

fn site_base_url(state: &AppState, headers: &HeaderMap) -> String {
    let configured = state.public_base_url.trim_end_matches('/');
    if !configured.is_empty() {
        return configured.to_owned();
    }
    let host = headers
        .get("host")
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("localhost");
    format!("http://{host}")
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

async fn robots_txt(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let base = site_base_url(&state, &headers);
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nSitemap: {}/sitemap.xml\n",
        base
    );
    let mut response = (StatusCode::OK, body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

async fn sitemap_xml(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let base = site_base_url(&state, &headers);
    let mut db = state.db.clone();
    let products = repo::products::list_public_product_sitemap(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for path in ["/", "/products"] {
        xml.push_str(&format!(
            "  <url><loc>{}{}</loc></url>\n",
            xml_escape(&base),
            path
        ));
    }
    for (slug, updated_at) in products {
        let loc = format!("{}/products/{}", base, slug);
        let escaped_loc = xml_escape(&loc);
        match updated_at {
            Some(ms) => xml.push_str(&format!(
                "  <url><loc>{escaped_loc}</loc><lastmod>{ms}</lastmod></url>\n"
            )),
            None => xml.push_str(&format!("  <url><loc>{escaped_loc}</loc></url>\n")),
        }
    }
    xml.push_str("</urlset>\n");
    let mut response = (StatusCode::OK, xml).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    Ok(response)
}

#[derive(Debug, Deserialize)]
pub struct HomeQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct HomeData {
    pub featured: Vec<ProductCardDto>,
    pub latest: Vec<ProductCardDto>,
    pub hot: Vec<ProductCardDto>,
}

async fn home(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<HomeQuery>,
) -> ApiResult<Json<ApiResponse<HomeData>>> {
    let limit = query.limit.unwrap_or(8).clamp(1, 20);
    let mut db = state.db.clone();
    let products = repo::products::home_products(&mut db, limit)
        .await
        .map_err(ApiError::from_db)?;

    let mut featured = Vec::with_capacity(products.featured.len());
    for product in &products.featured {
        featured.push(public_product_card(&mut db, product).await?);
    }
    let mut latest = Vec::with_capacity(products.latest.len());
    for product in &products.latest {
        latest.push(public_product_card(&mut db, product).await?);
    }
    let mut hot = Vec::with_capacity(products.hot.len());
    for product in &products.hot {
        hot.push(public_product_card(&mut db, product).await?);
    }

    Ok(ok(
        HomeData {
            featured,
            latest,
            hot,
        },
        Some(request_id.0),
    ))
}

#[derive(Debug, Deserialize)]
pub struct PublicProductListQuery {
    pub q: Option<String>,
    #[serde(rename = "type")]
    pub product_type: Option<String>,
    pub category: Option<String>,
    pub tag: Option<String>,
    pub featured: Option<bool>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProductListData {
    pub items: Vec<ProductCardDto>,
}

async fn list_products(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<PublicProductListQuery>,
) -> ApiResult<Json<ApiResponse<ProductListData>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let mut db = state.db.clone();

    let mut category_id = query.category.clone();
    if let Some(slug) = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let category = repo::categories::get_category_by_slug(&mut db, slug)
            .await
            .map_err(ApiError::from_db)?;
        match category {
            Some(category) => category_id = Some(category.id),
            None => {
                return Ok(ok_paginated(
                    ProductListData { items: Vec::new() },
                    Some(request_id.0),
                    PaginationMeta {
                        page: page as u32,
                        page_size: page_size as u32,
                        total: 0,
                        total_pages: 0,
                    },
                ));
            }
        }
    }

    let filter = ProductFilter {
        q: query.q,
        status: Some("published".to_owned()),
        product_type: query.product_type,
        featured: query.featured,
        category_id,
        tag: query.tag,
        sort: query.sort,
        page,
        page_size,
    };
    let (products, total) = repo::products::list_public_products(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let mut items = Vec::with_capacity(products.len());
    for product in &products {
        items.push(public_product_card(&mut db, product).await?);
    }
    Ok(ok_paginated(
        ProductListData { items },
        Some(request_id.0),
        PaginationMeta {
            page: page as u32,
            page_size: page_size as u32,
            total: total.max(0) as u64,
            total_pages: repo::total_pages(total, page_size) as u32,
        },
    ))
}

async fn published_product_by_key(db: &mut Database, key: &str) -> ApiResult<Product> {
    let by_slug = repo::products::get_product_by_slug(db, key)
        .await
        .map_err(ApiError::from_db)?;
    let product = match by_slug {
        Some(product) => Some(product),
        None => repo::products::get_product(db, key)
            .await
            .map_err(ApiError::from_db)?,
    };
    product
        .filter(|product| product.status == "published")
        .ok_or_else(|| ApiError::not_found("产品不存在或未发布"))
}

fn valid_visitor_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (16..=64).contains(&bytes.len())
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_hexdigit() || *byte == b'-')
}

fn optional_visitor_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-visitor-id")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| valid_visitor_id(value))
        .map(str::to_owned)
}

fn validate_visitor_id(headers: &HeaderMap) -> ApiResult<String> {
    optional_visitor_id(headers).ok_or_else(|| {
        ApiError::validation_details(
            "缺少或非法的 X-Visitor-Id 请求头",
            json!({ "field": "visitor_id" }),
        )
    })
}

async fn product_detail(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiResponse<ProductDetailDto>>> {
    let mut db = state.db.clone();
    let product = published_product_by_key(&mut db, &slug).await?;
    let liked = match optional_visitor_id(&headers) {
        Some(visitor) => repo::likes::has_liked(&mut db, &product.id, &visitor)
            .await
            .map_err(ApiError::from_db)?,
        None => false,
    };
    let detail = public_product_detail(&mut db, &product, liked).await?;
    Ok(ok(detail, Some(request_id.0)))
}

#[derive(Debug, Serialize)]
pub struct LikeData {
    pub liked: bool,
    pub like_count: i64,
}

#[derive(Debug, Serialize)]
pub struct ViewData {
    pub counted: bool,
}

async fn like_product(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiResponse<LikeData>>> {
    let visitor_id = validate_visitor_id(&headers)?;
    enforce(&state, "public_like", &headers, 10, 60_000)?;
    let mut db = state.db.clone();
    let product = published_product_by_key(&mut db, &slug).await?;
    let now = now_ms();
    let like_id = Uuid::now_v7().to_string();
    let ip_hash = crate::auth::optional_ip_key(&headers);
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let (_inserted, like_count) =
        repo::likes::like_product(&mut tx, &like_id, &product.id, &visitor_id, ip_hash, now)
            .await
            .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(
        LikeData {
            liked: true,
            like_count,
        },
        Some(request_id.0),
    ))
}

async fn unlike_product(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiResponse<LikeData>>> {
    let visitor_id = validate_visitor_id(&headers)?;
    enforce(&state, "public_like", &headers, 10, 60_000)?;
    let mut db = state.db.clone();
    let product = published_product_by_key(&mut db, &slug).await?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let (_removed, like_count) =
        repo::likes::unlike_product(&mut tx, &product.id, &visitor_id, now)
            .await
            .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(
        LikeData {
            liked: false,
            like_count,
        },
        Some(request_id.0),
    ))
}

async fn view_product(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<ApiResponse<ViewData>>> {
    let visitor_id = validate_visitor_id(&headers)?;
    enforce(&state, "public_view", &headers, 60, 60_000)?;
    let mut db = state.db.clone();
    let product = published_product_by_key(&mut db, &slug).await?;
    let counted = register_view(&state, &product.id, &visitor_id, now_ms());
    Ok(ok(ViewData { counted }, Some(request_id.0)))
}

#[derive(Debug, Deserialize)]
pub struct ReleaseListQuery {
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub channel: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PublicArtifactDto {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub download_count: i64,
    pub is_external: bool,
    pub download_url: String,
}

#[derive(Debug, Serialize)]
pub struct PublicReleaseDto {
    pub id: String,
    pub channel: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub title: String,
    pub notes_md: String,
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: i64,
    pub published_at: Option<i64>,
    pub artifacts: Vec<PublicArtifactDto>,
}

#[derive(Debug, Serialize)]
pub struct PublicReleaseListData {
    pub items: Vec<PublicReleaseDto>,
}

async fn product_releases(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(slug): Path<String>,
    Query(query): Query<ReleaseListQuery>,
) -> ApiResult<Json<ApiResponse<PublicReleaseListData>>> {
    let mut db = state.db.clone();
    let product = published_product_by_key(&mut db, &slug).await?;

    let releases = repo::releases::list_published_releases(
        &mut db,
        &product.id,
        query.platform.as_deref(),
        query.arch.as_deref(),
        query.channel.as_deref(),
    )
    .await
    .map_err(ApiError::from_db)?;

    let mut items = Vec::with_capacity(releases.len());
    for release in releases {
        let artifacts = repo::releases::list_artifacts(&mut db, &release.id)
            .await
            .map_err(ApiError::from_db)?;
        let channel = repo::channels::get_channel(&mut db, &release.channel_id)
            .await
            .map_err(ApiError::from_db)?
            .map(|channel| channel.slug)
            .unwrap_or_default();
        items.push(PublicReleaseDto {
            id: release.id,
            channel,
            version: release.version,
            platform: release.platform,
            arch: release.arch,
            title: release.title,
            notes_md: release.notes_md,
            mandatory: release.mandatory,
            min_supported_version: release.min_supported_version,
            rollout_percent: release.rollout_percent,
            published_at: release.published_at,
            artifacts: artifacts
                .into_iter()
                .map(|artifact| {
                    let (download_url, is_external) = match artifact.external_url.as_deref() {
                        Some(url) => (url.to_owned(), true),
                        None => (
                            format!(
                                "/api/v1/public/files/{}?download=1",
                                artifact.file_id.as_deref().unwrap_or_default()
                            ),
                            false,
                        ),
                    };
                    PublicArtifactDto {
                        download_url,
                        is_external,
                        id: artifact.id,
                        name: artifact.name,
                        kind: artifact.kind,
                        size_bytes: artifact.size_bytes,
                        sha256: artifact.sha256,
                        signature: artifact.signature,
                        download_count: artifact.download_count,
                    }
                })
                .collect(),
        });
    }
    Ok(ok(PublicReleaseListData { items }, Some(request_id.0)))
}

#[derive(Debug, Serialize)]
pub struct CategoryListData {
    pub items: Vec<CategoryDto>,
}

async fn list_categories(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<CategoryListData>>> {
    let mut db = state.db.clone();
    let categories = repo::categories::list_categories(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(
        CategoryListData {
            items: categories.into_iter().map(CategoryDto::from).collect(),
        },
        Some(request_id.0),
    ))
}

#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub download: Option<String>,
}

async fn public_file(
    State(state): State<AppState>,
    Path(file_id): Path<String>,
    Query(query): Query<FileQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    enforce(&state, "public_file", &headers, 600, 60_000)?;
    let mut db = state.db.clone();
    let file = repo::files::get_file(&mut db, &file_id)
        .await
        .map_err(ApiError::from_db)?
        .filter(|file| file.visibility == "public")
        .ok_or_else(|| ApiError::not_found("文件不存在"))?;

    let force_download = query.download.as_deref() == Some("1");
    if force_download {
        if let Err(err) = repo::files::increment_download_counts(&mut db, &file_id, now_ms()).await
        {
            tracing::warn!(error = %err, file_id = %file_id, "failed to increment download count");
        }
    }
    let range = headers
        .get(axum::http::header::RANGE)
        .and_then(|value| value.to_str().ok());
    file_response(&state, &file, range, force_download).await
}
