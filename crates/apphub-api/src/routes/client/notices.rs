use std::collections::HashSet;

use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, State};
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;

use super::guard::{optional_device_id, optional_header, required_device_id, ClientContext};
use super::{parse_version_header, version_in_range};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::ok;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ClientNoticeDto {
    pub id: String,
    pub title: String,
    pub content_md: String,
    pub severity: String,
    pub pinned: bool,
    pub requires_ack: bool,
    pub acked: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct NoticeListData {
    pub notices: Vec<ClientNoticeDto>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/client/notices", get(list_notices))
        .route("/api/v1/client/notices/{id}/ack", post(ack_notice))
}

async fn list_notices(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let platform = optional_header(&headers, "x-platform")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);
    let channel_slug = optional_header(&headers, "x-channel")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let version = parse_version_header(optional_header(&headers, "x-app-version"));
    let device_id = optional_device_id(&headers);
    let now = now_ms();

    let mut db = state.db.clone();
    let channel_id = match channel_slug.as_deref() {
        Some(slug) => {
            let channels = repo::channels::list_channels(&mut db, &context.product_id)
                .await
                .map_err(ApiError::from_db)?;
            channels
                .into_iter()
                .find(|channel| channel.slug.eq_ignore_ascii_case(slug))
                .map(|channel| channel.id)
        }
        None => None,
    };

    let notices = repo::notices::list_active_notices(
        &mut db,
        &context.product_id,
        platform.as_deref(),
        channel_id.as_deref(),
        now,
    )
    .await
    .map_err(ApiError::from_db)?;

    let acked: HashSet<String> = match device_id.as_deref() {
        Some(device_id) => repo::notices::acked_notice_ids(&mut db, device_id)
            .await
            .map_err(ApiError::from_db)?
            .into_iter()
            .collect(),
        None => HashSet::new(),
    };

    let notices = notices
        .into_iter()
        .filter(|notice| {
            version_in_range(
                notice.min_version.as_deref(),
                notice.max_version.as_deref(),
                version.as_ref(),
            )
        })
        .map(|notice| ClientNoticeDto {
            acked: acked.contains(&notice.id),
            id: notice.id,
            title: notice.title,
            content_md: notice.content_md,
            severity: notice.severity,
            pinned: notice.pinned,
            requires_ack: notice.requires_ack,
            created_at: notice.created_at,
            updated_at: notice.updated_at,
        })
        .collect();

    let mut response = ok(NoticeListData { notices }, Some(request_id.0)).into_response();
    response.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=60"),
    );
    Ok(response)
}

async fn ack_notice(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Path(notice_id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let device_id = required_device_id(&headers)?;
    let now = now_ms();
    let mut db = state.db.clone();
    let notice = repo::notices::get_notice(&mut db, &notice_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("通知不存在"))?;

    let product_matches = notice
        .product_id
        .as_deref()
        .is_none_or(|product_id| product_id == context.product_id);
    let active_time = notice.start_at.is_none_or(|start| start <= now)
        && notice.end_at.is_none_or(|end| end > now);
    if !notice.enabled || !notice.requires_ack || !product_matches || !active_time {
        return Err(ApiError::not_found("通知不存在或无需确认"));
    }

    repo::notices::ack_notice(&mut db, &notice_id, &device_id, now)
        .await
        .map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
