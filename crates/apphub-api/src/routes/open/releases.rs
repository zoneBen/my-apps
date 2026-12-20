use apphub_core::scope::Scope;
use apphub_db::models::{Channel, NewRelease, ReleaseFilter, UpdateReleaseRow};
use apphub_db::{now_ms, repo, Database};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{open_audit_entry, OpenContext};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::routes::admin::releases::{
    build_new_artifact, build_release_dto, validate_optional_version, validate_platform_arch,
    validate_rollout, validate_title, validate_version, ArtifactDto, ArtifactInput, ReleaseDto,
};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OpenReleaseListQuery {
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ReleaseListData {
    pub items: Vec<ReleaseDto>,
}

#[derive(Debug, Deserialize)]
pub struct OpenCreateReleaseBody {
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub version: String,
    pub platform: String,
    pub arch: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub notes_md: String,
    pub mandatory: Option<bool>,
    pub min_supported_version: Option<String>,
    pub rollout_percent: Option<i64>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactInput>,
    #[serde(default)]
    pub publish: bool,
}

#[derive(Debug, Deserialize)]
pub struct OpenUpdateReleaseBody {
    pub title: Option<String>,
    pub notes_md: Option<String>,
    pub mandatory: Option<bool>,
    pub min_supported_version: Option<String>,
    pub rollout_percent: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/open/products/{id}/releases",
            get(list_releases).post(create_release),
        )
        .route(
            "/api/v1/open/releases/{id}",
            get(get_release).put(update_release),
        )
        .route("/api/v1/open/releases/{id}/artifacts", post(add_artifact))
        .route(
            "/api/v1/open/releases/{id}/artifacts/{artifact_id}",
            axum::routing::delete(delete_artifact),
        )
        .route("/api/v1/open/releases/{id}/publish", post(publish_release))
        .route("/api/v1/open/releases/{id}/yank", post(yank_release))
}

async fn resolve_open_channel(
    db: &mut Database,
    product_id: &str,
    channel_slug: Option<&str>,
    channel_id: Option<&str>,
) -> ApiResult<Channel> {
    if let Some(channel_id) = channel_id.map(str::trim).filter(|v| !v.is_empty()) {
        let channel = repo::channels::get_channel(db, channel_id)
            .await
            .map_err(ApiError::from_db)?
            .ok_or_else(|| {
                ApiError::validation_details("通道不存在", json!({ "field": "channel_id" }))
            })?;
        if channel.product_id != product_id {
            return Err(ApiError::validation_details(
                "通道不属于当前产品",
                json!({ "field": "channel_id" }),
            ));
        }
        return Ok(channel);
    }

    let channels = repo::channels::list_channels(db, product_id)
        .await
        .map_err(ApiError::from_db)?;
    if let Some(slug) = channel_slug.map(str::trim).filter(|v| !v.is_empty()) {
        return channels
            .into_iter()
            .find(|channel| channel.slug.eq_ignore_ascii_case(slug))
            .ok_or_else(|| {
                ApiError::validation_details("通道不存在", json!({ "field": "channel" }))
            });
    }
    channels
        .iter()
        .find(|channel| channel.is_default)
        .or_else(|| channels.first())
        .cloned()
        .ok_or_else(|| ApiError::validation("产品尚未配置升级通道"))
}

async fn list_releases(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Query(query): Query<OpenReleaseListQuery>,
) -> ApiResult<Json<ApiResponse<ReleaseListData>>> {
    context.require(Scope::ReleasesRead)?;
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let mut channel_id = query.channel_id;
    if channel_id.is_none() {
        if let Some(slug) = query
            .channel
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let channels = repo::channels::list_channels(&mut db, &product_id)
                .await
                .map_err(ApiError::from_db)?;
            match channels
                .into_iter()
                .find(|channel| channel.slug.eq_ignore_ascii_case(slug))
            {
                Some(channel) => channel_id = Some(channel.id),
                None => {
                    return Ok(ok_paginated(
                        ReleaseListData { items: Vec::new() },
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
    }
    let filter = ReleaseFilter {
        product_id: Some(product_id),
        channel_id,
        platform: query.platform,
        arch: query.arch,
        status: query.status,
        page,
        page_size,
    };
    let (releases, total) = repo::releases::list_releases(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let mut items = Vec::with_capacity(releases.len());
    for release in releases {
        items.push(build_release_dto(&mut db, release).await?);
    }
    Ok(ok_paginated(
        ReleaseListData { items },
        Some(request_id.0),
        PaginationMeta {
            page: page as u32,
            page_size: page_size as u32,
            total: total.max(0) as u64,
            total_pages: repo::total_pages(total, page_size) as u32,
        },
    ))
}

async fn create_release(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<OpenCreateReleaseBody>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    context.require(Scope::ReleasesWrite)?;
    if body.publish {
        // Never silently downgrade to a draft when publish permission is missing.
        context.require(Scope::ReleasesPublish)?;
    }
    if body.publish && body.artifacts.is_empty() {
        return Err(ApiError::release_incomplete("发布至少需要挂载一个制品"));
    }

    let version = validate_version(&body.version)?;
    let platform = validate_platform_arch(&body.platform, "platform")?;
    let arch = validate_platform_arch(&body.arch, "arch")?;
    let title = validate_title(&body.title)?;
    let min_supported_version = validate_optional_version(body.min_supported_version.as_deref())?;
    let rollout_percent = validate_rollout(body.rollout_percent)?;
    let mandatory = body.mandatory.unwrap_or(false);
    let now = now_ms();

    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let channel = resolve_open_channel(
        &mut db,
        &product_id,
        body.channel.as_deref(),
        body.channel_id.as_deref(),
    )
    .await?;

    let release_id = Uuid::now_v7().to_string();
    let mut new_artifacts = Vec::with_capacity(body.artifacts.len());
    for (index, input) in body.artifacts.iter().enumerate() {
        new_artifacts
            .push(build_new_artifact(&mut db, &release_id, input, index as i64, now).await?);
    }

    let new_release = NewRelease {
        id: release_id.clone(),
        product_id: product_id.clone(),
        channel_id: channel.id.clone(),
        version: version.clone(),
        platform: platform.clone(),
        arch: arch.clone(),
        title: title.clone(),
        notes_md: body.notes_md,
        mandatory,
        min_supported_version,
        rollout_percent,
        now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::create_release(&mut tx, &new_release)
        .await
        .map_err(|err| match err {
            apphub_db::DbError::Conflict(_) => {
                ApiError::conflict("该通道下相同版本与平台/架构的发布已存在")
            }
            other => ApiError::from_db(other),
        })?;
    for artifact in &new_artifacts {
        repo::releases::add_artifact(&mut tx, artifact)
            .await
            .map_err(ApiError::from_db)?;
    }
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.create",
            "release",
            Some(release_id.clone()),
            format!("Open API 创建发布草稿：{title} v{version}"),
            Some(json!({
                "product_id": product_id,
                "channel": channel.slug,
                "platform": platform,
                "arch": arch,
                "publish": body.publish
            })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    if body.publish {
        repo::releases::publish_release(&mut tx, &release_id, now)
            .await
            .map_err(ApiError::from_db)?;
        repo::releases::mark_release_artifacts_public(&mut tx, &release_id, now)
            .await
            .map_err(ApiError::from_db)?;
        repo::audit::insert_audit(
            &mut tx,
            &open_audit_entry(
                &context,
                "release.publish",
                "release",
                Some(release_id.clone()),
                format!("Open API 发布版本 v{version}"),
                Some(json!({ "product_id": product_id, "key_name": context.key_name })),
                now,
            ),
        )
        .await
        .map_err(ApiError::from_db)?;
    }
    tx.commit().await.map_err(ApiError::from_db)?;

    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("创建后无法读取发布"))?;
    let dto = build_release_dto(&mut db, release).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn get_release(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    context.require(Scope::ReleasesRead)?;
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    let dto = build_release_dto(&mut db, release).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn update_release(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
    Json(body): Json<OpenUpdateReleaseBody>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    context.require(Scope::ReleasesWrite)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let existing = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if existing.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以修改"));
    }

    let title = match body.title.as_deref() {
        Some(value) => validate_title(value)?,
        None => existing.title.clone(),
    };
    let notes_md = body.notes_md.unwrap_or_else(|| existing.notes_md.clone());
    let mandatory = body.mandatory.unwrap_or(existing.mandatory);
    let min_supported_version = match body.min_supported_version.as_deref() {
        Some(value) if value.trim().is_empty() => None,
        Some(value) => validate_optional_version(Some(value))?,
        None => existing.min_supported_version.clone(),
    };
    let rollout_percent =
        validate_rollout(body.rollout_percent.or(Some(existing.rollout_percent)))?;

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::update_release(
        &mut tx,
        &release_id,
        &UpdateReleaseRow {
            title: title.clone(),
            notes_md,
            mandatory,
            min_supported_version,
            rollout_percent,
            updated_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.update",
            "release",
            Some(release_id.clone()),
            format!("Open API 更新发布草稿：{title} v{}", existing.version),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取发布"))?;
    let dto = build_release_dto(&mut db, release).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn add_artifact(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
    Json(input): Json<ArtifactInput>,
) -> ApiResult<Json<ApiResponse<ArtifactDto>>> {
    context.require(Scope::ReleasesWrite)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以添加制品"));
    }
    let fallback_sort = repo::releases::count_artifacts(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?;
    let new_artifact = build_new_artifact(&mut db, &release_id, &input, fallback_sort, now).await?;
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let created = repo::releases::add_artifact(&mut tx, &new_artifact)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.artifact.add",
            "release",
            Some(release_id.clone()),
            format!("Open API 为发布添加制品：{}", created.name),
            Some(json!({
                "release_id": release_id,
                "file_id": created.file_id,
                "external_url": created.external_url
            })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(ArtifactDto::from(created), Some(request_id.0)))
}

async fn delete_artifact(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Path((release_id, artifact_id)): Path<(String, String)>,
) -> ApiResult<Response> {
    context.require(Scope::ReleasesWrite)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以移除制品"));
    }
    let existing = repo::releases::get_artifact(&mut db, &artifact_id)
        .await
        .map_err(ApiError::from_db)?
        .filter(|artifact| artifact.release_id == release_id)
        .ok_or_else(|| ApiError::not_found("制品不存在"))?;
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::delete_artifact(&mut tx, &artifact_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.artifact.delete",
            "release",
            Some(release_id.clone()),
            format!("Open API 移除制品：{}", existing.name),
            Some(json!({ "artifact_id": artifact_id })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn publish_release(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    context.require(Scope::ReleasesPublish)?;
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status == "published" {
        let dto = build_release_dto(&mut db, release).await?;
        return Ok(ok(dto, Some(request_id.0)));
    }
    if release.status != "draft" {
        return Err(ApiError::conflict("已撤回的发布不能再次发布，请创建新版本"));
    }
    let artifact_count = repo::releases::count_artifacts(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?;
    if artifact_count <= 0 {
        return Err(ApiError::release_incomplete("发布至少需要挂载一个制品"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::publish_release(&mut tx, &release_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::releases::mark_release_artifacts_public(&mut tx, &release_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.publish",
            "release",
            Some(release_id.clone()),
            format!("Open API 发布版本 v{}", release.version),
            Some(json!({ "product_id": release.product_id, "key_name": context.key_name })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let updated = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("发布后无法读取版本"))?;
    let dto = build_release_dto(&mut db, updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn yank_release(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    context.require(Scope::ReleasesPublish)?;
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "published" {
        return Err(ApiError::conflict("仅已发布的版本可以撤回"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::yank_release(&mut tx, &release_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "release.yank",
            "release",
            Some(release_id.clone()),
            format!("Open API 撤回版本 v{}", release.version),
            Some(json!({ "product_id": release.product_id })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    let updated = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("撤回后无法读取版本"))?;
    let dto = build_release_dto(&mut db, updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}
