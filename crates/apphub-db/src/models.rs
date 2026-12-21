//! Plain data structures returned by repositories and accepted as inputs.

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct AdminUser {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub last_login_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewAdmin {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct NewAdminSession {
    pub id: String,
    pub admin_id: String,
    pub csrf_token: String,
    pub ip_hash: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub id: String,
    pub admin_id: String,
    pub username: String,
    pub csrf_token: String,
    pub created_at: i64,
    pub last_seen_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewAudit {
    pub id: String,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub summary: String,
    pub detail_json: Option<String>,
    pub ip_hash: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct AuditLog {
    pub id: String,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub summary: String,
    pub detail_json: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct AuditFilter {
    pub actor_type: Option<String>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub actor_id: Option<String>,
    pub from_ms: Option<i64>,
    pub to_ms: Option<i64>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone)]
pub struct FileRecord {
    pub id: String,
    pub storage_key: String,
    pub original_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub visibility: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewUploadSession {
    pub id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub chunk_size: i64,
    pub total_chunks: i64,
    pub purpose: String,
    pub expires_at: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UploadSession {
    pub id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub chunk_size: i64,
    pub total_chunks: i64,
    pub purpose: String,
    pub status: String,
    pub file_id: Option<String>,
    pub expires_at: i64,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewCategory {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateCategory {
    pub slug: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_order: i64,
}

#[derive(Debug, Clone)]
pub struct Product {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub description_md: String,
    pub product_type: String,
    pub status: String,
    pub category_id: Option<String>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub featured: bool,
    pub featured_rank: i64,
    pub hidden: bool,
    pub app_key: String,
    pub app_secret: String,
    pub signing_public_key: Option<String>,
    pub require_client_signature: bool,
    pub like_count: i64,
    pub view_count: i64,
    pub download_count: i64,
    pub hot_score: f64,
    pub published_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewProduct {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub description_md: String,
    pub product_type: String,
    pub category_id: Option<String>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub featured: bool,
    pub featured_rank: i64,
    pub hidden: bool,
    pub app_key: String,
    pub app_secret: String,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateProductRow {
    pub name: String,
    pub summary: String,
    pub description_md: String,
    pub product_type: String,
    pub category_id: Option<String>,
    pub cover_file_id: Option<String>,
    pub video_file_id: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub featured: bool,
    pub featured_rank: i64,
    pub hidden: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ProductFilter {
    pub q: Option<String>,
    pub status: Option<String>,
    pub product_type: Option<String>,
    pub featured: Option<bool>,
    pub category_id: Option<String>,
    pub tag: Option<String>,
    pub sort: Option<String>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone, Default)]
pub struct HomeProducts {
    pub featured: Vec<Product>,
    pub latest: Vec<Product>,
    pub hot: Vec<Product>,
}

#[derive(Debug, Clone)]
pub struct NewProductMedia {
    pub id: String,
    pub product_id: String,
    pub kind: String,
    pub file_id: String,
    pub poster_file_id: Option<String>,
    pub alt_text: String,
    pub sort_order: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct ProductMedia {
    pub id: String,
    pub product_id: String,
    pub kind: String,
    pub file_id: String,
    pub poster_file_id: Option<String>,
    pub alt_text: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct Channel {
    pub id: String,
    pub product_id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewChannel {
    pub id: String,
    pub product_id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub sort_order: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateChannelRow {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub sort_order: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub id: String,
    pub product_id: String,
    pub channel_id: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub title: String,
    pub notes_md: String,
    pub status: String,
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: i64,
    pub published_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewRelease {
    pub id: String,
    pub product_id: String,
    pub channel_id: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub title: String,
    pub notes_md: String,
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateReleaseRow {
    pub title: String,
    pub notes_md: String,
    pub mandatory: bool,
    pub min_supported_version: Option<String>,
    pub rollout_percent: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ReleaseFilter {
    pub product_id: Option<String>,
    pub channel_id: Option<String>,
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub status: Option<String>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone)]
pub struct ReleaseArtifact {
    pub id: String,
    pub release_id: String,
    pub file_id: Option<String>,
    pub external_url: Option<String>,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub sort_order: i64,
    pub download_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewArtifact {
    pub id: String,
    pub release_id: String,
    pub file_id: Option<String>,
    pub external_url: Option<String>,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub sort_order: i64,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateArtifactRow {
    pub name: String,
    pub kind: String,
    pub signature: Option<String>,
    pub sort_order: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct ReleaseSummary {
    pub channel_slug: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub published_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub id: String,
    pub product_id: String,
    pub device_id: String,
    pub platform: String,
    pub arch: String,
    pub os_version: Option<String>,
    pub channel_id: Option<String>,
    pub current_version: Option<String>,
    pub first_seen_at: i64,
    pub installed_at: i64,
    pub last_seen_at: i64,
    pub uninstalled_at: Option<i64>,
    pub last_ip_hash: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewDevice {
    pub id: String,
    pub product_id: String,
    pub device_id: String,
    pub platform: String,
    pub arch: String,
    pub os_version: Option<String>,
    pub channel_id: Option<String>,
    pub current_version: Option<String>,
    pub now: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceEvent {
    pub id: String,
    pub product_id: String,
    pub device_id: String,
    pub event_type: String,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub occurred_at: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewDeviceEvent {
    pub id: String,
    pub product_id: String,
    pub device_id: String,
    pub event_type: String,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub occurred_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceListFilter {
    pub product_id: String,
    pub online: Option<bool>,
    pub version: Option<String>,
    pub channel_id: Option<String>,
    pub q: Option<String>,
    pub page: i64,
    pub page_size: i64,
    pub now: i64,
    pub online_window_ms: i64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ProductLiveStats {
    pub online: i64,
    pub installed: i64,
    pub total_installs: i64,
    pub total_uninstalls: i64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct DashboardOverview {
    pub products_total: i64,
    pub products_published: i64,
    pub draft_releases: i64,
    pub online_total: i64,
    pub installed_total: i64,
    pub today_new_installs: i64,
    pub today_uninstalls: i64,
    pub today_views: i64,
    pub today_likes_delta: i64,
    pub today_downloads: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricPoint {
    pub bucket_start_ms: i64,
    pub views: i64,
    pub likes_delta: i64,
    pub downloads: i64,
    pub new_installs: i64,
    pub uninstalls: i64,
    pub peak_online: i64,
    pub avg_online: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SplashAd {
    pub id: String,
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
    pub weight: i64,
    pub priority: i64,
    pub enabled: bool,
    pub impression_count: i64,
    pub click_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewSplashAd {
    pub id: String,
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
    pub weight: i64,
    pub priority: i64,
    pub enabled: bool,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateSplashAdRow {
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
    pub weight: i64,
    pub priority: i64,
    pub enabled: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Notice {
    pub id: String,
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
    pub pinned: bool,
    pub requires_ack: bool,
    pub enabled: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewNotice {
    pub id: String,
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
    pub pinned: bool,
    pub requires_ack: bool,
    pub enabled: bool,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateNoticeRow {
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
    pub pinned: bool,
    pub requires_ack: bool,
    pub enabled: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct ApiKeyRecord {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub key_hash: String,
    pub scopes_json: String,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub last_used_ip_hash: Option<String>,
    pub revoked_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewApiKey {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub key_hash: String,
    pub scopes_json: String,
    pub expires_at: Option<i64>,
    pub now: i64,
}

#[derive(Debug, Clone)]
pub struct IdempotencyRecord {
    pub request_hash: String,
    pub response_status: i64,
    pub response_body: String,
    pub expires_at: i64,
}
