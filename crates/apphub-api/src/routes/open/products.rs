use apphub_core::crypto::{random_base62, random_base64url};
use apphub_core::scope::Scope;
use apphub_db::models::{NewChannel, NewProduct, ProductFilter, UpdateProductRow};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{open_audit_entry, OpenContext};
use crate::dto::{admin_product_detail, AdminProductDto, AdminProductListItemDto};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::routes::admin::channels::{validate_channel_fields, ChannelDto};
use crate::routes::admin::products::{
    ensure_category_exists, normalize_tags, validate_common_files, validate_media, validate_name,
    validate_product_type, MediaInput,
};
use crate::routes::admin::validate_slug;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OpenProductListQuery {
    pub q: Option<String>,
    pub slug: Option<String>,
    #[serde(rename = "type")]
    pub product_type: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProductListData {
    pub items: Vec<AdminProductListItemDto>,
}

#[derive(Debug, Deserialize)]
pub struct OpenCreateProductBody {
    pub slug: String,
    pub name: String,
    #[serde(rename = "type")]
    pub product_type: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description_md: String,
    pub category_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    #[serde(default)]
    pub media: Vec<MediaInput>,
}

#[derive(Debug, Deserialize)]
pub struct OpenUpdateProductBody {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub product_type: Option<String>,
    pub summary: Option<String>,
    pub description_md: Option<String>,
    pub category_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub media: Option<Vec<MediaInput>>,
}

#[derive(Debug, Deserialize)]
pub struct OpenCreateChannelBody {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub is_default: Option<bool>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ChannelListData {
    pub items: Vec<ChannelDto>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/open/products",
            get(list_products).post(create_product),
        )
        .route(
            "/api/v1/open/products/{id}",
            get(get_product).put(update_product),
        )
        .route(
            "/api/v1/open/products/{id}/channels",
            get(list_channels).post(create_channel),
        )
        .route(
            "/api/v1/open/products/{id}/publish",
            axum::routing::post(publish_product),
        )
}

async fn list_products(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<OpenProductListQuery>,
) -> ApiResult<Json<ApiResponse<ProductListData>>> {
    context.require(Scope::ProductsRead)?;
    let mut db = state.db.clone();
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    if let Some(slug) = query
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let product = repo::products::get_product_by_slug(&mut db, slug)
            .await
            .map_err(ApiError::from_db)?;
        let items: Vec<AdminProductListItemDto> =
            product.iter().map(AdminProductListItemDto::from).collect();
        let total = items.len() as i64;
        return Ok(ok_paginated(
            ProductListData { items },
            Some(request_id.0),
            PaginationMeta {
                page: 1,
                page_size: page_size as u32,
                total: total as u64,
                total_pages: if total > 0 { 1 } else { 0 },
            },
        ));
    }

    let filter = ProductFilter {
        q: query.q,
        status: query.status,
        product_type: query.product_type,
        sort: None,
        page,
        page_size,
        ..Default::default()
    };
    let (products, total) = repo::products::list_admin_products(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let items = products.iter().map(AdminProductListItemDto::from).collect();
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

async fn create_product(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<OpenCreateProductBody>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    context.require(Scope::ProductsWrite)?;
    let slug = validate_slug(&body.slug, 2, 63)?;
    let name = validate_name(&body.name, 120, "name")?;
    let product_type = validate_product_type(&body.product_type)?;
    let summary = body.summary.trim().to_owned();
    if summary.chars().count() > 300 {
        return Err(ApiError::validation_details(
            "summary 不能超过 300 个字符",
            json!({ "field": "summary" }),
        ));
    }
    let tags = normalize_tags(&body.tags)?;
    let now = now_ms();
    let product_id = Uuid::now_v7().to_string();

    let mut db = state.db.clone();
    if let Some(existing) = repo::products::get_product_by_slug(&mut db, &slug)
        .await
        .map_err(ApiError::from_db)?
    {
        return Err(ApiError {
            details: Some(json!({ "existing_product_id": existing.id })),
            ..ApiError::conflict("产品 slug 已存在")
        });
    }
    ensure_category_exists(&mut db, body.category_id.as_deref()).await?;
    validate_common_files(
        &mut db,
        body.cover_file_id.as_deref(),
        body.video_file_id.as_deref(),
        body.video_poster_file_id.as_deref(),
    )
    .await?;
    let media = validate_media(&mut db, &product_id, &body.media, now).await?;

    let app_key = format!(
        "ak_{}",
        random_base62(20).map_err(|_| ApiError::internal("生成 AppKey 失败"))?
    );
    let app_secret = format!(
        "as_{}",
        random_base64url(32).map_err(|_| ApiError::internal("生成 AppSecret 失败"))?
    );

    let new_product = NewProduct {
        id: product_id.clone(),
        slug: slug.clone(),
        name: name.clone(),
        summary,
        description_md: body.description_md,
        product_type: product_type.clone(),
        category_id: body.category_id,
        cover_file_id: body.cover_file_id,
        video_file_id: body.video_file_id,
        video_poster_file_id: body.video_poster_file_id,
        featured: false,
        featured_rank: 0,
        hidden: false,
        app_key,
        app_secret,
        now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::create_product(&mut tx, &new_product, &tags)
        .await
        .map_err(|err| match err {
            apphub_db::DbError::Conflict(_) => ApiError::conflict("产品 slug 已存在"),
            other => ApiError::from_db(other),
        })?;
    repo::channels::create_channel(
        &mut tx,
        &NewChannel {
            id: Uuid::now_v7().to_string(),
            product_id: product_id.clone(),
            slug: "stable".to_owned(),
            name: "稳定版".to_owned(),
            description: "默认稳定升级通道".to_owned(),
            is_default: true,
            sort_order: 0,
            now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::products::replace_product_media(&mut tx, &product_id, &media)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "product.create",
            "product",
            Some(product_id.clone()),
            format!("Open API（{}）创建产品草稿：{name}", context.key_name),
            Some(json!({ "slug": slug, "type": product_type })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("创建后无法读取产品"))?;
    let dto = admin_product_detail(&mut db, &product).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn get_product(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    context.require(Scope::ProductsRead)?;
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    let dto = admin_product_detail(&mut db, &product).await?;
    Ok(ok(dto, Some(request_id.0)))
}

fn apply_clearable(current: Option<String>, incoming: Option<String>) -> Option<String> {
    match incoming {
        None => current,
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
    }
}

async fn update_product(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<OpenUpdateProductBody>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    context.require(Scope::ProductsWrite)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let existing = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;

    let name = match body.name.as_deref() {
        Some(value) => validate_name(value, 120, "name")?,
        None => existing.name.clone(),
    };
    let product_type = match body.product_type.as_deref() {
        Some(value) => validate_product_type(value)?,
        None => existing.product_type.clone(),
    };
    let summary = match body.summary.as_deref() {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.chars().count() > 300 {
                return Err(ApiError::validation_details(
                    "summary 不能超过 300 个字符",
                    json!({ "field": "summary" }),
                ));
            }
            trimmed.to_owned()
        }
        None => existing.summary.clone(),
    };
    let description_md = body
        .description_md
        .unwrap_or_else(|| existing.description_md.clone());
    let tags = match body.tags.as_ref() {
        Some(values) => normalize_tags(values)?,
        None => repo::products::list_product_tags(&mut db, &product_id)
            .await
            .map_err(ApiError::from_db)?,
    };
    let category_id = apply_clearable(existing.category_id.clone(), body.category_id);
    let cover_file_id = apply_clearable(existing.cover_file_id.clone(), body.cover_file_id);
    let video_file_id = apply_clearable(existing.video_file_id.clone(), body.video_file_id);
    let video_poster_file_id = apply_clearable(
        existing.video_poster_file_id.clone(),
        body.video_poster_file_id,
    );

    ensure_category_exists(&mut db, category_id.as_deref()).await?;
    validate_common_files(
        &mut db,
        cover_file_id.as_deref(),
        video_file_id.as_deref(),
        video_poster_file_id.as_deref(),
    )
    .await?;
    let media = match body.media.as_ref() {
        Some(inputs) => Some(validate_media(&mut db, &product_id, inputs, now).await?),
        None => None,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::update_product(
        &mut tx,
        &product_id,
        &UpdateProductRow {
            name: name.clone(),
            summary,
            description_md,
            product_type,
            category_id,
            cover_file_id,
            video_file_id,
            video_poster_file_id,
            featured: existing.featured,
            featured_rank: existing.featured_rank,
            hidden: existing.hidden,
            updated_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::products::replace_product_tags(&mut tx, &product_id, &tags)
        .await
        .map_err(ApiError::from_db)?;
    if let Some(media) = media.as_ref() {
        repo::products::replace_product_media(&mut tx, &product_id, media)
            .await
            .map_err(ApiError::from_db)?;
    }
    if existing.status == "published" {
        repo::products::mark_product_assets_public(&mut tx, &product_id, now)
            .await
            .map_err(ApiError::from_db)?;
    }
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "product.update",
            "product",
            Some(product_id.clone()),
            format!("Open API 更新产品：{name}"),
            Some(json!({ "key_name": context.key_name })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取产品"))?;
    let dto = admin_product_detail(&mut db, &product).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn publish_product(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    context.require(Scope::ReleasesPublish)?;
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    if product.status == "published" {
        let dto = admin_product_detail(&mut db, &product).await?;
        return Ok(ok(dto, Some(request_id.0)));
    }
    let has_published_release = repo::products::product_has_published_release(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.cover_file_id.is_none() && !has_published_release {
        return Err(ApiError::validation("上架前至少上传封面图或发布一个版本"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::publish_product(&mut tx, &product_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::products::mark_product_assets_public(&mut tx, &product_id, now)
        .await
        .map_err(ApiError::from_db)?;
    let weights = repo::settings::hot_weights(&mut tx)
        .await
        .map_err(ApiError::from_db)?;
    let hot_score = repo::products::compute_hot_score(
        product.like_count,
        product.view_count,
        product.download_count,
        Some(now),
        now,
        &weights,
    );
    repo::products::set_hot_score(&mut tx, &product_id, hot_score)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "product.publish",
            "product",
            Some(product_id.clone()),
            format!("Open API（{}）上架产品：{}", context.key_name, product.name),
            Some(json!({ "key_name": context.key_name })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    let updated = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("发布后无法读取产品"))?;
    let dto = admin_product_detail(&mut db, &updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn list_channels(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ChannelListData>>> {
    if !context.has(Scope::ProductsRead) && !context.has(Scope::ReleasesRead) {
        return Err(super::forbidden_scope(Scope::ProductsRead));
    }
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let channels = repo::channels::list_channels(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(
        ChannelListData {
            items: channels.into_iter().map(ChannelDto::from).collect(),
        },
        Some(request_id.0),
    ))
}

async fn create_channel(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<OpenCreateChannelBody>,
) -> ApiResult<Json<ApiResponse<ChannelDto>>> {
    context.require(Scope::ChannelsWrite)?;
    let (slug, name, description) =
        validate_channel_fields(&body.slug, &body.name, &body.description)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let is_default = body.is_default.unwrap_or(false);
    let channel_id = Uuid::now_v7().to_string();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    if is_default {
        repo::channels::clear_default_channels(&mut tx, &product_id, None, now)
            .await
            .map_err(ApiError::from_db)?;
    }
    let channel = repo::channels::create_channel(
        &mut tx,
        &NewChannel {
            id: channel_id.clone(),
            product_id: product_id.clone(),
            slug,
            name: name.clone(),
            description,
            is_default,
            sort_order: body.sort_order.unwrap_or(0),
            now,
        },
    )
    .await
    .map_err(|err| match err {
        apphub_db::DbError::Conflict(_) => ApiError::conflict("通道 slug 已存在"),
        other => ApiError::from_db(other),
    })?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "channel.create",
            "channel",
            Some(channel_id),
            format!("Open API 创建通道：{name}"),
            Some(json!({ "product_id": product_id, "slug": channel.slug })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(ChannelDto::from(channel), Some(request_id.0)))
}
