use apphub_db::models::{Channel, NewChannel, UpdateChannelRow};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{audit_entry, validate_slug};
use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ChannelDto {
    pub id: String,
    pub product_id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<Channel> for ChannelDto {
    fn from(channel: Channel) -> Self {
        Self {
            id: channel.id,
            product_id: channel.product_id,
            slug: channel.slug,
            name: channel.name,
            description: channel.description,
            is_default: channel.is_default,
            sort_order: channel.sort_order,
            created_at: channel.created_at,
            updated_at: channel.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ChannelListData {
    pub items: Vec<ChannelDto>,
}

#[derive(Debug, Deserialize)]
pub struct CreateChannelBody {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub is_default: Option<bool>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateChannelBody {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub is_default: Option<bool>,
    pub sort_order: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/admin/products/{product_id}/channels",
            get(list_channels).post(create_channel),
        )
        .route(
            "/api/v1/admin/channels/{id}",
            put(update_channel).delete(delete_channel),
        )
}

pub(crate) fn validate_channel_fields(
    slug: &str,
    name: &str,
    description: &str,
) -> ApiResult<(String, String, String)> {
    let slug = validate_slug(slug, 1, 32)?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "通道名称不能为空且不超过 80 个字符",
            json!({ "field": "name" }),
        ));
    }
    let description = description.trim();
    if description.chars().count() > 500 {
        return Err(ApiError::validation_details(
            "通道描述不能超过 500 个字符",
            json!({ "field": "description" }),
        ));
    }
    Ok((slug, name.to_owned(), description.to_owned()))
}

async fn list_channels(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ChannelListData>>> {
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
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<CreateChannelBody>,
) -> ApiResult<Json<ApiResponse<ChannelDto>>> {
    let (slug, name, description) =
        validate_channel_fields(&body.slug, &body.name, &body.description)?;
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let now = now_ms();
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
        &audit_entry(
            &context,
            "channel.create",
            "channel",
            Some(channel_id),
            format!("创建通道：{name}"),
            Some(json!({ "product_id": product_id, "slug": channel.slug })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(ChannelDto::from(channel), Some(request_id.0)))
}

async fn update_channel(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(channel_id): Path<String>,
    Json(body): Json<UpdateChannelBody>,
) -> ApiResult<Json<ApiResponse<ChannelDto>>> {
    let (slug, name, description) =
        validate_channel_fields(&body.slug, &body.name, &body.description)?;
    let mut db = state.db.clone();
    let existing = repo::channels::get_channel(&mut db, &channel_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通道不存在"))?;

    if body.is_default == Some(false) && existing.is_default {
        return Err(ApiError::validation(
            "至少保留一个默认通道；请先将其他通道设为默认",
        ));
    }
    let new_is_default = body.is_default.unwrap_or(existing.is_default);
    let sort_order = body.sort_order.unwrap_or(existing.sort_order);
    let now = now_ms();

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    if new_is_default && !existing.is_default {
        repo::channels::clear_default_channels(
            &mut tx,
            &existing.product_id,
            Some(&channel_id),
            now,
        )
        .await
        .map_err(ApiError::from_db)?;
    }
    let updated = repo::channels::update_channel(
        &mut tx,
        &channel_id,
        &UpdateChannelRow {
            slug: slug.clone(),
            name: name.clone(),
            description,
            is_default: new_is_default,
            sort_order,
            updated_at: now,
        },
    )
    .await
    .map_err(|err| match err {
        apphub_db::DbError::Conflict(_) => ApiError::conflict("通道 slug 已存在"),
        other => ApiError::from_db(other),
    })?;
    if updated == 0 {
        return Err(ApiError::not_found("通道不存在"));
    }
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "channel.update",
            "channel",
            Some(channel_id.clone()),
            format!("更新通道：{name}"),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let channel = repo::channels::get_channel(&mut db, &channel_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取通道"))?;
    Ok(ok(ChannelDto::from(channel), Some(request_id.0)))
}

async fn delete_channel(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(channel_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let channel = repo::channels::get_channel(&mut db, &channel_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通道不存在"))?;
    if channel.is_default {
        return Err(ApiError::conflict("默认通道不能删除"));
    }
    let has_releases = repo::channels::channel_has_releases(&mut db, &channel_id)
        .await
        .map_err(ApiError::from_db)?;
    if has_releases {
        return Err(ApiError::conflict("通道下存在发布记录，无法删除"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::channels::delete_channel(&mut tx, &channel_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "channel.delete",
            "channel",
            Some(channel_id),
            format!("删除通道：{}", channel.name),
            Some(json!({ "product_id": channel.product_id, "slug": channel.slug })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
