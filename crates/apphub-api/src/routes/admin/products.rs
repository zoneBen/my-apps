use apphub_core::crypto::{random_base62, random_base64url};
use apphub_core::model::ProductType;
use apphub_db::models::{NewChannel, NewProduct, NewProductMedia, ProductFilter, UpdateProductRow};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{audit_entry, validate_slug};
use crate::auth::AdminContext;
use crate::dto::{admin_product_detail, AdminProductDto, AdminProductListItemDto};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ProductListQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    #[serde(rename = "type")]
    pub product_type: Option<String>,
    pub featured: Option<bool>,
    pub category_id: Option<String>,
    pub tag: Option<String>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProductListData {
    pub items: Vec<AdminProductListItemDto>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MediaInput {
    pub kind: String,
    pub file_id: String,
    pub poster_file_id: Option<String>,
    #[serde(default)]
    pub alt_text: String,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductBody {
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
    #[serde(default)]
    pub featured: bool,
    pub featured_rank: Option<i64>,
    #[serde(default)]
    pub hidden: bool,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    #[serde(default)]
    pub media: Vec<MediaInput>,
    #[serde(default)]
    pub related_product_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductBody {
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
    pub featured: Option<bool>,
    pub featured_rank: Option<i64>,
    pub hidden: Option<bool>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub media: Option<Vec<MediaInput>>,
    pub related_product_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct FeaturedBody {
    pub featured: bool,
    pub featured_rank: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryBody {
    pub slug: String,
    pub name: String,
    pub sort_order: Option<i64>,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CategoryDto {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
}

impl From<apphub_db::models::Category> for CategoryDto {
    fn from(category: apphub_db::models::Category) -> Self {
        Self {
            id: category.id,
            slug: category.slug,
            name: category.name,
            parent_id: category.parent_id,
            sort_order: category.sort_order,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CategoryListData {
    pub items: Vec<CategoryDto>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/admin/categories",
            get(list_categories).post(create_category),
        )
        .route(
            "/api/v1/admin/categories/{id}",
            put(update_category).delete(delete_category),
        )
        .route(
            "/api/v1/admin/products",
            get(list_products).post(create_product),
        )
        .route(
            "/api/v1/admin/products/{id}",
            get(get_product).put(update_product).delete(delete_product),
        )
        .route("/api/v1/admin/products/{id}/publish", post(publish_product))
        .route(
            "/api/v1/admin/products/{id}/unpublish",
            post(unpublish_product),
        )
        .route("/api/v1/admin/products/{id}/featured", put(update_featured))
}

pub(crate) fn validate_name(value: &str, max_chars: usize, field: &str) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > max_chars
        || trimmed.chars().any(char::is_control)
    {
        return Err(ApiError::validation_details(
            format!("{field} 不能为空且长度不超过 {max_chars} 个字符"),
            json!({ "field": field }),
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_product_type(value: &str) -> ApiResult<String> {
    match ProductType::parse(value.trim()) {
        Ok(product_type) => Ok(product_type.as_str().to_owned()),
        Err(_) => Err(ApiError::validation_details(
            "产品类型不合法（可选 firmware/image/app/pc/cli）",
            json!({ "field": "type" }),
        )),
    }
}

pub(crate) fn normalize_tags(tags: &[String]) -> ApiResult<Vec<String>> {
    let mut normalized: Vec<String> = Vec::new();
    for raw in tags {
        let tag = raw.trim().to_lowercase();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > 32 || tag.chars().any(char::is_control) {
            return Err(ApiError::validation_details(
                "标签长度不能超过 32 个字符",
                json!({ "field": "tags" }),
            ));
        }
        if !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    if normalized.len() > 20 {
        return Err(ApiError::validation_details(
            "标签数量不能超过 20 个",
            json!({ "field": "tags" }),
        ));
    }
    normalized.sort();
    Ok(normalized)
}

async fn ensure_file_exists(
    db: &mut apphub_db::Database,
    file_id: &str,
    field: &str,
) -> ApiResult<()> {
    let file = repo::files::get_file(db, file_id)
        .await
        .map_err(ApiError::from_db)?;
    if file.is_none() {
        return Err(ApiError::validation_details(
            format!("{field} 引用的文件不存在"),
            json!({ "field": field, "file_id": file_id }),
        ));
    }
    Ok(())
}

pub(crate) async fn ensure_category_exists(
    db: &mut apphub_db::Database,
    category_id: Option<&str>,
) -> ApiResult<()> {
    let Some(category_id) = category_id else {
        return Ok(());
    };
    let category = repo::categories::get_category(db, category_id)
        .await
        .map_err(ApiError::from_db)?;
    if category.is_none() {
        return Err(ApiError::validation_details(
            "分类不存在",
            json!({ "field": "category_id" }),
        ));
    }
    Ok(())
}

pub(crate) async fn validate_related_product_ids(
    db: &mut apphub_db::Database,
    current_product_id: Option<&str>,
    ids: &[String],
) -> ApiResult<Vec<String>> {
    if ids.len() > 50 {
        return Err(ApiError::validation_details(
            "关联产品数量不能超过 50 个",
            json!({ "field": "related_product_ids" }),
        ));
    }
    let mut unique: Vec<String> = Vec::with_capacity(ids.len());
    for raw in ids {
        let id = raw.trim();
        if id.is_empty() {
            return Err(ApiError::validation_details(
                "关联产品 ID 不能为空",
                json!({ "field": "related_product_ids" }),
            ));
        }
        if current_product_id.is_some_and(|current| current == id) {
            return Err(ApiError::validation_details(
                "产品不能关联到自身",
                json!({ "field": "related_product_ids", "id": id }),
            ));
        }
        if unique.iter().any(|existing| existing == id) {
            continue;
        }
        let related = repo::products::get_product(db, id)
            .await
            .map_err(ApiError::from_db)?;
        if related.is_none() {
            return Err(ApiError::validation_details(
                "关联的产品不存在",
                json!({ "field": "related_product_ids", "id": id }),
            ));
        }
        unique.push(id.to_owned());
    }
    Ok(unique)
}

pub(crate) async fn validate_media(
    db: &mut apphub_db::Database,
    product_id: &str,
    inputs: &[MediaInput],
    now: i64,
) -> ApiResult<Vec<NewProductMedia>> {
    let mut items = Vec::with_capacity(inputs.len());
    for (index, input) in inputs.iter().enumerate() {
        let kind = match input.kind.as_str() {
            "image" | "video" => input.kind.clone(),
            _ => {
                return Err(ApiError::validation_details(
                    "媒体类型只能是 image 或 video",
                    json!({ "field": "media", "index": index, "kind": input.kind }),
                ));
            }
        };
        ensure_file_exists(db, &input.file_id, "media.file_id").await?;
        if let Some(poster) = input.poster_file_id.as_deref() {
            ensure_file_exists(db, poster, "media.poster_file_id").await?;
        }
        items.push(NewProductMedia {
            id: Uuid::now_v7().to_string(),
            product_id: product_id.to_owned(),
            kind,
            file_id: input.file_id.clone(),
            poster_file_id: input.poster_file_id.clone(),
            alt_text: input.alt_text.chars().take(200).collect(),
            sort_order: input.sort_order.unwrap_or(index as i64),
            now,
        });
    }
    Ok(items)
}

pub(crate) async fn validate_common_files(
    db: &mut apphub_db::Database,
    cover: Option<&str>,
    video: Option<&str>,
    poster: Option<&str>,
) -> ApiResult<()> {
    for (file_id, field) in [
        (cover, "cover_file_id"),
        (video, "video_file_id"),
        (poster, "video_poster_file_id"),
    ] {
        if let Some(file_id) = file_id {
            ensure_file_exists(db, file_id, field).await?;
        }
    }
    Ok(())
}

async fn list_products(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<ProductListQuery>,
) -> ApiResult<Json<ApiResponse<ProductListData>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let filter = ProductFilter {
        q: query.q,
        status: query.status,
        product_type: query.product_type,
        featured: query.featured,
        category_id: query.category_id,
        tag: query.tag,
        sort: query.sort,
        page,
        page_size,
    };
    let mut db = state.db.clone();
    let (items, total) = repo::products::list_admin_products(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let items = items.iter().map(AdminProductListItemDto::from).collect();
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
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<CreateProductBody>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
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
    let featured_rank = body.featured_rank.unwrap_or(0);
    let now = now_ms();
    let product_id = Uuid::now_v7().to_string();

    let mut db = state.db.clone();
    ensure_category_exists(&mut db, body.category_id.as_deref()).await?;
    validate_common_files(
        &mut db,
        body.cover_file_id.as_deref(),
        body.video_file_id.as_deref(),
        body.video_poster_file_id.as_deref(),
    )
    .await?;
    let media = validate_media(&mut db, &product_id, &body.media, now).await?;
    let related_ids =
        validate_related_product_ids(&mut db, Some(&product_id), &body.related_product_ids).await?;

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
        slug,
        name: name.clone(),
        summary,
        description_md: body.description_md,
        product_type,
        category_id: body.category_id,
        cover_file_id: body.cover_file_id,
        video_file_id: body.video_file_id,
        video_poster_file_id: body.video_poster_file_id,
        featured: body.featured,
        featured_rank,
        hidden: body.hidden,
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
    repo::products::replace_product_relations(&mut tx, &product_id, &related_ids, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "product.create",
            "product",
            Some(product_id.clone()),
            format!("创建产品：{name}"),
            Some(json!({ "slug": new_product.slug, "type": new_product.product_type })),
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
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    let dto = admin_product_detail(&mut db, &product).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn update_product(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<UpdateProductBody>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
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
    let mut db = state.db.clone();
    let existing = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;

    ensure_category_exists(&mut db, body.category_id.as_deref()).await?;
    validate_common_files(
        &mut db,
        body.cover_file_id.as_deref(),
        body.video_file_id.as_deref(),
        body.video_poster_file_id.as_deref(),
    )
    .await?;
    let media = match body.media.as_ref() {
        Some(inputs) => Some(validate_media(&mut db, &product_id, inputs, now_ms()).await?),
        None => None,
    };
    let related_ids = match body.related_product_ids.as_ref() {
        Some(ids) => Some(validate_related_product_ids(&mut db, Some(&product_id), ids).await?),
        None => None,
    };

    let now = now_ms();
    let row = UpdateProductRow {
        name: name.clone(),
        summary,
        description_md: body.description_md,
        product_type,
        category_id: body.category_id,
        cover_file_id: body.cover_file_id,
        video_file_id: body.video_file_id,
        video_poster_file_id: body.video_poster_file_id,
        featured: body.featured.unwrap_or(existing.featured),
        featured_rank: body.featured_rank.unwrap_or(existing.featured_rank),
        hidden: body.hidden.unwrap_or(existing.hidden),
        updated_at: now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::update_product(&mut tx, &product_id, &row)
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
    if let Some(related_ids) = related_ids.as_ref() {
        repo::products::replace_product_relations(&mut tx, &product_id, related_ids, now)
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
        &audit_entry(
            &context,
            "product.update",
            "product",
            Some(product_id.clone()),
            format!("更新产品：{name}"),
            None,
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

async fn delete_product(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(product_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::archive_product(&mut tx, &product_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "product.archive",
            "product",
            Some(product_id.clone()),
            format!("归档产品：{}", product.name),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn publish_product(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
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
        &audit_entry(
            &context,
            "product.publish",
            "product",
            Some(product_id.clone()),
            format!("上架产品：{}", product.name),
            None,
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

async fn unpublish_product(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    if product.status == "archived" {
        return Err(ApiError::conflict("已归档的产品无法下架"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::unpublish_product(&mut tx, &product_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "product.unpublish",
            "product",
            Some(product_id.clone()),
            format!("下架产品：{}", product.name),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let updated = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("下架后无法读取产品"))?;
    let dto = admin_product_detail(&mut db, &updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn update_featured(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<FeaturedBody>,
) -> ApiResult<Json<ApiResponse<AdminProductDto>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("产品不存在"))?;
    let rank = body.featured_rank.unwrap_or(product.featured_rank);
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::products::update_product_featured(&mut tx, &product_id, body.featured, rank, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "product.featured",
            "product",
            Some(product_id.clone()),
            format!(
                "{}产品：{}",
                if body.featured {
                    "设为优秀"
                } else {
                    "取消优秀"
                },
                product.name
            ),
            Some(json!({ "featured": body.featured, "featured_rank": rank })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let updated = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取产品"))?;
    let dto = admin_product_detail(&mut db, &updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}

// ---- categories ----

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

fn validate_category_body(body: &CreateCategoryBody) -> ApiResult<(String, String, i64)> {
    let slug = validate_slug(&body.slug, 2, 63)?;
    let name = validate_name(&body.name, 80, "name")?;
    Ok((slug, name, body.sort_order.unwrap_or(0)))
}

async fn validate_category_parent(
    db: &mut apphub_db::Database,
    category_id: Option<&str>,
    parent_id: Option<String>,
) -> ApiResult<Option<String>> {
    let parent_id = parent_id
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let Some(parent_id) = parent_id else {
        return Ok(None);
    };
    if category_id.is_some_and(|current| current == parent_id) {
        return Err(ApiError::validation_details(
            "分类不能作为自己的上级分类",
            json!({ "field": "parent_id" }),
        ));
    }
    let parent = repo::categories::get_category(db, &parent_id)
        .await
        .map_err(ApiError::from_db)?;
    if parent.is_none() {
        return Err(ApiError::validation_details(
            "上级分类不存在",
            json!({ "field": "parent_id" }),
        ));
    }
    if let Some(current_id) = category_id {
        let mut cursor = Some(parent_id.clone());
        let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
        while let Some(ancestor_id) = cursor {
            if ancestor_id == current_id {
                return Err(ApiError::validation_details(
                    "不能将分类移动到其子分类下",
                    json!({ "field": "parent_id" }),
                ));
            }
            if !visited.insert(ancestor_id.clone()) {
                break;
            }
            let ancestor = repo::categories::get_category(db, &ancestor_id)
                .await
                .map_err(ApiError::from_db)?;
            cursor = ancestor.and_then(|item| item.parent_id);
        }
    }
    Ok(Some(parent_id))
}

async fn create_category(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<CreateCategoryBody>,
) -> ApiResult<Json<ApiResponse<CategoryDto>>> {
    let (slug, name, sort_order) = validate_category_body(&body)?;
    let now = now_ms();
    let category_id = Uuid::now_v7().to_string();
    let mut db = state.db.clone();
    let parent_id = validate_category_parent(&mut db, None, body.parent_id).await?;
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let category = repo::categories::create_category(
        &mut tx,
        &apphub_db::models::NewCategory {
            id: category_id.clone(),
            slug,
            name: name.clone(),
            parent_id,
            sort_order,
            now,
        },
    )
    .await
    .map_err(|err| match err {
        apphub_db::DbError::Conflict(_) => ApiError::conflict("分类 slug 已存在"),
        other => ApiError::from_db(other),
    })?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "category.create",
            "category",
            Some(category_id),
            format!("创建分类：{name}"),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(CategoryDto::from(category), Some(request_id.0)))
}

async fn update_category(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(category_id): Path<String>,
    Json(body): Json<CreateCategoryBody>,
) -> ApiResult<Json<ApiResponse<CategoryDto>>> {
    let (slug, name, sort_order) = validate_category_body(&body)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let parent_id = validate_category_parent(&mut db, Some(&category_id), body.parent_id).await?;
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let updated = repo::categories::update_category(
        &mut tx,
        &category_id,
        &apphub_db::models::UpdateCategory {
            slug,
            name: name.clone(),
            parent_id,
            sort_order,
        },
        now,
    )
    .await
    .map_err(|err| match err {
        apphub_db::DbError::Conflict(_) => ApiError::conflict("分类 slug 已存在"),
        other => ApiError::from_db(other),
    })?;
    if updated == 0 {
        return Err(ApiError::not_found("分类不存在"));
    }
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "category.update",
            "category",
            Some(category_id.clone()),
            format!("更新分类：{name}"),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    let category = repo::categories::get_category(&mut db, &category_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取分类"))?;
    Ok(ok(CategoryDto::from(category), Some(request_id.0)))
}

async fn delete_category(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(category_id): Path<String>,
) -> ApiResult<Response> {
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let deleted = repo::categories::delete_category(&mut tx, &category_id)
        .await
        .map_err(ApiError::from_db)?;
    if deleted == 0 {
        return Err(ApiError::not_found("分类不存在"));
    }
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "category.delete",
            "category",
            Some(category_id),
            "删除分类",
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
