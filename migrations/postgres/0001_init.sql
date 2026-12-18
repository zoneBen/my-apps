-- AppHub initial schema (PostgreSQL)
-- Conventions: TEXT uuid ids, BIGINT unix millis timestamps, TEXT enums with CHECK.

CREATE TABLE admin_users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    last_login_at BIGINT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE admin_sessions (
    id TEXT PRIMARY KEY,
    admin_id TEXT NOT NULL REFERENCES admin_users(id) ON DELETE CASCADE,
    csrf_token TEXT NOT NULL,
    ip_hash TEXT,
    user_agent TEXT,
    created_at BIGINT NOT NULL,
    last_seen_at BIGINT NOT NULL,
    expires_at BIGINT NOT NULL
);
CREATE INDEX idx_admin_sessions_admin ON admin_sessions (admin_id);
CREATE INDEX idx_admin_sessions_expires ON admin_sessions (expires_at);

CREATE TABLE files (
    id TEXT PRIMARY KEY,
    storage_key TEXT NOT NULL UNIQUE,
    original_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL,
    visibility TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'public')),
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_files_sha256 ON files (sha256);
CREATE INDEX idx_files_visibility_created ON files (visibility, created_at);

CREATE TABLE upload_sessions (
    id TEXT PRIMARY KEY,
    filename TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size_bytes BIGINT NOT NULL CHECK (size_bytes > 0),
    sha256 TEXT NOT NULL,
    chunk_size INTEGER NOT NULL,
    total_chunks INTEGER NOT NULL CHECK (total_chunks >= 1 AND total_chunks <= 10000),
    purpose TEXT NOT NULL CHECK (purpose IN ('image', 'video', 'artifact', 'ad', 'other')),
    status TEXT NOT NULL CHECK (status IN ('uploading', 'completed', 'expired', 'aborted')),
    file_id TEXT REFERENCES files(id) ON DELETE SET NULL,
    expires_at BIGINT NOT NULL,
    completed_at BIGINT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_upload_sessions_status_expires ON upload_sessions (status, expires_at);

CREATE TABLE categories (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE products (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    description_md TEXT NOT NULL DEFAULT '',
    type TEXT NOT NULL CHECK (type IN ('firmware', 'image', 'app', 'pc', 'cli')),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'archived')),
    category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
    cover_file_id TEXT REFERENCES files(id) ON DELETE SET NULL,
    video_file_id TEXT REFERENCES files(id) ON DELETE SET NULL,
    video_poster_file_id TEXT REFERENCES files(id) ON DELETE SET NULL,
    featured BOOLEAN NOT NULL DEFAULT FALSE,
    featured_rank INTEGER NOT NULL DEFAULT 0,
    app_key TEXT NOT NULL UNIQUE,
    app_secret TEXT NOT NULL,
    signing_public_key TEXT,
    require_client_signature BOOLEAN NOT NULL DEFAULT FALSE,
    like_count BIGINT NOT NULL DEFAULT 0 CHECK (like_count >= 0),
    view_count BIGINT NOT NULL DEFAULT 0 CHECK (view_count >= 0),
    download_count BIGINT NOT NULL DEFAULT 0 CHECK (download_count >= 0),
    hot_score DOUBLE PRECISION NOT NULL DEFAULT 0,
    published_at BIGINT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_products_status_featured ON products (status, featured, featured_rank);
CREATE INDEX idx_products_status_published ON products (status, published_at);
CREATE INDEX idx_products_status_hot ON products (status, hot_score);
CREATE INDEX idx_products_category ON products (category_id);
CREATE INDEX idx_products_type_status ON products (type, status);

CREATE TABLE product_tags (
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    PRIMARY KEY (product_id, tag)
);
CREATE INDEX idx_product_tags_tag ON product_tags (tag);

CREATE TABLE product_media (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('image', 'video')),
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE RESTRICT,
    poster_file_id TEXT REFERENCES files(id) ON DELETE SET NULL,
    alt_text TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_product_media_product_sort ON product_media (product_id, sort_order);

CREATE TABLE channels (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    slug TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    UNIQUE (product_id, slug)
);

CREATE TABLE releases (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    platform TEXT NOT NULL,
    arch TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    notes_md TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'yanked')),
    mandatory BOOLEAN NOT NULL DEFAULT FALSE,
    min_supported_version TEXT,
    rollout_percent INTEGER NOT NULL DEFAULT 100 CHECK (rollout_percent >= 0 AND rollout_percent <= 100),
    published_at BIGINT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    UNIQUE (channel_id, version, platform, arch)
);
CREATE INDEX idx_releases_product_status_published ON releases (product_id, status, published_at);
CREATE INDEX idx_releases_channel_target ON releases (channel_id, platform, arch, status);

CREATE TABLE release_artifacts (
    id TEXT PRIMARY KEY,
    release_id TEXT NOT NULL REFERENCES releases(id) ON DELETE CASCADE,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('installer', 'firmware', 'image', 'archive', 'checksum', 'signature', 'other')),
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL,
    signature TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    download_count BIGINT NOT NULL DEFAULT 0 CHECK (download_count >= 0),
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_release_artifacts_release_sort ON release_artifacts (release_id, sort_order);
CREATE INDEX idx_release_artifacts_file ON release_artifacts (file_id);

CREATE TABLE devices (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    arch TEXT NOT NULL,
    os_version TEXT,
    channel_id TEXT REFERENCES channels(id) ON DELETE SET NULL,
    current_version TEXT,
    first_seen_at BIGINT NOT NULL,
    installed_at BIGINT NOT NULL,
    last_seen_at BIGINT NOT NULL,
    uninstalled_at BIGINT,
    last_ip_hash TEXT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    UNIQUE (product_id, device_id)
);
CREATE INDEX idx_devices_product_last_seen ON devices (product_id, last_seen_at);
CREATE INDEX idx_devices_product_uninstalled ON devices (product_id, uninstalled_at);
CREATE INDEX idx_devices_product_version ON devices (product_id, current_version);
CREATE INDEX idx_devices_product_channel ON devices (product_id, channel_id);

CREATE TABLE device_events (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    event_type TEXT NOT NULL CHECK (event_type IN ('install', 'uninstall', 'upgrade')),
    from_version TEXT,
    to_version TEXT,
    occurred_at BIGINT NOT NULL,
    created_at BIGINT NOT NULL
);
CREATE INDEX idx_device_events_product_occurred ON device_events (product_id, occurred_at);
CREATE INDEX idx_device_events_product_device ON device_events (product_id, device_id);
CREATE INDEX idx_device_events_product_type_occurred ON device_events (product_id, event_type, occurred_at);

CREATE TABLE metrics_hourly (
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    bucket_start_ms BIGINT NOT NULL,
    views BIGINT NOT NULL DEFAULT 0,
    likes_delta BIGINT NOT NULL DEFAULT 0,
    downloads BIGINT NOT NULL DEFAULT 0,
    new_installs INTEGER NOT NULL DEFAULT 0,
    uninstalls INTEGER NOT NULL DEFAULT 0,
    online_sum BIGINT NOT NULL DEFAULT 0,
    online_samples INTEGER NOT NULL DEFAULT 0,
    peak_online INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (product_id, bucket_start_ms)
);

CREATE TABLE metrics_daily (
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    day_start_ms BIGINT NOT NULL,
    views BIGINT NOT NULL DEFAULT 0,
    likes_delta BIGINT NOT NULL DEFAULT 0,
    downloads BIGINT NOT NULL DEFAULT 0,
    new_installs INTEGER NOT NULL DEFAULT 0,
    uninstalls INTEGER NOT NULL DEFAULT 0,
    peak_online INTEGER NOT NULL DEFAULT 0,
    avg_online DOUBLE PRECISION NOT NULL DEFAULT 0,
    PRIMARY KEY (product_id, day_start_ms)
);

CREATE TABLE likes (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    visitor_id TEXT NOT NULL,
    ip_hash TEXT,
    created_at BIGINT NOT NULL,
    UNIQUE (product_id, visitor_id)
);
CREATE INDEX idx_likes_product_created ON likes (product_id, created_at);

CREATE TABLE splash_ads (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    product_id TEXT REFERENCES products(id) ON DELETE CASCADE,
    platform TEXT,
    channel_id TEXT REFERENCES channels(id) ON DELETE SET NULL,
    min_version TEXT,
    max_version TEXT,
    media_type TEXT NOT NULL CHECK (media_type IN ('image', 'video')),
    media_file_id TEXT NOT NULL REFERENCES files(id) ON DELETE RESTRICT,
    click_url TEXT,
    start_at BIGINT,
    end_at BIGINT,
    weight INTEGER NOT NULL DEFAULT 100 CHECK (weight >= 1 AND weight <= 10000),
    priority INTEGER NOT NULL DEFAULT 0,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    impression_count BIGINT NOT NULL DEFAULT 0,
    click_count BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_splash_ads_enabled_product_time ON splash_ads (enabled, product_id, start_at, end_at);

CREATE TABLE notices (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    content_md TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
    product_id TEXT REFERENCES products(id) ON DELETE CASCADE,
    platform TEXT,
    channel_id TEXT REFERENCES channels(id) ON DELETE SET NULL,
    min_version TEXT,
    max_version TEXT,
    start_at BIGINT,
    end_at BIGINT,
    pinned BOOLEAN NOT NULL DEFAULT FALSE,
    requires_ack BOOLEAN NOT NULL DEFAULT FALSE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_notices_enabled_severity_time ON notices (enabled, severity, start_at, end_at);

CREATE TABLE notice_acks (
    notice_id TEXT NOT NULL REFERENCES notices(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    acked_at BIGINT NOT NULL,
    PRIMARY KEY (notice_id, device_id)
);

CREATE TABLE api_keys (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    key_prefix TEXT NOT NULL UNIQUE,
    key_hash TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    expires_at BIGINT,
    last_used_at BIGINT,
    last_used_ip_hash TEXT,
    revoked_at BIGINT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_api_keys_revoked_expires ON api_keys (revoked_at, expires_at);

CREATE TABLE idempotency_keys (
    actor TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    response_status INTEGER NOT NULL,
    response_body TEXT NOT NULL,
    created_at BIGINT NOT NULL,
    expires_at BIGINT NOT NULL,
    PRIMARY KEY (actor, idempotency_key, method, path)
);
CREATE INDEX idx_idempotency_keys_expires ON idempotency_keys (expires_at);

CREATE TABLE audit_logs (
    id TEXT PRIMARY KEY,
    actor_type TEXT NOT NULL CHECK (actor_type IN ('admin', 'api_key', 'system')),
    actor_id TEXT,
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT,
    summary TEXT NOT NULL,
    detail_json TEXT,
    ip_hash TEXT,
    created_at BIGINT NOT NULL
);
CREATE INDEX idx_audit_logs_created ON audit_logs (created_at);
CREATE INDEX idx_audit_logs_actor ON audit_logs (actor_type, actor_id, created_at);
CREATE INDEX idx_audit_logs_resource ON audit_logs (resource_type, resource_id);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at BIGINT NOT NULL
);
