use apphub_db::models::{FileRecord, NewAudit, NewUploadSession, UploadSession};
use apphub_db::{now_ms, repo};
use apphub_storage::{Storage, StorageError};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::io::AsyncReadExt;
use uuid::Uuid;

use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::files::file_response;
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

const MAX_CHUNK_BODY_BYTES: usize = 64 * 1024 * 1024;
const MIN_CHUNK_SIZE: i64 = 1024 * 1024;
const MAX_CHUNK_SIZE: i64 = 64 * 1024 * 1024;
const MAX_TOTAL_CHUNKS: i64 = 10_000;

fn default_content_type() -> String {
    "application/octet-stream".to_owned()
}

#[derive(Debug, Deserialize)]
pub struct UploadInitBody {
    pub filename: String,
    #[serde(default = "default_content_type")]
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub chunk_size: Option<i64>,
    pub purpose: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UploadInitData {
    pub upload_id: String,
    pub chunk_size: i64,
    pub total_chunks: i64,
    pub uploaded_chunks: Vec<i64>,
    pub expires_at: i64,
}

#[derive(Debug, Serialize)]
pub struct UploadStatusData {
    pub upload_id: String,
    pub status: String,
    pub chunk_size: i64,
    pub total_chunks: i64,
    pub uploaded_chunks: Vec<i64>,
    pub expires_at: i64,
    pub file_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileDto {
    pub id: String,
    pub original_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub visibility: String,
    pub url: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<&FileRecord> for FileDto {
    fn from(file: &FileRecord) -> Self {
        Self {
            id: file.id.clone(),
            original_name: file.original_name.clone(),
            content_type: file.content_type.clone(),
            size_bytes: file.size_bytes,
            sha256: file.sha256.clone(),
            visibility: file.visibility.clone(),
            url: format!("/api/v1/admin/files/{}", file.id),
            created_at: file.created_at,
            updated_at: file.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub download: Option<String>,
}

pub fn router() -> Router<AppState> {
    let chunk_route = Router::new()
        .route(
            "/api/v1/admin/uploads/{id}/chunks/{index}",
            put(upload_chunk),
        )
        .layer(DefaultBodyLimit::max(MAX_CHUNK_BODY_BYTES));

    Router::new()
        .merge(chunk_route)
        .route("/api/v1/admin/uploads/init", post(init_upload))
        .route(
            "/api/v1/admin/uploads/{id}",
            get(get_upload).delete(cancel_upload),
        )
        .route("/api/v1/admin/uploads/{id}/complete", post(complete_upload))
        .route(
            "/api/v1/admin/files/{id}",
            get(admin_get_file).delete(admin_delete_file),
        )
}

fn sanitize_filename(name: &str) -> ApiResult<String> {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    if base.is_empty() || base.chars().count() > 255 || base.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "文件名不合法",
            json!({ "field": "filename" }),
        ));
    }
    Ok(base)
}

fn validate_sha256(value: &str) -> ApiResult<String> {
    let sha = value.trim().to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ApiError::validation_details(
            "sha256 必须是 64 位十六进制字符串",
            json!({ "field": "sha256" }),
        ));
    }
    Ok(sha)
}

fn validate_purpose(value: Option<&str>) -> ApiResult<String> {
    let purpose = value.unwrap_or("artifact").trim();
    match purpose {
        "image" | "video" | "artifact" | "ad" | "other" => Ok(purpose.to_owned()),
        other => Err(ApiError::validation_details(
            format!("不支持的 purpose: {other}"),
            json!({ "field": "purpose" }),
        )),
    }
}

fn validate_content_type(value: &str) -> ApiResult<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 127 || value.chars().any(|ch| ch.is_control()) {
        return Err(ApiError::validation_details(
            "content_type 不合法",
            json!({ "field": "content_type" }),
        ));
    }
    Ok(value.to_owned())
}

async fn init_upload(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<UploadInitBody>,
) -> ApiResult<Json<ApiResponse<UploadInitData>>> {
    let filename = sanitize_filename(&body.filename)?;
    let content_type = validate_content_type(&body.content_type)?;
    let sha256 = validate_sha256(&body.sha256)?;
    let purpose = validate_purpose(body.purpose.as_deref())?;

    if body.size_bytes <= 0 {
        return Err(ApiError::validation_details(
            "size_bytes 必须大于 0",
            json!({ "field": "size_bytes" }),
        ));
    }
    if body.size_bytes > state.upload_max_size_bytes {
        return Err(ApiError::payload_too_large(format!(
            "文件大小超过上限（{} 字节）",
            state.upload_max_size_bytes
        )));
    }

    let chunk_size = body.chunk_size.unwrap_or(state.upload_chunk_size_bytes);
    if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size) {
        return Err(ApiError::validation_details(
            format!("chunk_size 必须在 {MIN_CHUNK_SIZE} 到 {MAX_CHUNK_SIZE} 之间"),
            json!({ "field": "chunk_size" }),
        ));
    }
    let total_chunks = (body.size_bytes + chunk_size - 1) / chunk_size;
    if total_chunks <= 0 || total_chunks > MAX_TOTAL_CHUNKS {
        return Err(ApiError::validation_details(
            format!("分片数量超过上限（最大 {MAX_TOTAL_CHUNKS}）"),
            json!({ "field": "chunk_size" }),
        ));
    }

    let now = now_ms();
    let upload_id = Uuid::now_v7().to_string();
    let expires_at = now + state.upload_session_ttl_hours.max(1) * 3_600_000;

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::files::insert_upload_session(
        &mut tx,
        &NewUploadSession {
            id: upload_id.clone(),
            filename: filename.clone(),
            content_type,
            size_bytes: body.size_bytes,
            sha256,
            chunk_size,
            total_chunks,
            purpose,
            expires_at,
            now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(context.admin_id),
            action: "upload.init".to_owned(),
            resource_type: "upload".to_owned(),
            resource_id: Some(upload_id.clone()),
            summary: format!("初始化上传：{filename}"),
            detail_json: Some(
                json!({ "size_bytes": body.size_bytes, "filename": filename }).to_string(),
            ),
            ip_hash: None,
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let data = UploadInitData {
        upload_id,
        chunk_size,
        total_chunks,
        uploaded_chunks: Vec::new(),
        expires_at,
    };
    Ok(ok(data, Some(request_id.0)))
}

fn expected_chunk_len(session: &UploadSession, index: i64) -> i64 {
    if index == session.total_chunks - 1 {
        session.size_bytes - (session.total_chunks - 1) * session.chunk_size
    } else {
        session.chunk_size
    }
}

async fn upload_chunk(
    State(state): State<AppState>,
    Path((upload_id, index)): Path<(String, i64)>,
    bytes: Bytes,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let session = repo::files::get_upload_session(&mut db, &upload_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("上传会话不存在"))?;

    let now = now_ms();
    if session.status != "uploading" {
        return Err(ApiError::conflict("上传会话已结束，无法继续上传分片"));
    }
    if session.expires_at <= now {
        let _ = repo::files::update_upload_status(&mut db, &upload_id, "expired", now).await;
        let storage = state.storage.clone();
        let id = upload_id.clone();
        let _ = storage.remove_upload_dir(&id).await;
        return Err(ApiError::conflict("上传会话已过期"));
    }
    if index < 0 || index >= session.total_chunks {
        return Err(ApiError::validation_details(
            "分片索引超出范围",
            json!({ "field": "index" }),
        ));
    }
    let expected = expected_chunk_len(&session, index);
    if bytes.len() as i64 != expected {
        return Err(ApiError::validation_details(
            "分片大小不符合预期",
            json!({ "index": index, "expected": expected, "actual": bytes.len() }),
        ));
    }

    state
        .storage
        .write_chunk(&upload_id, index, &bytes)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, upload_id = %upload_id, "failed to write upload chunk");
            ApiError::internal("写入分片失败")
        })?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn get_upload(
    State(state): State<AppState>,
    Path(upload_id): Path<String>,
) -> ApiResult<Json<ApiResponse<UploadStatusData>>> {
    let mut db = state.db.clone();
    let session = repo::files::get_upload_session(&mut db, &upload_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("上传会话不存在"))?;
    let uploaded_chunks = state
        .storage
        .uploaded_chunks(&upload_id)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, upload_id = %upload_id, "failed to list chunks");
            ApiError::internal("读取上传进度失败")
        })?;
    Ok(ok(
        UploadStatusData {
            upload_id,
            status: session.status,
            chunk_size: session.chunk_size,
            total_chunks: session.total_chunks,
            uploaded_chunks,
            expires_at: session.expires_at,
            file_id: session.file_id,
        },
        None,
    ))
}

async fn complete_upload(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(upload_id): Path<String>,
) -> ApiResult<Json<ApiResponse<FileDto>>> {
    let mut db = state.db.clone();
    let session = repo::files::get_upload_session(&mut db, &upload_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("上传会话不存在"))?;

    let now = now_ms();
    if session.status == "completed" {
        if let Some(file_id) = session.file_id.as_deref() {
            let file = repo::files::get_file(&mut db, file_id)
                .await
                .map_err(ApiError::from_db)?
                .ok_or_else(|| ApiError::internal("上传完成但文件记录缺失"))?;
            return Ok(ok(FileDto::from(&file), Some(request_id.0)));
        }
        return Err(ApiError::conflict("上传会话状态异常"));
    }
    if session.status != "uploading" {
        return Err(ApiError::conflict("上传会话已结束，无法完成上传"));
    }
    if session.expires_at <= now {
        let _ = repo::files::update_upload_status(&mut db, &upload_id, "expired", now).await;
        let storage = state.storage.clone();
        let id = upload_id.clone();
        let _ = storage.remove_upload_dir(&id).await;
        return Err(ApiError::conflict("上传会话已过期"));
    }

    let file_id = Uuid::now_v7().to_string();
    let assembled = state
        .storage
        .finalize_upload(
            &session.id,
            session.total_chunks,
            session.size_bytes as u64,
            &session.sha256,
            &file_id,
        )
        .await
        .map_err(|err| match err {
            StorageError::MissingChunk(index) => ApiError::validation_details(
                "存在未上传的分片",
                json!({ "missing_chunk": index }),
            ),
            StorageError::ChecksumMismatch(reason) => {
                tracing::warn!(upload_id = %session.id, %reason, "upload checksum mismatch");
                ApiError::checksum_mismatch("文件大小或 SHA-256 校验失败，请检查分片后重试")
            }
            other => {
                tracing::error!(error = %other, upload_id = %session.id, "failed to assemble upload");
                ApiError::internal("合并分片失败")
            }
        })?;

    let content_type = if matches!(session.purpose.as_str(), "image" | "video") {
        let object_path = state
            .storage
            .object_path(&assembled.storage_key)
            .map_err(|err| ApiError::internal(format!("invalid storage key: {err}")))?;
        match sniff_media_type(&object_path, &session.purpose).await {
            Some(mime) => mime.to_owned(),
            None => {
                let _ = state.storage.delete(&assembled.storage_key).await;
                return Err(ApiError::validation_details(
                    "文件内容与媒体类型不匹配或不受支持（图片支持 PNG/JPEG/WebP/GIF，视频支持 MP4/WebM）",
                    json!({ "field": "purpose" }),
                ));
            }
        }
    } else {
        session.content_type.clone()
    };

    let file_record = FileRecord {
        id: file_id.clone(),
        storage_key: assembled.storage_key.clone(),
        original_name: session.filename.clone(),
        content_type,
        size_bytes: assembled.size_bytes as i64,
        sha256: assembled.sha256.clone(),
        visibility: "private".to_owned(),
        created_at: now,
        updated_at: now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    if let Err(err) = repo::files::insert_file(&mut tx, &file_record).await {
        let _ = state.storage.delete(&assembled.storage_key).await;
        return Err(ApiError::from_db(err));
    }
    repo::files::complete_upload_session(&mut tx, &session.id, &file_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(context.admin_id),
            action: "upload.complete".to_owned(),
            resource_type: "file".to_owned(),
            resource_id: Some(file_id),
            summary: format!("完成上传：{}", session.filename),
            detail_json: Some(
                json!({ "size_bytes": file_record.size_bytes, "sha256": file_record.sha256 })
                    .to_string(),
            ),
            ip_hash: None,
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    if let Err(err) = state.storage.remove_upload_dir(&session.id).await {
        tracing::warn!(error = %err, upload_id = %session.id, "failed to remove upload temp dir");
    }

    Ok(ok(FileDto::from(&file_record), Some(request_id.0)))
}

async fn cancel_upload(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(upload_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let session = repo::files::get_upload_session(&mut db, &upload_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("上传会话不存在"))?;
    if session.status == "completed" {
        return Err(ApiError::conflict("已完成的上传无法取消"));
    }
    if session.status == "uploading" {
        let now = now_ms();
        let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
        repo::files::update_upload_status(&mut tx, &upload_id, "aborted", now)
            .await
            .map_err(ApiError::from_db)?;
        repo::audit::insert_audit(
            &mut tx,
            &NewAudit {
                id: Uuid::now_v7().to_string(),
                actor_type: "admin".to_owned(),
                actor_id: Some(context.admin_id),
                action: "upload.cancel".to_owned(),
                resource_type: "upload".to_owned(),
                resource_id: Some(upload_id.clone()),
                summary: format!("取消上传：{}", session.filename),
                detail_json: None,
                ip_hash: None,
                created_at: now,
            },
        )
        .await
        .map_err(ApiError::from_db)?;
        tx.commit().await.map_err(ApiError::from_db)?;
    }
    let _ = state.storage.remove_upload_dir(&upload_id).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn admin_get_file(
    State(state): State<AppState>,
    Path(file_id): Path<String>,
    Query(query): Query<FileQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let file = repo::files::get_file(&mut db, &file_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("文件不存在"))?;
    let range = headers
        .get(axum::http::header::RANGE)
        .and_then(|value| value.to_str().ok());
    let force_download = query.download.as_deref() == Some("1");
    file_response(&state, &file, range, force_download).await
}

async fn admin_delete_file(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(file_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let file = repo::files::get_file(&mut db, &file_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("文件不存在"))?;
    if file.visibility == "public" {
        return Err(ApiError::conflict("已公开的文件不能直接删除"));
    }
    if repo::files::file_in_use(&mut db, &file_id)
        .await
        .map_err(ApiError::from_db)?
    {
        return Err(ApiError::conflict("文件仍被引用，无法删除"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::files::delete_file_row(&mut tx, &file_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(context.admin_id),
            action: "file.delete".to_owned(),
            resource_type: "file".to_owned(),
            resource_id: Some(file_id.clone()),
            summary: format!("删除文件：{}", file.original_name),
            detail_json: None,
            ip_hash: None,
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    if let Err(err) = state.storage.delete(&file.storage_key).await {
        tracing::warn!(error = %err, file_id = %file_id, "failed to delete stored object");
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Detect supported image/video media types from magic bytes.
async fn sniff_media_type(path: &std::path::Path, purpose: &str) -> Option<&'static str> {
    let mut file = tokio::fs::File::open(path).await.ok()?;
    let mut buf = [0u8; 16];
    let read = file.read(&mut buf).await.ok()?;
    let data = &buf[..read];
    match purpose {
        "image" => {
            if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                Some("image/png")
            } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
                Some("image/jpeg")
            } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
                Some("image/webp")
            } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
                Some("image/gif")
            } else {
                None
            }
        }
        "video" => {
            if data.len() >= 12 && &data[4..8] == b"ftyp" {
                Some("video/mp4")
            } else if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
                Some("video/webm")
            } else {
                None
            }
        }
        _ => None,
    }
}
