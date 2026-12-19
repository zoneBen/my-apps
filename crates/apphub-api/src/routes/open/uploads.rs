use apphub_core::crypto::sha256_hex;
use apphub_core::scope::Scope;
use apphub_db::models::{FileRecord, NewUploadSession, UploadSession};
use apphub_db::{now_ms, repo};
use apphub_storage::{Storage, StorageError};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Extension, Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use serde_json::json;
use tokio::io::AsyncReadExt;
use uuid::Uuid;

use super::{open_audit_entry, OpenContext};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::routes::admin::uploads::{
    sanitize_filename, validate_content_type, validate_purpose, validate_sha256, UploadInitBody,
    UploadInitData, UploadStatusData,
};
use crate::state::AppState;

const MAX_CHUNK_BODY_BYTES: usize = 64 * 1024 * 1024;
const MIN_CHUNK_SIZE: i64 = 1024 * 1024;
const MAX_CHUNK_SIZE: i64 = 64 * 1024 * 1024;
const MAX_TOTAL_CHUNKS: i64 = 10_000;

#[derive(Debug, Serialize)]
pub struct OpenFileDto {
    pub id: String,
    pub original_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub visibility: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<&FileRecord> for OpenFileDto {
    fn from(file: &FileRecord) -> Self {
        Self {
            id: file.id.clone(),
            original_name: file.original_name.clone(),
            content_type: file.content_type.clone(),
            size_bytes: file.size_bytes,
            sha256: file.sha256.clone(),
            visibility: file.visibility.clone(),
            created_at: file.created_at,
            updated_at: file.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct OpenUploadResult {
    pub file_id: String,
    pub file: OpenFileDto,
}

pub fn router() -> Router<AppState> {
    let chunk_route = Router::new()
        .route(
            "/api/v1/open/uploads/{id}/chunks/{index}",
            axum::routing::put(upload_chunk),
        )
        .layer(DefaultBodyLimit::max(MAX_CHUNK_BODY_BYTES));
    Router::new()
        .merge(chunk_route)
        .route("/api/v1/open/uploads/init", post(init_upload))
        .route(
            "/api/v1/open/uploads/{id}",
            get(get_upload).delete(cancel_upload),
        )
        .route("/api/v1/open/uploads/{id}/complete", post(complete_upload))
}

fn normalize_content_type(declared: &str, purpose: &str, bytes: &[u8]) -> ApiResult<String> {
    if matches!(purpose, "image" | "video") {
        crate::media::detect_media_type(bytes, purpose)
            .map(str::to_owned)
            .ok_or_else(|| {
                ApiError::validation_details(
                    "文件内容与媒体类型不匹配或不受支持（图片支持 PNG/JPEG/WebP/GIF，视频支持 MP4/WebM）",
                    json!({ "field": "purpose" }),
                )
            })
    } else {
        validate_content_type(declared)
    }
}

async fn detect_final_media_type(
    state: &AppState,
    storage_key: &str,
    purpose: &str,
) -> ApiResult<Option<String>> {
    if !matches!(purpose, "image" | "video") {
        return Ok(None);
    }
    let path = state
        .storage
        .object_path(storage_key)
        .map_err(|_| ApiError::internal("无效的存储键"))?;
    let mut file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| ApiError::internal("无法读取上传文件"))?;
    let mut prefix = [0u8; 16];
    let read = file
        .read(&mut prefix)
        .await
        .map_err(|_| ApiError::internal("无法读取上传文件"))?;
    match crate::media::detect_media_type(&prefix[..read], purpose) {
        Some(mime) => Ok(Some(mime.to_owned())),
        None => {
            let _ = state.storage.delete(storage_key).await;
            Err(ApiError::validation_details(
                "文件内容与媒体类型不匹配或不受支持（图片支持 PNG/JPEG/WebP/GIF，视频支持 MP4/WebM）",
                json!({ "field": "purpose" }),
            ))
        }
    }
}

/// One-shot `multipart/form-data` upload limited by `upload.multipart_max_bytes`.
pub async fn upload_one_shot(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    mut multipart: Multipart,
) -> ApiResult<Json<ApiResponse<OpenUploadResult>>> {
    context.require(Scope::UploadsWrite)?;
    let mut purpose_input: Option<String> = None;
    let mut file_input: Option<(String, Option<String>, Bytes)> = None;

    while let Some(field) = multipart.next_field().await.map_err(|err| {
        ApiError::validation_details(format!("无效的 multipart 请求：{err}"), json!({}))
    })? {
        match field.name() {
            Some("purpose") => {
                let text = field.text().await.map_err(|err| {
                    ApiError::validation_details(
                        format!("读取 purpose 字段失败：{err}"),
                        json!({ "field": "purpose" }),
                    )
                })?;
                purpose_input = Some(text);
            }
            Some("file") => {
                if file_input.is_some() {
                    return Err(ApiError::validation_details(
                        "一次只能上传一个文件",
                        json!({ "field": "file" }),
                    ));
                }
                let filename = field
                    .file_name()
                    .map(str::to_owned)
                    .unwrap_or_else(|| "upload.bin".to_owned());
                let field_content_type = field.content_type().map(str::to_owned);
                let bytes = field.bytes().await.map_err(|err| {
                    ApiError::validation_details(
                        format!("读取文件内容失败：{err}"),
                        json!({ "field": "file" }),
                    )
                })?;
                file_input = Some((filename, field_content_type, bytes));
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let Some((raw_filename, field_content_type, bytes)) = file_input else {
        return Err(ApiError::validation_details(
            "缺少 file 文件字段",
            json!({ "field": "file" }),
        ));
    };
    let filename = sanitize_filename(&raw_filename)?;
    let purpose = validate_purpose(purpose_input.as_deref())?;
    if bytes.is_empty() {
        return Err(ApiError::validation_details(
            "文件内容不能为空",
            json!({ "field": "file" }),
        ));
    }
    if bytes.len() as i64 > state.upload_multipart_max_bytes {
        return Err(ApiError::payload_too_large(format!(
            "文件大小超过一次性上传上限（{} 字节），请改用分片上传",
            state.upload_multipart_max_bytes
        )));
    }
    let declared_type = field_content_type.unwrap_or_else(|| "application/octet-stream".to_owned());
    let content_type = normalize_content_type(&declared_type, &purpose, &bytes)?;
    let sha256 = sha256_hex(&bytes);
    let now = now_ms();
    let file_id = Uuid::now_v7().to_string();
    let storage_key = format!("files/{}/{}/{}", &file_id[..2], &file_id[2..4], file_id);

    state
        .storage
        .put(&storage_key, &bytes)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "failed to store open upload");
            ApiError::internal("保存文件失败")
        })?;

    let record = FileRecord {
        id: file_id.clone(),
        storage_key: storage_key.clone(),
        original_name: filename.clone(),
        content_type,
        size_bytes: bytes.len() as i64,
        sha256: sha256.clone(),
        visibility: "private".to_owned(),
        created_at: now,
        updated_at: now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    if let Err(err) = repo::files::insert_file(&mut tx, &record).await {
        let _ = state.storage.delete(&storage_key).await;
        return Err(ApiError::from_db(err));
    }
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "upload.complete",
            "file",
            Some(file_id.clone()),
            format!("Open API 上传文件：{filename}"),
            Some(json!({
                "size_bytes": record.size_bytes,
                "sha256": record.sha256,
                "purpose": purpose
            })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    Ok(ok(
        OpenUploadResult {
            file_id,
            file: OpenFileDto::from(&record),
        },
        Some(request_id.0),
    ))
}

async fn init_upload(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<UploadInitBody>,
) -> ApiResult<Json<ApiResponse<UploadInitData>>> {
    context.require(Scope::UploadsWrite)?;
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
        &open_audit_entry(
            &context,
            "upload.init",
            "upload",
            Some(upload_id.clone()),
            format!("Open API 初始化分片上传：{filename}"),
            Some(json!({ "size_bytes": body.size_bytes, "filename": filename })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    Ok(ok(
        UploadInitData {
            upload_id,
            chunk_size,
            total_chunks,
            uploaded_chunks: Vec::new(),
            expires_at,
        },
        Some(request_id.0),
    ))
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
    Extension(context): Extension<OpenContext>,
    Path((upload_id, index)): Path<(String, i64)>,
    bytes: Bytes,
) -> ApiResult<Response> {
    context.require(Scope::UploadsWrite)?;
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
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(upload_id): Path<String>,
) -> ApiResult<Json<ApiResponse<UploadStatusData>>> {
    context.require(Scope::UploadsWrite)?;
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
        Some(request_id.0),
    ))
}

async fn complete_upload(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
    Path(upload_id): Path<String>,
) -> ApiResult<Json<ApiResponse<OpenUploadResult>>> {
    context.require(Scope::UploadsWrite)?;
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
            return Ok(ok(
                OpenUploadResult {
                    file_id: file.id.clone(),
                    file: OpenFileDto::from(&file),
                },
                Some(request_id.0),
            ));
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

    let detected_type =
        detect_final_media_type(&state, &assembled.storage_key, &session.purpose).await?;
    let content_type = detected_type.unwrap_or_else(|| session.content_type.clone());

    let record = FileRecord {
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
    if let Err(err) = repo::files::insert_file(&mut tx, &record).await {
        let _ = state.storage.delete(&assembled.storage_key).await;
        return Err(ApiError::from_db(err));
    }
    repo::files::complete_upload_session(&mut tx, &session.id, &file_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &open_audit_entry(
            &context,
            "upload.complete",
            "file",
            Some(file_id.clone()),
            format!("Open API 完成分片上传：{}", session.filename),
            Some(json!({
                "size_bytes": record.size_bytes,
                "sha256": record.sha256,
                "purpose": session.purpose
            })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    if let Err(err) = state.storage.remove_upload_dir(&session.id).await {
        tracing::warn!(error = %err, upload_id = %session.id, "failed to remove upload temp dir");
    }

    Ok(ok(
        OpenUploadResult {
            file_id,
            file: OpenFileDto::from(&record),
        },
        Some(request_id.0),
    ))
}

async fn cancel_upload(
    State(state): State<AppState>,
    Extension(context): Extension<OpenContext>,
    Path(upload_id): Path<String>,
) -> ApiResult<Response> {
    context.require(Scope::UploadsWrite)?;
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
            &open_audit_entry(
                &context,
                "upload.cancel",
                "upload",
                Some(upload_id.clone()),
                format!("Open API 取消上传：{}", session.filename),
                None,
                now,
            ),
        )
        .await
        .map_err(ApiError::from_db)?;
        tx.commit().await.map_err(ApiError::from_db)?;
    }
    let _ = state.storage.remove_upload_dir(&upload_id).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
