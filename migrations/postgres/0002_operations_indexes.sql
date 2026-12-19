-- Additional indexes for online/device and ad/notice lookups.
CREATE INDEX IF NOT EXISTS idx_devices_product_online ON devices (product_id, uninstalled_at, last_seen_at);
CREATE INDEX IF NOT EXISTS idx_notices_product_enabled ON notices (enabled, product_id, start_at, end_at);
CREATE INDEX IF NOT EXISTS idx_splash_ads_enabled_product ON splash_ads (enabled, product_id, start_at, end_at);
