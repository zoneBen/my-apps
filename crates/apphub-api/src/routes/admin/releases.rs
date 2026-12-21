use apphub_core::model::ArtifactKind;
use apphub_core::Version;
use apphub_db::models::{
    NewArtifact, NewRelease, Release, ReleaseArtifact, ReleaseFilter, UpdateArtifactRow,
    UpdateReleaseRow,
};
use apphub_db::{now_ms, repo, Database};
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::audit_entry;
use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ArtifactDto {
    pub id: String,
    pub file_id: Option<String>,
    pub external_url: Option<String>,
    pub is_external: bool,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub sort_order: i64,
    pub download_count: i64,
    pub file_url: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<ReleaseArtifact> for ArtifactDto {
    fn from(artifact: ReleaseArtifact) -> Self {
        let is_external = artifact.external_url.is_some();
        let file_url = match artifact.external_url.as_deref() {
            Some(url) => url.to_owned(),
            None => artifact
                .file_id
                .as_deref()
                .map(|file_id| format!("/api/v1/admin/files/{file_id}"))
                .unwrap_or_default(),
        };
        Self {
            id: artifact.id,
            file_id: artifact.file_id,
            external_url: artifact.external_url,
            is_external,
            name: artifact.name,
            kind: artifact.kind,
            size_bytes: artifact.size_bytes,
            sha256: artifact.sha256,
            signature: artifact.signature,
            sort_order: artifact.sort_order,
            download_count: artifact.download_count,
            file_url,
            created_at: artifact.created_at,
            updated_at: artifact.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ReleaseDto {
    pub id: String,
    pub product_id: String,
    pub channel_id: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub title: String,
    pub notes_md: String,
    pub status: String,
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: i64,
    pub published_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub artifacts: Vec<ArtifactDto>,
}

#[derive(Debug, Serialize)]
pub struct ReleaseListData {
    pub items: Vec<ReleaseDto>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseListQuery {
    pub channel_id: Option<String>,
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ArtifactInput {
    pub file_id: Option<String>,
    #[serde(default, alias = "external_url")]
    pub url: Option<String>,
    pub name: String,
    pub kind: String,
    pub signature: Option<String>,
    pub sort_order: Option<i64>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReleaseBody {
    pub channel_id: String,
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
}

#[derive(Debug, Deserialize)]
pub struct UpdateReleaseBody {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub notes_md: String,
    #[serde(default)]
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AddArtifactBody {
    pub file_id: Option<String>,
    #[serde(default, alias = "external_url")]
    pub url: Option<String>,
    pub name: String,
    pub kind: String,
    pub signature: Option<String>,
    pub sort_order: Option<i64>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateArtifactBody {
    pub name: String,
    pub kind: String,
    pub signature: Option<String>,
    pub sort_order: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/admin/products/{product_id}/releases",
            get(list_releases).post(create_release),
        )
        .route(
            "/api/v1/admin/releases/{id}",
            get(get_release).put(update_release).delete(delete_release),
        )
        .route("/api/v1/admin/releases/{id}/artifacts", post(add_artifact))
        .route(
            "/api/v1/admin/releases/{id}/artifacts/{artifact_id}",
            put(update_artifact).delete(delete_artifact),
        )
        .route("/api/v1/admin/releases/{id}/publish", post(publish_release))
        .route("/api/v1/admin/releases/{id}/yank", post(yank_release))
}

pub(crate) async fn build_release_dto(
    db: &mut Database,
    release: Release,
) -> ApiResult<ReleaseDto> {
    let artifacts = repo::releases::list_artifacts(db, &release.id)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ReleaseDto {
        id: release.id,
        product_id: release.product_id,
        channel_id: release.channel_id,
        version: release.version,
        platform: release.platform,
        arch: release.arch,
        title: release.title,
        notes_md: release.notes_md,
        status: release.status,
        mandatory: release.mandatory,
        min_supported_version: release.min_supported_version,
        rollout_percent: release.rollout_percent,
        published_at: release.published_at,
        created_at: release.created_at,
        updated_at: release.updated_at,
        artifacts: artifacts.into_iter().map(ArtifactDto::from).collect(),
    })
}

pub(crate) fn validate_version(value: &str) -> ApiResult<String> {
    let trimmed = value.trim();
    Version::parse(trimmed).map_err(|_| {
        ApiError::validation_details(
            "版本号必须是合法的 SemVer（如 1.2.0 或 1.2.0-beta.1，不带 v 前缀）",
            json!({ "field": "version" }),
        )
    })?;
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_optional_version(value: Option<&str>) -> ApiResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(version) => Ok(Some(validate_version(version)?)),
        None => Ok(None),
    }
}

pub(crate) fn validate_platform_arch(value: &str, field: &str) -> ApiResult<String> {
    let normalized = value.trim().to_ascii_lowercase();
    let bytes = normalized.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'));
    if !valid {
        return Err(ApiError::validation_details(
            format!(
                "{field} 格式不合法（1-32 位字母、数字、下划线、连字符或点，且必须以字母或数字开头结尾）"
            ),
            json!({ "field": field }),
        ));
    }
    Ok(normalized)
}

pub(crate) fn validate_rollout(value: Option<i64>) -> ApiResult<i64> {
    let value = value.unwrap_or(100);
    if !(0..=100).contains(&value) {
        return Err(ApiError::validation_details(
            "灰度比例必须在 0 到 100 之间",
            json!({ "field": "rollout_percent" }),
        ));
    }
    Ok(value)
}

pub(crate) fn validate_title(value: &str) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.chars().count() > 200 {
        return Err(ApiError::validation_details(
            "标题不能超过 200 个字符",
            json!({ "field": "title" }),
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_artifact_kind(value: &str) -> ApiResult<String> {
    ArtifactKind::parse(value.trim())
        .map(|kind| kind.as_str().to_owned())
        .map_err(|_| ApiError::validation_details("制品类型不合法", json!({ "field": "kind" })))
}

pub(crate) fn validate_artifact_name(value: &str) -> ApiResult<String> {
    let name = value.trim();
    if name.is_empty() || name.chars().count() > 255 || name.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "制品名称不能为空且长度不超过 255",
            json!({ "field": "name" }),
        ));
    }
    Ok(name.to_owned())
}

pub(crate) fn normalize_signature(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| v.chars().take(4096).collect())
}

pub(crate) fn validate_external_url(value: &str) -> ApiResult<String> {
    let url = value.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let allowed = rest.is_some_and(|tail| !tail.is_empty() && !tail.starts_with('/'))
        && url.len() <= 2048
        && !url.chars().any(|ch| ch.is_control() || ch.is_whitespace());
    if !allowed {
        return Err(ApiError::validation_details(
            "外部链接必须是合法的 http/https 地址",
            json!({ "field": "url" }),
        ));
    }
    Ok(url.to_owned())
}

pub(crate) fn normalize_artifact_sha256(value: Option<&str>) -> ApiResult<String> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(String::new()),
        Some(raw) => {
            let normalized = raw.to_ascii_lowercase();
            if normalized.len() != 64 || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(ApiError::validation_details(
                    "SHA-256 必须是 64 位十六进制字符串",
                    json!({ "field": "sha256" }),
                ));
            }
            Ok(normalized)
        }
    }
}

pub(crate) async fn build_new_artifact(
    db: &mut Database,
    release_id: &str,
    input: &ArtifactInput,
    fallback_sort: i64,
    now: i64,
) -> ApiResult<NewArtifact> {
    let name = validate_artifact_name(&input.name)?;
    let kind = validate_artifact_kind(&input.kind)?;
    let file_id = input
        .file_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let url = input
        .url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    match (file_id, url) {
        (Some(_), Some(_)) => Err(ApiError::validation_details(
            "制品只能指定上传文件(file_id)或外部链接(url)之一",
            json!({ "field": "url" }),
        )),
        (None, None) => Err(ApiError::validation_details(
            "制品必须指定上传文件(file_id)或外部链接(url)",
            json!({ "field": "file_id" }),
        )),
        (Some(file_id), None) => {
            let file = repo::files::get_file(db, file_id)
                .await
                .map_err(ApiError::from_db)?
                .ok_or_else(|| {
                    ApiError::validation_details(
                        "制品引用的文件不存在",
                        json!({ "field": "file_id", "file_id": file_id }),
                    )
                })?;
            Ok(NewArtifact {
                id: Uuid::now_v7().to_string(),
                release_id: release_id.to_owned(),
                file_id: Some(file.id),
                external_url: None,
                name,
                kind,
                size_bytes: file.size_bytes,
                sha256: file.sha256,
                signature: normalize_signature(input.signature.as_deref()),
                sort_order: input.sort_order.unwrap_or(fallback_sort),
                now,
            })
        }
        (None, Some(url)) => {
            let external_url = validate_external_url(url)?;
            let sha256 = normalize_artifact_sha256(input.sha256.as_deref())?;
            let size_bytes = input.size_bytes.unwrap_or(0);
            if size_bytes < 0 {
                return Err(ApiError::validation_details(
                    "文件大小不能为负数",
                    json!({ "field": "size_bytes" }),
                ));
            }
            Ok(NewArtifact {
                id: Uuid::now_v7().to_string(),
                release_id: release_id.to_owned(),
                file_id: None,
                external_url: Some(external_url),
                name,
                kind,
                size_bytes,
                sha256,
                signature: normalize_signature(input.signature.as_deref()),
                sort_order: input.sort_order.unwrap_or(fallback_sort),
                now,
            })
        }
    }
}

async fn list_releases(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Query(query): Query<ReleaseListQuery>,
) -> ApiResult<Json<ApiResponse<ReleaseListData>>> {
    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let filter = ReleaseFilter {
        product_id: Some(product_id),
        channel_id: query.channel_id,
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
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(product_id): Path<String>,
    Json(body): Json<CreateReleaseBody>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    let version = validate_version(&body.version)?;
    let platform = validate_platform_arch(&body.platform, "platform")?;
    let arch = validate_platform_arch(&body.arch, "arch")?;
    let title = validate_title(&body.title)?;
    let min_supported_version = validate_optional_version(body.min_supported_version.as_deref())?;
    let rollout_percent = validate_rollout(body.rollout_percent)?;
    let mandatory = body.mandatory.unwrap_or(false);

    let mut db = state.db.clone();
    let product = repo::products::get_product(&mut db, &product_id)
        .await
        .map_err(ApiError::from_db)?;
    if product.is_none() {
        return Err(ApiError::not_found("产品不存在"));
    }
    let channel = repo::channels::get_channel(&mut db, &body.channel_id)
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

    let now = now_ms();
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
        &audit_entry(
            &context,
            "release.create",
            "release",
            Some(release_id.clone()),
            format!("创建发布草稿：{title} v{version}"),
            Some(json!({ "product_id": product_id, "platform": platform, "arch": arch })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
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
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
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
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
    Json(body): Json<UpdateReleaseBody>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
    let mut db = state.db.clone();
    let existing = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;

    let title = validate_title(&body.title)?;
    let min_supported_version = validate_optional_version(body.min_supported_version.as_deref())?;
    let rollout_percent =
        validate_rollout(body.rollout_percent.or(Some(existing.rollout_percent)))?;

    if existing.status != "draft"
        && (body.mandatory != existing.mandatory
            || min_supported_version != existing.min_supported_version
            || rollout_percent != existing.rollout_percent)
    {
        return Err(ApiError::validation("非草稿版本仅允许修改标题与更新日志"));
    }

    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::update_release(
        &mut tx,
        &release_id,
        &UpdateReleaseRow {
            title: title.clone(),
            notes_md: body.notes_md,
            mandatory: body.mandatory,
            min_supported_version,
            rollout_percent,
            updated_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "release.update",
            "release",
            Some(release_id.clone()),
            format!("更新发布：{title} v{}", existing.version),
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

async fn delete_release(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(release_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以删除"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::delete_release(&mut tx, &release_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "release.delete",
            "release",
            Some(release_id.clone()),
            format!("删除发布草稿 v{}", release.version),
            Some(json!({ "product_id": release.product_id })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn add_artifact(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
    Json(body): Json<AddArtifactBody>,
) -> ApiResult<Json<ApiResponse<ArtifactDto>>> {
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以添加制品"));
    }
    let now = now_ms();
    let input = ArtifactInput {
        file_id: body.file_id,
        url: body.url,
        name: body.name,
        kind: body.kind,
        signature: body.signature,
        sort_order: body.sort_order,
        sha256: body.sha256,
        size_bytes: body.size_bytes,
    };
    let artifact = build_new_artifact(&mut db, &release_id, &input, 0, now).await?;
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let created = repo::releases::add_artifact(&mut tx, &artifact)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "release.artifact.add",
            "release",
            Some(release_id),
            format!("添加制品：{}", created.name),
            Some(json!({
                "release_id": created.release_id,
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

async fn update_artifact(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path((release_id, artifact_id)): Path<(String, String)>,
    Json(body): Json<UpdateArtifactBody>,
) -> ApiResult<Json<ApiResponse<ArtifactDto>>> {
    let mut db = state.db.clone();
    let release = repo::releases::get_release(&mut db, &release_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("发布不存在"))?;
    if release.status != "draft" {
        return Err(ApiError::conflict("仅草稿发布可以修改制品"));
    }
    let existing = repo::releases::get_artifact(&mut db, &artifact_id)
        .await
        .map_err(ApiError::from_db)?
        .filter(|artifact| artifact.release_id == release_id)
        .ok_or_else(|| ApiError::not_found("制品不存在"))?;
    let name = validate_artifact_name(&body.name)?;
    let kind = validate_artifact_kind(&body.kind)?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::update_artifact(
        &mut tx,
        &artifact_id,
        &UpdateArtifactRow {
            name: name.clone(),
            kind,
            signature: normalize_signature(body.signature.as_deref()),
            sort_order: body.sort_order.unwrap_or(existing.sort_order),
            updated_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "release.artifact.update",
            "release",
            Some(release_id.clone()),
            format!("更新制品：{name}"),
            Some(json!({ "artifact_id": artifact_id })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    let updated = repo::releases::get_artifact(&mut db, &artifact_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取制品"))?;
    Ok(ok(ArtifactDto::from(updated), Some(request_id.0)))
}

async fn delete_artifact(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path((release_id, artifact_id)): Path<(String, String)>,
) -> ApiResult<Response> {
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
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::releases::delete_artifact(&mut tx, &artifact_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "release.artifact.delete",
            "release",
            Some(release_id.clone()),
            format!("移除制品：{}", existing.name),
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
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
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
        &audit_entry(
            &context,
            "release.publish",
            "release",
            Some(release_id.clone()),
            format!("发布版本 v{}", release.version),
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
        .ok_or_else(|| ApiError::internal("发布后无法读取版本"))?;
    let dto = build_release_dto(&mut db, updated).await?;
    Ok(ok(dto, Some(request_id.0)))
}

async fn yank_release(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(release_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ReleaseDto>>> {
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
        &audit_entry(
            &context,
            "release.yank",
            "release",
            Some(release_id.clone()),
            format!("撤回版本 v{}", release.version),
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
