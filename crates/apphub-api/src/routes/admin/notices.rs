use apphub_core::model::NoticeSeverity;
use apphub_db::models::{NewNotice, Notice, UpdateNoticeRow};
use apphub_db::{now_ms, repo, Database};
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{audit_entry, validate_targeting, Targeting};
use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct NoticeBody {
    pub title: String,
    pub content_md: String,
    pub severity: String,
    pub product_id: Option<String>,
    pub platform: Option<String>,
    pub channel_id: Option<String>,
    pub min_version: Option<String>,
    pub max_version: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
    pub pinned: Option<bool>,
    pub requires_ack: Option<bool>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct NoticeListData {
    pub items: Vec<Notice>,
}

struct ValidatedNotice {
    targeting: Targeting,
    title: String,
    content_md: String,
    severity: String,
    pinned: bool,
    requires_ack: bool,
    enabled: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/admin/notices",
            get(list_notices).post(create_notice),
        )
        .route(
            "/api/v1/admin/notices/{id}",
            get(get_notice).put(update_notice).delete(delete_notice),
        )
}

async fn validate_notice_body(db: &mut Database, body: NoticeBody) -> ApiResult<ValidatedNotice> {
    let title = body.title.trim().to_owned();
    if title.is_empty() || title.chars().count() > 200 || title.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "标题不能为空且不超过 200 个字符",
            json!({ "field": "title" }),
        ));
    }
    if body.content_md.trim().is_empty() || body.content_md.chars().count() > 100_000 {
        return Err(ApiError::validation_details(
            "通知内容不能为空且不超过 100000 个字符",
            json!({ "field": "content_md" }),
        ));
    }
    let severity = NoticeSeverity::parse(body.severity.trim())
        .map(|severity| severity.as_str().to_owned())
        .map_err(|_| {
            ApiError::validation_details(
                "severity 只能是 info、warning 或 critical",
                json!({ "field": "severity" }),
            )
        })?;

    let targeting = validate_targeting(
        db,
        body.product_id,
        body.platform,
        body.channel_id,
        body.min_version,
        body.max_version,
        body.start_at,
        body.end_at,
    )
    .await?;

    Ok(ValidatedNotice {
        targeting,
        title,
        content_md: body.content_md,
        severity,
        pinned: body.pinned.unwrap_or(false),
        requires_ack: body.requires_ack.unwrap_or(false),
        enabled: body.enabled.unwrap_or(true),
    })
}

async fn list_notices(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<NoticeListData>>> {
    let mut db = state.db.clone();
    let items = repo::notices::list_notices(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(NoticeListData { items }, Some(request_id.0)))
}

async fn get_notice(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(notice_id): Path<String>,
) -> ApiResult<Json<ApiResponse<Notice>>> {
    let mut db = state.db.clone();
    let notice = repo::notices::get_notice(&mut db, &notice_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通知不存在"))?;
    Ok(ok(notice, Some(request_id.0)))
}

async fn create_notice(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<NoticeBody>,
) -> ApiResult<Json<ApiResponse<Notice>>> {
    let mut db = state.db.clone();
    let validated = validate_notice_body(&mut db, body).await?;
    let now = now_ms();
    let notice_id = Uuid::now_v7().to_string();
    let new_notice = NewNotice {
        id: notice_id.clone(),
        title: validated.title.clone(),
        content_md: validated.content_md.clone(),
        severity: validated.severity.clone(),
        product_id: validated.targeting.product_id.clone(),
        platform: validated.targeting.platform.clone(),
        channel_id: validated.targeting.channel_id.clone(),
        min_version: validated.targeting.min_version.clone(),
        max_version: validated.targeting.max_version.clone(),
        start_at: validated.targeting.start_at,
        end_at: validated.targeting.end_at,
        pinned: validated.pinned,
        requires_ack: validated.requires_ack,
        enabled: validated.enabled,
        now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let notice = repo::notices::create_notice(&mut tx, &new_notice)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "notice.create",
            "notice",
            Some(notice_id),
            format!("创建安全通知：{}", validated.title),
            Some(json!({ "severity": validated.severity })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(notice, Some(request_id.0)))
}

async fn update_notice(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(notice_id): Path<String>,
    Json(body): Json<NoticeBody>,
) -> ApiResult<Json<ApiResponse<Notice>>> {
    let mut db = state.db.clone();
    let existing = repo::notices::get_notice(&mut db, &notice_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通知不存在"))?;
    let validated = validate_notice_body(&mut db, body).await?;
    let now = now_ms();
    let row = UpdateNoticeRow {
        title: validated.title.clone(),
        content_md: validated.content_md.clone(),
        severity: validated.severity.clone(),
        product_id: validated.targeting.product_id.clone(),
        platform: validated.targeting.platform.clone(),
        channel_id: validated.targeting.channel_id.clone(),
        min_version: validated.targeting.min_version.clone(),
        max_version: validated.targeting.max_version.clone(),
        start_at: validated.targeting.start_at,
        end_at: validated.targeting.end_at,
        pinned: validated.pinned,
        requires_ack: validated.requires_ack,
        enabled: validated.enabled,
        updated_at: now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::notices::update_notice(&mut tx, &notice_id, &row)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "notice.update",
            "notice",
            Some(notice_id.clone()),
            format!("更新安全通知：{}", validated.title),
            Some(json!({ "previous_title": existing.title })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let notice = repo::notices::get_notice(&mut db, &notice_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取通知"))?;
    Ok(ok(notice, Some(request_id.0)))
}

async fn delete_notice(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(notice_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let existing = repo::notices::get_notice(&mut db, &notice_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通知不存在"))?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::notices::delete_notice(&mut tx, &notice_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "notice.delete",
            "notice",
            Some(notice_id),
            format!("删除安全通知：{}", existing.title),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
