use apphub_db::models::SplashAd;
use apphub_db::{now_ms, repo};
use axum::body::Body;
use axum::extract::{Extension, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, LOCATION};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::guard::{optional_header, ClientContext};
use super::{parse_version_header, public_file_url, version_in_range};
use crate::error::{ApiError, ApiResult};
use crate::middleware::RequestId;
use crate::response::ok;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct AdQuery {
    pub platform: Option<String>,
    pub channel: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ClientAdDto {
    pub id: String,
    pub media_type: String,
    pub media_url: String,
    pub click_url: Option<String>,
    pub impression_url: String,
    pub display_seconds: i64,
}

#[derive(Debug, Serialize)]
pub struct AdData {
    pub ad: Option<ClientAdDto>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/client/splash-ad", get(get_splash_ad))
        .route(
            "/api/v1/client/splash-ad/{id}/impression",
            post(record_impression),
        )
        .route("/api/v1/client/splash-ad/{id}/click", get(record_click))
}

fn effective_value(query: &str, header: Option<&str>) -> Option<String> {
    let value = if query.trim().is_empty() {
        header.unwrap_or("")
    } else {
        query
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_ascii_lowercase())
    }
}

fn with_cache_header(response: Response) -> Response {
    let mut response = response;
    response.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=60"),
    );
    response
}

async fn get_splash_ad(
    State(state): State<AppState>,
    Extension(context): Extension<ClientContext>,
    Extension(request_id): Extension<RequestId>,
    Query(query): Query<AdQuery>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let platform = effective_value(
        query.platform.as_deref().unwrap_or(""),
        optional_header(&headers, "x-platform"),
    );
    let channel_slug = effective_value(
        query.channel.as_deref().unwrap_or(""),
        optional_header(&headers, "x-channel"),
    );
    let version = parse_version_header(
        query
            .version
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| optional_header(&headers, "x-app-version")),
    );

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

    let now = now_ms();
    let ads = repo::ads::list_active_ads(
        &mut db,
        &context.product_id,
        platform.as_deref(),
        channel_id.as_deref(),
        now,
    )
    .await
    .map_err(ApiError::from_db)?;
    let matching: Vec<SplashAd> = ads
        .into_iter()
        .filter(|ad| {
            version_in_range(
                ad.min_version.as_deref(),
                ad.max_version.as_deref(),
                version.as_ref(),
            )
        })
        .collect();

    let Some(max_priority) = matching.iter().map(|ad| ad.priority).max() else {
        let response = ok(AdData { ad: None }, Some(request_id.0)).into_response();
        return Ok(with_cache_header(response));
    };
    let pool: Vec<&SplashAd> = matching
        .iter()
        .filter(|ad| ad.priority == max_priority)
        .collect();
    let total_weight: u64 = pool.iter().map(|ad| ad.weight.max(1) as u64).sum();
    let random_bytes = Uuid::new_v4().into_bytes();
    let mut pick = u64::from(u32::from_le_bytes([
        random_bytes[0],
        random_bytes[1],
        random_bytes[2],
        random_bytes[3],
    ])) % total_weight.max(1);
    let mut chosen = pool[0];
    for ad in &pool {
        let weight = ad.weight.max(1) as u64;
        if pick < weight {
            chosen = ad;
            break;
        }
        pick -= weight;
    }

    let ad = ClientAdDto {
        id: chosen.id.clone(),
        media_type: chosen.media_type.clone(),
        media_url: public_file_url(&state, &chosen.media_file_id),
        click_url: chosen
            .click_url
            .as_ref()
            .map(|_| format!("/api/v1/client/splash-ad/{}/click", chosen.id)),
        impression_url: format!("/api/v1/client/splash-ad/{}/impression", chosen.id),
        display_seconds: 3,
    };
    let response = ok(AdData { ad: Some(ad) }, Some(request_id.0)).into_response();
    Ok(with_cache_header(response))
}

async fn record_impression(
    State(state): State<AppState>,
    Extension(_context): Extension<ClientContext>,
    Path(ad_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let ad = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?;
    if ad.is_none() {
        return Err(ApiError::not_found("广告不存在"));
    }
    repo::ads::record_impression(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn record_click(
    State(state): State<AppState>,
    Extension(_context): Extension<ClientContext>,
    Path(ad_id): Path<String>,
) -> ApiResult<Response> {
    let mut db = state.db.clone();
    let Some(ad) = repo::ads::get_ad(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?
    else {
        return Err(ApiError::not_found("广告不存在"));
    };
    repo::ads::record_click(&mut db, &ad_id)
        .await
        .map_err(ApiError::from_db)?;

    if let Some(target) = ad.click_url.as_deref() {
        let allowed = target.starts_with("http://") || target.starts_with("https://");
        if allowed {
            if let Ok(location) = HeaderValue::from_str(target) {
                let response = Response::builder()
                    .status(StatusCode::FOUND)
                    .header(LOCATION, location)
                    .body(Body::empty())
                    .map_err(|_| ApiError::internal("构建跳转响应失败"))?;
                return Ok(response);
            }
        }
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
