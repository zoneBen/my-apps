//! Open API for AI assistants, CI and automation scripts.
//!
//! Authentication uses scoped API keys (`Authorization: Bearer ahk_*`).
//! Unsafe requests may carry `Idempotency-Key` for safe retries.

pub mod metrics;
pub mod openapi;
pub mod products;
pub mod releases;
pub mod uploads;

use apphub_core::crypto::sha256_hex;
use apphub_core::scope::{parse_scopes, Scope};
use apphub_db::models::NewAudit;
use apphub_db::{now_ms, repo};
use axum::body::{to_bytes, Body};
use axum::extract::{DefaultBodyLimit, Extension, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde::Serialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::rate_limit::enforce_bucket;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

const IDEMPOTENCY_TTL_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone)]
pub struct OpenContext {
    pub key_id: String,
    pub key_name: String,
    pub key_prefix: String,
    pub scopes: Vec<Scope>,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct MeData {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub scopes: Vec<Scope>,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
}

async fn me(
    Extension(context): Extension<OpenContext>,
    Extension(request_id): Extension<RequestId>,
) -> axum::Json<ApiResponse<MeData>> {
    ok(
        MeData {
            id: context.key_id,
            name: context.key_name,
            key_prefix: context.key_prefix,
            scopes: context.scopes,
            expires_at: context.expires_at,
            last_used_at: context.last_used_at,
        },
        Some(request_id.0),
    )
}

impl OpenContext {
    pub fn has(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    pub fn require(&self, scope: Scope) -> ApiResult<()> {
        if self.has(scope) {
            Ok(())
        } else {
            Err(forbidden_scope(scope))
        }
    }
}

pub(crate) fn forbidden_scope(scope: Scope) -> ApiError {
    ApiError {
        details: Some(json!({ "required_scope": scope.as_str() })),
        ..ApiError::new(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            format!("缺少所需作用域：{}", scope.as_str()),
        )
    }
}

pub(crate) fn open_audit_entry(
    context: &OpenContext,
    action: &str,
    resource_type: &str,
    resource_id: Option<String>,
    summary: impl Into<String>,
    detail: Option<Value>,
    now: i64,
) -> NewAudit {
    NewAudit {
        id: Uuid::now_v7().to_string(),
        actor_type: "api_key".to_owned(),
        actor_id: Some(context.key_id.clone()),
        action: action.to_owned(),
        resource_type: resource_type.to_owned(),
        resource_id,
        summary: summary.into(),
        detail_json: detail.map(|value| value.to_string()),
        ip_hash: None,
        created_at: now,
    }
}

fn unauthorized() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "UNAUTHORIZED",
        "无效、已过期或已吊销的 API Key",
    )
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.len() > 12
        && token.starts_with("ahk_")
        && token.bytes().all(|byte| byte.is_ascii_graphic())
    {
        Some(token)
    } else {
        None
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Bearer API key authentication, scope loading and per-key rate limiting.
pub async fn open_guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let Some(token) = bearer_token(req.headers()).map(str::to_owned) else {
        return unauthorized().into_response();
    };
    let Some(prefix) = token.get(..12) else {
        return unauthorized().into_response();
    };

    let mut db = state.db.clone();
    let record = match repo::api_keys::get_api_key_by_prefix(&mut db, prefix).await {
        Ok(Some(record)) => record,
        Ok(None) => return unauthorized().into_response(),
        Err(err) => return ApiError::from_db(err).into_response(),
    };

    let now = now_ms();
    if record.revoked_at.is_some() || record.expires_at.is_some_and(|expires| expires <= now) {
        return unauthorized().into_response();
    }
    let provided_hash = sha256_hex(token.as_bytes());
    if !constant_time_eq(provided_hash.as_bytes(), record.key_hash.as_bytes()) {
        return unauthorized().into_response();
    }

    let scopes = match serde_json::from_str::<Vec<String>>(&record.scopes_json)
        .ok()
        .and_then(|values| parse_scopes(&values).ok())
    {
        Some(scopes) => scopes,
        None => return ApiError::internal("API Key 作用域配置损坏").into_response(),
    };

    let path = req.uri().path().to_owned();
    let (suffix, limit) = if path.contains("/chunks/") {
        ("chunk", 600)
    } else {
        ("api", 60)
    };
    let bucket = format!("open:{}:{suffix}", record.id);
    if let Err(err) = enforce_bucket(&state, &bucket, limit, 60_000) {
        return err.into_response();
    }

    if record.last_used_at.is_none_or(|last| now - last > 60_000) {
        let ip_hash = crate::auth::optional_ip_key(req.headers());
        let _ = repo::api_keys::touch_api_key(&mut db, &record.id, now, ip_hash).await;
    }

    req.extensions_mut().insert(OpenContext {
        key_id: record.id,
        key_name: record.name,
        key_prefix: record.key_prefix,
        scopes,
        expires_at: record.expires_at,
        last_used_at: record.last_used_at,
    });
    next.run(req).await
}

/// Replay successful responses for repeated `Idempotency-Key` requests.
pub async fn open_idempotency(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let Some(idempotency_key) = req
        .headers()
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
    else {
        return next.run(req).await;
    };
    if !matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        return next.run(req).await;
    }
    if idempotency_key.len() < 8
        || idempotency_key.len() > 128
        || !idempotency_key.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return ApiError {
            details: Some(json!({ "field": "Idempotency-Key" })),
            ..ApiError::validation("Idempotency-Key 长度必须为 8-128 个可见字符")
        }
        .into_response();
    }
    let Some(context) = req.extensions().get::<OpenContext>().cloned() else {
        return next.run(req).await;
    };

    let method = req.method().as_str().to_owned();
    let path = req.uri().path().to_owned();
    let actor = format!("api_key:{}", context.key_id);
    let (parts, body) = req.into_parts();
    let body_bytes = match to_bytes(body, 4 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => return ApiError::payload_too_large("请求体过大").into_response(),
    };
    let request_hash = sha256_hex(&body_bytes);

    let mut db = state.db.clone();
    match repo::idempotency::get_record(&mut db, &actor, &idempotency_key, &method, &path).await {
        Ok(Some(record)) if record.expires_at > now_ms() => {
            if record.request_hash != request_hash {
                return ApiError {
                    details: Some(json!({ "idempotency_key": idempotency_key })),
                    ..ApiError::new(
                        StatusCode::CONFLICT,
                        "IDEMPOTENCY_CONFLICT",
                        "相同的 Idempotency-Key 对应不同的请求内容",
                    )
                }
                .into_response();
            }
            let status = StatusCode::from_u16(record.response_status.clamp(100, 599) as u16)
                .unwrap_or(StatusCode::OK);
            return Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(record.response_body))
                .unwrap_or_else(|_| ApiError::internal("重放幂等响应失败").into_response());
        }
        Ok(_) => {}
        Err(err) => tracing::warn!(error = %err, "idempotency lookup failed"),
    }

    let request = Request::from_parts(parts, Body::from(body_bytes));
    let response = next.run(request).await;
    let status = response.status();
    if !status.is_success() {
        return response;
    }
    let (response_parts, response_body) = response.into_parts();
    let response_bytes = match to_bytes(response_body, 8 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => return ApiError::internal("幂等响应过大").into_response(),
    };
    let now = now_ms();
    let body_text = String::from_utf8_lossy(&response_bytes).to_string();
    if let Err(err) = repo::idempotency::store_record(
        &mut db,
        &actor,
        &idempotency_key,
        &method,
        &path,
        &request_hash,
        status.as_u16() as i64,
        &body_text,
        now,
        now + IDEMPOTENCY_TTL_MS,
    )
    .await
    {
        tracing::warn!(error = %err, "failed to store idempotency record");
    }
    Response::from_parts(response_parts, Body::from(response_bytes))
}

pub fn router(state: AppState) -> Router<AppState> {
    let max_multipart = state.upload_multipart_max_bytes.max(1) as usize;
    let multipart_route = Router::new()
        .route("/api/v1/open/uploads", post(uploads::upload_one_shot))
        .layer(DefaultBodyLimit::max(max_multipart));

    let protected = Router::new()
        .route("/api/v1/open/me", axum::routing::get(me))
        .merge(products::router())
        .merge(releases::router())
        .merge(uploads::router())
        .merge(metrics::router())
        .merge(multipart_route)
        .route_layer(from_fn_with_state(state.clone(), open_idempotency))
        .route_layer(from_fn_with_state(state, open_guard));

    Router::new().merge(openapi::router()).merge(protected)
}
