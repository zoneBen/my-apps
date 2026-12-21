use apphub_core::crypto::{
    hash_password, random_base64url, sha256_hex, validate_password_policy, verify_password,
};
use apphub_core::totp::{generate_secret, otpauth_uri, verify_totp};
use apphub_db::models::{NewAdminSession, NewAudit};
use apphub_db::{now_ms, repo};
use axum::extract::{Extension, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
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
    #[serde(default)]
    pub totp_code: Option<String>,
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

#[derive(Debug, Serialize)]
pub struct MfaStatusData {
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct MfaSetupData {
    pub secret: String,
    pub otpauth_uri: String,
}

#[derive(Debug, Deserialize)]
pub struct MfaEnableBody {
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct MfaDisableBody {
    pub password: String,
}

pub fn public_router() -> Router<AppState> {
    Router::new().route("/api/v1/admin/auth/login", post(login))
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/auth/me", get(me))
        .route("/api/v1/admin/auth/logout", post(logout))
        .route("/api/v1/admin/auth/password", put(change_password))
        .route("/api/v1/admin/auth/mfa", get(mfa_status))
        .route("/api/v1/admin/auth/mfa/setup", post(setup_mfa))
        .route("/api/v1/admin/auth/mfa/enable", post(enable_mfa))
        .route("/api/v1/admin/auth/mfa/disable", post(disable_mfa))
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

async fn register_login_failure(
    state: &AppState,
    headers: &HeaderMap,
    username: &str,
    admin_id: Option<&str>,
    reason: &str,
    code: &'static str,
    message: &'static str,
) -> ApiError {
    let key = ip_key(headers);
    let now = now_ms();
    let locked = {
        let mut limiter = state
            .login_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        limiter.record_failure(&key, now)
    };
    let mut db = state.db.clone();
    let _ = repo::audit::insert_audit(
        &mut db,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "system".to_owned(),
            actor_id: admin_id.map(str::to_owned),
            action: "auth.login_failed".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: admin_id.map(str::to_owned),
            summary: format!("管理员登录失败：{username}"),
            detail_json: Some(json!({ "username": username, "reason": reason }).to_string()),
            ip_hash: optional_ip_key(headers),
            created_at: now,
        },
    )
    .await;
    if locked {
        ApiError::rate_limited("登录失败次数过多，请 15 分钟后再试")
    } else {
        ApiError::new(StatusCode::UNAUTHORIZED, code, message)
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
    let Some(admin) = admin else {
        return Err(register_login_failure(
            &state,
            &headers,
            &username,
            None,
            "invalid_credentials",
            "UNAUTHORIZED",
            "用户名或密码错误",
        )
        .await);
    };

    let valid = verify_password(&body.password, &admin.password_hash)
        .map_err(|_| ApiError::internal("密码校验失败"))?;
    if !valid {
        return Err(register_login_failure(
            &state,
            &headers,
            &username,
            Some(&admin.id),
            "invalid_credentials",
            "UNAUTHORIZED",
            "用户名或密码错误",
        )
        .await);
    }

    if admin.totp_enabled {
        let secret = admin.totp_secret.as_deref().unwrap_or("");
        let code = body.totp_code.as_deref().map(str::trim).unwrap_or("");
        if code.is_empty() {
            return Err(register_login_failure(
                &state,
                &headers,
                &username,
                Some(&admin.id),
                "mfa_required",
                "MFA_REQUIRED",
                "请输入动态验证码",
            )
            .await);
        }
        if !verify_totp(secret, code, now) {
            return Err(register_login_failure(
                &state,
                &headers,
                &username,
                Some(&admin.id),
                "mfa_invalid",
                "MFA_INVALID",
                "动态验证码错误",
            )
            .await);
        }
    }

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
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(admin.id.clone()),
            action: "auth.login".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: Some(admin.id.clone()),
            summary: format!("管理员 {} 登录", admin.username),
            detail_json: Some(json!({ "mfa": admin.totp_enabled }).to_string()),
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

async fn load_admin(state: &AppState, admin_id: &str) -> ApiResult<apphub_db::models::AdminUser> {
    let mut db = state.db.clone();
    repo::auth::get_admin_by_id(&mut db, admin_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::unauthorized("管理员不存在"))
}

async fn mfa_status(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<MfaStatusData>>> {
    let admin = load_admin(&state, &context.admin_id).await?;
    Ok(ok(
        MfaStatusData {
            enabled: admin.totp_enabled,
        },
        Some(request_id.0),
    ))
}

async fn setup_mfa(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<MfaSetupData>>> {
    let admin = load_admin(&state, &context.admin_id).await?;
    if admin.totp_enabled {
        return Err(ApiError::conflict("已开启 MFA，请先关闭后再重新设置"));
    }
    let secret = generate_secret().map_err(|_| ApiError::internal("生成 MFA 密钥失败"))?;
    let mut db = state.db.clone();
    repo::auth::set_admin_totp(&mut db, &admin.id, Some(&secret), false, now_ms())
        .await
        .map_err(ApiError::from_db)?;
    let otpauth_uri = otpauth_uri("AppHub", &admin.username, &secret);
    Ok(ok(
        MfaSetupData {
            secret,
            otpauth_uri,
        },
        Some(request_id.0),
    ))
}

async fn enable_mfa(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<MfaEnableBody>,
) -> ApiResult<Json<ApiResponse<MfaStatusData>>> {
    let admin = load_admin(&state, &context.admin_id).await?;
    if admin.totp_enabled {
        return Ok(ok(MfaStatusData { enabled: true }, Some(request_id.0)));
    }
    let secret = admin
        .totp_secret
        .as_deref()
        .ok_or_else(|| ApiError::validation("请先开始设置 MFA"))?;
    let now = now_ms();
    if !verify_totp(secret, &body.code, now) {
        return Err(ApiError::validation_details(
            "动态验证码错误",
            json!({ "field": "code" }),
        ));
    }
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::auth::set_admin_totp(&mut tx, &admin.id, Some(secret), true, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(admin.id.clone()),
            action: "auth.mfa.enable".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: Some(admin.id.clone()),
            summary: "启用管理员 MFA".to_owned(),
            detail_json: None,
            ip_hash: optional_ip_key(&headers),
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(MfaStatusData { enabled: true }, Some(request_id.0)))
}

async fn disable_mfa(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    headers: HeaderMap,
    Json(body): Json<MfaDisableBody>,
) -> ApiResult<Json<ApiResponse<MfaStatusData>>> {
    let admin = load_admin(&state, &context.admin_id).await?;
    let valid = verify_password(&body.password, &admin.password_hash)
        .map_err(|_| ApiError::internal("密码校验失败"))?;
    if !valid {
        return Err(ApiError::validation("当前密码不正确"));
    }
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::auth::set_admin_totp(&mut tx, &admin.id, None, false, now)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &NewAudit {
            id: Uuid::now_v7().to_string(),
            actor_type: "admin".to_owned(),
            actor_id: Some(admin.id.clone()),
            action: "auth.mfa.disable".to_owned(),
            resource_type: "admin".to_owned(),
            resource_id: Some(admin.id.clone()),
            summary: "关闭管理员 MFA".to_owned(),
            detail_json: None,
            ip_hash: optional_ip_key(&headers),
            created_at: now,
        },
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(MfaStatusData { enabled: false }, Some(request_id.0)))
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
    let same = verify_password(&body.new_password, &admin.password_hash)
        .map_err(|_| ApiError::internal("密码校验失败"))?;
    if same {
        return Err(ApiError::validation("新密码不能与当前密码相同"));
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
        &NewAudit {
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
