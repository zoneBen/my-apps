use apphub_core::crypto::{random_base64url, sha256_hex};
use apphub_core::scope::{parse_scopes, Scope};
use apphub_db::models::{ApiKeyRecord, NewApiKey};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::audit_entry;
use crate::auth::AdminContext;
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ApiKeyDto {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub scopes: Vec<Scope>,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<ApiKeyRecord> for ApiKeyDto {
    fn from(record: ApiKeyRecord) -> Self {
        let scopes = serde_json::from_str::<Vec<String>>(&record.scopes_json)
            .ok()
            .and_then(|values| parse_scopes(&values).ok())
            .unwrap_or_default();
        Self {
            id: record.id,
            name: record.name,
            key_prefix: record.key_prefix,
            scopes,
            expires_at: record.expires_at,
            last_used_at: record.last_used_at,
            revoked_at: record.revoked_at,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ApiKeyListData {
    pub items: Vec<ApiKeyDto>,
}

#[derive(Debug, Serialize)]
pub struct ApiKeyCreatedData {
    pub api_key: ApiKeyDto,
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateApiKeyBody {
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateApiKeyBody {
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/api-keys", get(list_keys).post(create_key))
        .route(
            "/api/v1/admin/api-keys/{id}",
            get(get_key).put(update_key).delete(revoke_key),
        )
}

fn validate_name(value: &str) -> ApiResult<String> {
    let name = value.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "名称不能为空且不超过 120 个字符",
            json!({ "field": "name" }),
        ));
    }
    Ok(name.to_owned())
}

fn validate_scopes(values: &[String]) -> ApiResult<Vec<Scope>> {
    if values.is_empty() {
        return Err(ApiError::validation_details(
            "至少需要一个作用域",
            json!({ "field": "scopes" }),
        ));
    }
    let mut scopes: Vec<Scope> = Vec::new();
    for raw in values {
        let scope = Scope::parse(raw.trim()).map_err(|_| {
            ApiError::validation_details(
                format!("未知的作用域：{raw}"),
                json!({ "field": "scopes", "value": raw }),
            )
        })?;
        if !scopes.contains(&scope) {
            scopes.push(scope);
        }
    }
    Ok(scopes)
}

fn validate_expiry(expires_at: Option<i64>, now: i64) -> ApiResult<Option<i64>> {
    if let Some(expires_at) = expires_at {
        if expires_at <= now {
            return Err(ApiError::validation_details(
                "expires_at 必须晚于当前时间",
                json!({ "field": "expires_at" }),
            ));
        }
    }
    Ok(expires_at)
}

async fn list_keys(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<ApiKeyListData>>> {
    let mut db = state.db.clone();
    let records = repo::api_keys::list_api_keys(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    let items = records.into_iter().map(ApiKeyDto::from).collect();
    Ok(ok(ApiKeyListData { items }, Some(request_id.0)))
}

async fn get_key(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(key_id): Path<String>,
) -> ApiResult<Json<ApiResponse<ApiKeyDto>>> {
    let mut db = state.db.clone();
    let record = repo::api_keys::get_api_key_by_id(&mut db, &key_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("API Key 不存在"))?;
    Ok(ok(ApiKeyDto::from(record), Some(request_id.0)))
}

async fn create_key(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<CreateApiKeyBody>,
) -> ApiResult<Json<ApiResponse<ApiKeyCreatedData>>> {
    let now = now_ms();
    let name = validate_name(&body.name)?;
    let scopes = validate_scopes(&body.scopes)?;
    let expires_at = validate_expiry(body.expires_at, now)?;
    let scopes_json =
        serde_json::to_string(&scopes).map_err(|_| ApiError::internal("序列化作用域失败"))?;

    let token = format!(
        "ahk_{}",
        random_base64url(32).map_err(|_| ApiError::internal("生成 API Key 失败"))?
    );
    let prefix = token
        .get(..12)
        .ok_or_else(|| ApiError::internal("生成 API Key 前缀失败"))?
        .to_owned();
    let key_hash = sha256_hex(token.as_bytes());
    let key_id = Uuid::now_v7().to_string();
    let new_key = NewApiKey {
        id: key_id.clone(),
        name: name.clone(),
        key_prefix: prefix,
        key_hash,
        scopes_json,
        expires_at,
        now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let record = repo::api_keys::create_api_key(&mut tx, &new_key)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "api_key.create",
            "api_key",
            Some(key_id.clone()),
            format!("创建 API Key：{name}"),
            Some(json!({ "scopes": scopes, "expires_at": expires_at })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    Ok(ok(
        ApiKeyCreatedData {
            api_key: ApiKeyDto::from(record),
            token,
        },
        Some(request_id.0),
    ))
}

async fn update_key(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(key_id): Path<String>,
    Json(body): Json<UpdateApiKeyBody>,
) -> ApiResult<Json<ApiResponse<ApiKeyDto>>> {
    let now = now_ms();
    let mut db = state.db.clone();
    let existing = repo::api_keys::get_api_key_by_id(&mut db, &key_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("API Key 不存在"))?;
    if existing.revoked_at.is_some() {
        return Err(ApiError::conflict("已吊销的 API Key 不能修改"));
    }
    let name = validate_name(&body.name)?;
    let scopes = validate_scopes(&body.scopes)?;
    let expires_at = validate_expiry(body.expires_at, now)?;
    let scopes_json =
        serde_json::to_string(&scopes).map_err(|_| ApiError::internal("序列化作用域失败"))?;

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::api_keys::update_api_key(&mut tx, &key_id, &name, &scopes_json, expires_at, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "api_key.update",
            "api_key",
            Some(key_id.clone()),
            format!("更新 API Key：{name}"),
            Some(json!({ "scopes": scopes, "expires_at": expires_at })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let updated = repo::api_keys::get_api_key_by_id(&mut db, &key_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取 API Key"))?;
    Ok(ok(ApiKeyDto::from(updated), Some(request_id.0)))
}

async fn revoke_key(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(key_id): Path<String>,
) -> ApiResult<Response> {
    let now = now_ms();
    let mut db = state.db.clone();
    let existing = repo::api_keys::get_api_key_by_id(&mut db, &key_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("API Key 不存在"))?;
    if existing.revoked_at.is_some() {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::api_keys::revoke_api_key(&mut tx, &key_id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "api_key.revoke",
            "api_key",
            Some(key_id.clone()),
            format!("吊销 API Key：{}", existing.name),
            Some(json!({ "key_prefix": existing.key_prefix })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
