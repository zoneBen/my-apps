use apphub_db::models::AuditFilter;
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::audit_entry;
use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ok_paginated, ApiResponse, PaginationMeta};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct SettingsData {
    pub values: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsBody {
    pub values: Map<String, Value>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct AuditQuery {
    pub actor_type: Option<String>,
    pub actor_id: Option<String>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

fn audit_filter(query: &AuditQuery, page: i64, page_size: i64) -> AuditFilter {
    AuditFilter {
        actor_type: query
            .actor_type
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        actor_id: query
            .actor_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        action: query
            .action
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        resource_type: query
            .resource_type
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        from_ms: query.from,
        to_ms: query.to,
        page,
        page_size,
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[derive(Debug, Serialize)]
pub struct AuditItemDto {
    pub id: String,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub summary: String,
    pub detail: Option<Value>,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct AuditListData {
    pub items: Vec<AuditItemDto>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/admin/settings",
            get(get_settings).put(update_settings),
        )
        .route("/api/v1/admin/audit-logs", get(list_audit_logs))
        .route("/api/v1/admin/audit-logs/export", get(export_audit_logs))
}

fn default_settings() -> Map<String, Value> {
    let mut values = Map::new();
    values.insert("site.name".to_owned(), json!("AppHub"));
    values.insert("hot.like_weight".to_owned(), json!(5.0));
    values.insert("hot.view_weight".to_owned(), json!(1.0));
    values.insert("hot.download_weight".to_owned(), json!(3.0));
    values.insert("hot.gravity".to_owned(), json!(1.5));
    values.insert("hot.recompute_interval_sec".to_owned(), json!(300));
    values
}

fn validate_setting(key: &str, value: &Value) -> ApiResult<()> {
    let invalid = |message: &str| ApiError::validation_details(message, json!({ "field": key }));
    match key {
        "site.name" => {
            let Some(name) = value.as_str() else {
                return Err(invalid("site.name 必须是字符串"));
            };
            if name.trim().is_empty() || name.chars().count() > 100 {
                return Err(invalid("site.name 不能为空且不超过 100 个字符"));
            }
        }
        "hot.like_weight" | "hot.view_weight" | "hot.download_weight" => {
            let Some(number) = value.as_f64() else {
                return Err(invalid("热度权重必须是数字"));
            };
            if !number.is_finite() || number < 0.0 {
                return Err(invalid("热度权重必须是非负有限数字"));
            }
        }
        "hot.gravity" => {
            let Some(number) = value.as_f64() else {
                return Err(invalid("hot.gravity 必须是数字"));
            };
            if !number.is_finite() || number <= 0.0 {
                return Err(invalid("hot.gravity 必须大于 0"));
            }
        }
        "hot.recompute_interval_sec" => {
            let Some(number) = value.as_i64() else {
                return Err(invalid("hot.recompute_interval_sec 必须是整数"));
            };
            if number < 30 {
                return Err(invalid("hot.recompute_interval_sec 不能小于 30"));
            }
        }
        _ => return Err(invalid("不支持的设置项")),
    }
    Ok(())
}

async fn load_settings(state: &AppState) -> ApiResult<Map<String, Value>> {
    let mut values = default_settings();
    let mut db = state.db.clone();
    let rows = repo::settings::list_settings(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    for (key, value_json) in rows {
        if values.contains_key(&key) {
            if let Ok(value) = serde_json::from_str::<Value>(&value_json) {
                if validate_setting(&key, &value).is_ok() {
                    values.insert(key, value);
                }
            }
        }
    }
    Ok(values)
}

async fn get_settings(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<SettingsData>>> {
    let values = load_settings(&state).await?;
    Ok(ok(SettingsData { values }, Some(request_id.0)))
}

async fn update_settings(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<UpdateSettingsBody>,
) -> ApiResult<Json<ApiResponse<SettingsData>>> {
    for (key, value) in &body.values {
        validate_setting(key, value)?;
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    for (key, value) in &body.values {
        repo::settings::upsert_setting(&mut tx, key, &value.to_string(), now)
            .await
            .map_err(ApiError::from_db)?;
    }
    let keys: Vec<&str> = body.values.keys().map(String::as_str).collect();
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "settings.update",
            "settings",
            None,
            format!("更新系统设置（{} 项）", keys.len()),
            Some(json!({ "keys": keys })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    let values = load_settings(&state).await?;
    Ok(ok(SettingsData { values }, Some(request_id.0)))
}

async fn list_audit_logs(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Json<ApiResponse<AuditListData>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let filter = audit_filter(&query, page, page_size);
    let mut db = state.db.clone();
    let (logs, total) = repo::audit::list_audit_logs(&mut db, &filter)
        .await
        .map_err(ApiError::from_db)?;
    let items = logs
        .into_iter()
        .map(|log| AuditItemDto {
            id: log.id,
            actor_type: log.actor_type,
            actor_id: log.actor_id,
            action: log.action,
            resource_type: log.resource_type,
            resource_id: log.resource_id,
            summary: log.summary,
            detail: log
                .detail_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok()),
            created_at: log.created_at,
        })
        .collect();
    Ok(ok_paginated(
        AuditListData { items },
        Some(request_id.0),
        PaginationMeta {
            page: page as u32,
            page_size: page_size as u32,
            total: total.max(0) as u64,
            total_pages: repo::total_pages(total, page_size) as u32,
        },
    ))
}

async fn export_audit_logs(
    State(state): State<AppState>,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Response> {
    if let (Some(from), Some(to)) = (query.from, query.to) {
        if from > to {
            return Err(ApiError::validation("开始时间不能晚于结束时间"));
        }
    }
    let filter = audit_filter(&query, 1, 100);
    let mut db = state.db.clone();
    let logs = repo::audit::list_audit_logs_export(&mut db, &filter, 10_000)
        .await
        .map_err(ApiError::from_db)?;
    let mut csv = String::from("\u{feff}id,created_at,actor_type,actor_id,action,resource_type,resource_id,summary,detail_json\n");
    for log in logs {
        let fields = [
            log.id,
            log.created_at.to_string(),
            log.actor_type,
            log.actor_id.unwrap_or_default(),
            log.action,
            log.resource_type,
            log.resource_id.unwrap_or_default(),
            log.summary,
            log.detail_json.unwrap_or_default(),
        ];
        let line = fields
            .iter()
            .map(|field| csv_escape(field))
            .collect::<Vec<_>>()
            .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut response = (StatusCode::OK, csv).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"audit-logs.csv\""),
    );
    Ok(response)
}
