use apphub_db::models::{NewSplashAd, SplashAd, UpdateSplashAdRow};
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
pub struct AdBody {
    pub name: String,
    pub product_id: Option<String>,
    pub platform: Option<String>,
    pub channel_id: Option<String>,
    pub min_version: Option<String>,
    pub max_version: Option<String>,
    pub media_type: String,
    pub media_file_id: String,
    pub click_url: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
    pub weight: Option<i64>,
    pub priority: Option<i64>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AdListData {
    pub items: Vec<SplashAd>,
}

struct ValidatedAd {
    targeting: Targeting,
    name: String,
    media_type: String,
    media_file_id: String,
    click_url: Option<String>,
    weight: i64,
    priority: i64,
    enabled: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/splash-ads", get(list_ads).post(create_ad))
        .route(
            "/api/v1/admin/splash-ads/{id}",
            get(get_ad).put(update_ad).delete(delete_ad),
        )
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
}

async fn validate_ad_body(db: &mut Database, body: AdBody) -> ApiResult<ValidatedAd> {
    let name = body.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(ApiError::validation_details(
            "名称不能为空且不超过 120 个字符",
            json!({ "field": "name" }),
        ));
    }

    let media_type = body.media_type.trim().to_ascii_lowercase();
    if !matches!(media_type.as_str(), "image" | "video") {
        return Err(ApiError::validation_details(
            "media_type 只能是 image 或 video",
            json!({ "field": "media_type" }),
        ));
    }

    let media_file_id = body.media_file_id.trim().to_owned();
    if media_file_id.is_empty() {
        return Err(ApiError::validation_details(
            "请上传并选择广告媒体文件",
            json!({ "field": "media_file_id" }),
        ));
    }
    let file = repo::files::get_file(db, &media_file_id)
        .await
        .map_err(ApiError::from_db)?;
    if file.is_none() {
        return Err(ApiError::validation_details(
            "广告媒体文件不存在",
            json!({ "field": "media_file_id" }),
        ));
    }

    let click_url = clean_optional(body.click_url);
    if let Some(url) = click_url.as_deref() {
        let allowed = url.starts_with("http://") || url.starts_with("https://");
        if !allowed
            || url.len() > 2048
            || url.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        {
            return Err(ApiError::validation_details(
                "click_url 必须是合法的 http/https 链接",
                json!({ "field": "click_url" }),
            ));
        }
    }

    let weight = body.weight.unwrap_or(100);
    if !(1..=10_000).contains(&weight) {
        return Err(ApiError::validation_details(
            "weight 必须在 1 到 10000 之间",
            json!({ "field": "weight" }),
        ));
    }
    let priority = body.priority.unwrap_or(0);
    let enabled = body.enabled.unwrap_or(true);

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

    Ok(ValidatedAd {
        targeting,
        name,
        media_type,
        media_file_id,
        click_url,
        weight,
        priority,
        enabled,
    })
}

async fn list_ads(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> ApiResult<Json<ApiResponse<AdListData>>> {
    let mut db = state.db.clone();
    let items = repo::ads::list_ads(&mut db)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ok(AdListData { items }, Some(request_id.0)))
}

async fn get_ad(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    Path(ad_id): Path<String>,
) -> ApiResult<Json<ApiResponse<SplashAd>>> {
    let mut db = state.db.clone();
    let ad = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("广告不存在"))?;
    Ok(ok(ad, Some(request_id.0)))
}

async fn create_ad(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Json(body): Json<AdBody>,
) -> ApiResult<Json<ApiResponse<SplashAd>>> {
    let mut db = state.db.clone();
    let validated = validate_ad_body(&mut db, body).await?;
    let now = now_ms();
    let ad_id = Uuid::now_v7().to_string();
    let new_ad = NewSplashAd {
        id: ad_id.clone(),
        name: validated.name.clone(),
        product_id: validated.targeting.product_id.clone(),
        platform: validated.targeting.platform.clone(),
        channel_id: validated.targeting.channel_id.clone(),
        min_version: validated.targeting.min_version.clone(),
        max_version: validated.targeting.max_version.clone(),
        media_type: validated.media_type.clone(),
        media_file_id: validated.media_file_id.clone(),
        click_url: validated.click_url.clone(),
        start_at: validated.targeting.start_at,
        end_at: validated.targeting.end_at,
        weight: validated.weight,
        priority: validated.priority,
        enabled: validated.enabled,
        now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    let ad = repo::ads::create_ad(&mut tx, &new_ad)
        .await
        .map_err(ApiError::from_db)?;
    if validated.enabled {
        repo::files::mark_files_public(&mut tx, &[validated.media_file_id], now)
            .await
            .map_err(ApiError::from_db)?;
    }
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "splash_ad.create",
            "splash_ad",
            Some(ad_id),
            format!("创建开屏广告：{}", validated.name),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(ok(ad, Some(request_id.0)))
}

async fn update_ad(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Extension(request_id): Extension<RequestId>,
    Path(ad_id): Path<String>,
    Json(body): Json<AdBody>,
) -> ApiResult<Json<ApiResponse<SplashAd>>> {
    let mut db = state.db.clone();
    let existing = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("广告不存在"))?;
    let validated = validate_ad_body(&mut db, body).await?;
    let now = now_ms();
    let row = UpdateSplashAdRow {
        name: validated.name.clone(),
        product_id: validated.targeting.product_id.clone(),
        platform: validated.targeting.platform.clone(),
        channel_id: validated.targeting.channel_id.clone(),
        min_version: validated.targeting.min_version.clone(),
        max_version: validated.targeting.max_version.clone(),
        media_type: validated.media_type.clone(),
        media_file_id: validated.media_file_id.clone(),
        click_url: validated.click_url.clone(),
        start_at: validated.targeting.start_at,
        end_at: validated.targeting.end_at,
        weight: validated.weight,
        priority: validated.priority,
        enabled: validated.enabled,
        updated_at: now,
    };

    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::ads::update_ad(&mut tx, &ad_id, &row)
        .await
        .map_err(ApiError::from_db)?;
    if validated.enabled {
        repo::files::mark_files_public(&mut tx, &[validated.media_file_id], now)
            .await
            .map_err(ApiError::from_db)?;
    }
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "splash_ad.update",
            "splash_ad",
            Some(ad_id.clone()),
            format!("更新开屏广告：{}", validated.name),
            Some(json!({ "previous_media_file_id": existing.media_file_id })),
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;

    let ad = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::internal("更新后无法读取广告"))?;
    Ok(ok(ad, Some(request_id.0)))
}

async fn delete_ad(
    State(state): State<AppState>,
    Extension(context): Extension<AdminContext>,
    Path(ad_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let existing = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?
        .ok_or_else(|| ApiError::not_found("广告不存在"))?;
    let now = now_ms();
    let mut tx = state.db.begin().await.map_err(ApiError::from_db)?;
    repo::ads::delete_ad(&mut tx, &ad_id)
        .await
        .map_err(ApiError::from_db)?;
    repo::audit::insert_audit(
        &mut tx,
        &audit_entry(
            &context,
            "splash_ad.delete",
            "splash_ad",
            Some(ad_id),
            format!("删除开屏广告：{}", existing.name),
            None,
            now,
        ),
    )
    .await
    .map_err(ApiError::from_db)?;
    tx.commit().await.map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
