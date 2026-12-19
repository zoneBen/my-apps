use apphub_core::crypto::{
    hash_password, random_base64url, sha256_hex, validate_password_policy, verify_password,
};
use apphub_db::models::NewAdminSession;
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::{
    clear_session_cookie, ip_key, optional_ip_key, origin_matches_host, session_cookie, user_agent,
    AdminContext,
};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::{ok, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AdminInfo {
    pub id: String,
    pub username: String,
}

#[derive(Debug, Serialize)]
pub struct AuthData {
    pub admin: AdminInfo,
    pub csrf_token: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordBody {
    pub current_password: String,
    pub new_password: String,
}

pub fn public_router() -> Router<AppState> {
    Router::new().route("/api/v1/admin/auth/login", post(login))
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/auth/me", get(me))
        .route("/api/v1/admin/auth/logout", post(logout))
        .route("/api/v1/admin/auth/password", put(change_password))
}

fn attach_cookie(mut response: Response, cookie: String) -> Response {
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

async fn login(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<LoginBody>,
) -> Response {
    match login_inner(state, headers, body).await {
        Ok((data, cookie)) => attach_cookie(ok(data, Some(request_id.0)).into_response(), cookie),
        Err(err) => err.respond(&request_id.0),
    }
}

async fn login_inner(
    state: AppState,
    headers: HeaderMap,
    body: LoginBody,
) -> ApiResult<(AuthData, String)> {
    if !origin_matches_host(&headers) {
        return Err(ApiError::csrf_invalid());
    }
    let username = body.username.trim().to_owned();
    if username.is_empty() || body.password.is_empty() {
        return Err(ApiError::validation("请输入用户名和密码"));
    }

    let limiter_key = ip_key(&headers);
    let now = now_ms();
    {
        let mut limiter = state
            .login_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if limiter.is_locked(&limiter_key, now) {
            return Err(ApiError::rate_limited("登录失败次数过多，请 15 分钟后再试"));
        }
    }

    let mut db = state.db.clone();
    let admin = repo::auth::get_admin_by_username(&mut db, &username)
        .await
        .map_err(ApiError::from_db)?;

    let valid = match admin.as_ref() {
        Some(admin) => verify_password(&body.password, &admin.password_hash)
            .map_err(|_| ApiError::internal("密码校验失败"))?,
        None => false,
    };
    let Some(admin) = admin.filter(|_| valid) else {
        let mut limiter = state
            .login_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        limiter.record_failure(&limiter_key, now);
        return Err(ApiError::unauthorized("用户名或密码错误"));
    };

    {
        let mut limiter = state
            .login_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        limiter.reset(&limiter_key);
    }

    let token = random_base64url(32).map_err(|_| ApiError::internal("生成会话令牌失败"))?;
    let session_id = sha256_hex(token.as_bytes());
    let csrf_token = random_base64url(32).map_err(|_| ApiError::internal("生成 CSRF 令牌失败"))?;
    let max_age_secs = state.session_ttl_hours.max(1) * 3600;
    let expires_at = now + max_age_secs * 1000;

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::auth::create_session(
        &mut tx,
        &NewAdminSession {
            id: session_id,
            admin_id: admin.id.clone(),
            csrf_token: csrf_token.clone(),
            ip_hash: optional_ip_key(&headers),
            user_agent: user_agent(&headers),
            created_at: now,
            expires_at,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    repo::auth::touch_admin_login(&mut tx, &admin.id, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &apphub_db::models::NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(admin.id.clone()),
            action: "auth.login".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: Some(admin.id.clone()),
            summary: format!("管理员 {} 登录", admin.username),
            detail_json: None,
            ip_hash: optional_ip_key(&headers),
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let cookie = session_cookie(&token, max_age_secs, state.cookie_secure);
    Ok((
        AuthData {
            admin: AdminInfo {
                id: admin.id,
                username: admin.username,
            },
            csrf_token,
        },
        cookie,
    ))
}

async fn me(
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
) -> Json<ApiResponse<AuthData>> {
    ok(
        AuthData {
            admin: AdminInfo {
                id: context.admin_id,
                username: context.username,
            },
            csrf_token: context.csrf_token,
        },
        Some(request_id.0),
    )
}

async fn logout(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
) -> Response {
    let mut db = state.db.clone();
    if let Err(err) = repo::auth::delete_session(&mut db, &context.session_id).await {
        return ApiError::from_db(err).respond(&request_id.0);
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    response = attach_cookie(response, clear_session_cookie(state.cookie_secure));
    response
}

async fn change_password(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordBody>,
) -> Response {
    match change_password_inner(state, context, headers, body).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => err.respond(&request_id.0),
    }
}

async fn change_password_inner(
    state: AppState,
    context: AdminContext,
    headers: HeaderMap,
    body: ChangePasswordBody,
) -> ApiResult<()> {
    if let Err(err) = validate_password_policy(&body.new_password) {
        return Err(ApiError::validation(err.to_string()));
    }
    let mut db = state.db.clone();
    let admin = repo::auth::get_admin_by_id(&mut db, &context.admin_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::unauthorized("管理员不存在"))?;
    let valid = verify_password(&body.current_password, &admin.password_hash)
        .map_err(|_| ApiError::internal("密码校验失败"))?;
    if !valid {
        return Err(ApiError::validation("当前密码不正确"));
    }

    let new_hash =
        hash_password(&body.new_password).map_err(|_| ApiError::internal("密码加密失败"))?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::auth::update_admin_password(&mut tx, &admin.id, &new_hash, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::auth::delete_other_sessions(&mut tx, &admin.id, &context.session_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &apphub_db::models::NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(admin.id.clone()),
            action: "auth.password.change".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: Some(admin.id.clone()),
            summary: "修改管理员密码".to_owned(),
            detail_json: None,
            ip_hash: optional_ip_key(&headers),
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(())
}
