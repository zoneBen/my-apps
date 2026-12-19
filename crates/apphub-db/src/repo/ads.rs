use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const AD_COLUMNS: &str = "id, name, product_id, platform, channel_id, min_version, max_version, \
media_type, media_file_id, click_url, start_at, end_at, weight, priority, enabled, \
impression_count, click_count, created_at, updated_at";

fn map_ad(row: DbRow) -> Result<SplashAd, DbError> {
    Ok(SplashAd {
        id: row.string("id")?,
        name: row.string("name")?,
        product_id: row.opt_string("product_id")?,
        platform: row.opt_string("platform")?,
        channel_id: row.opt_string("channel_id")?,
        min_version: row.opt_string("min_version")?,
        max_version: row.opt_string("max_version")?,
        media_type: row.string("media_type")?,
        media_file_id: row.string("media_file_id")?,
        click_url: row.opt_string("click_url")?,
        start_at: row.opt_i64("start_at")?,
        end_at: row.opt_i64("end_at")?,
        weight: row.i64("weight")?,
        priority: row.i64("priority")?,
        enabled: row.bool("enabled")?,
        impression_count: row.i64("impression_count")?,
        click_count: row.i64("click_count")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn list_ads<E: DbAccess + ?Sized>(exec: &mut E) -> Result<Vec<SplashAd>, DbError> {
    let sql = format!("SELECT {AD_COLUMNS} FROM splash_ads ORDER BY created_at DESC, id DESC");
    let rows = exec.fetch_all(&sql, &[]).await?;
    rows.into_iter().map(map_ad).collect()
}

pub async fn get_ad<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<SplashAd>, DbError> {
    let sql = format!("SELECT {AD_COLUMNS} FROM splash_ads WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_ad).transpose()
}

pub async fn create_ad<E: DbAccess + ?Sized>(
    exec: &mut E,
    ad: &NewSplashAd,
) -> Result<SplashAd, DbError> {
    exec.execute(
        "INSERT INTO splash_ads \
         (id, name, product_id, platform, channel_id, min_version, max_version, media_type, \
          media_file_id, click_url, start_at, end_at, weight, priority, enabled, \
          created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&ad.id),
            DbValue::text(&ad.name),
            DbValue::text_opt(ad.product_id.clone()),
            DbValue::text_opt(ad.platform.clone()),
            DbValue::text_opt(ad.channel_id.clone()),
            DbValue::text_opt(ad.min_version.clone()),
            DbValue::text_opt(ad.max_version.clone()),
            DbValue::text(&ad.media_type),
            DbValue::text(&ad.media_file_id),
            DbValue::text_opt(ad.click_url.clone()),
            DbValue::int_opt(ad.start_at),
            DbValue::int_opt(ad.end_at),
            DbValue::int(ad.weight),
            DbValue::int(ad.priority),
            DbValue::bool(ad.enabled),
            DbValue::int(ad.now),
            DbValue::int(ad.now),
        ],
    )
    .await?;
    Ok(SplashAd {
        id: ad.id.clone(),
        name: ad.name.clone(),
        product_id: ad.product_id.clone(),
        platform: ad.platform.clone(),
        channel_id: ad.channel_id.clone(),
        min_version: ad.min_version.clone(),
        max_version: ad.max_version.clone(),
        media_type: ad.media_type.clone(),
        media_file_id: ad.media_file_id.clone(),
        click_url: ad.click_url.clone(),
        start_at: ad.start_at,
        end_at: ad.end_at,
        weight: ad.weight,
        priority: ad.priority,
        enabled: ad.enabled,
        impression_count: 0,
        click_count: 0,
        created_at: ad.now,
        updated_at: ad.now,
    })
}

pub async fn update_ad<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateSplashAdRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE splash_ads SET name = ?, product_id = ?, platform = ?, channel_id = ?, \
         min_version = ?, max_version = ?, media_type = ?, media_file_id = ?, click_url = ?, \
         start_at = ?, end_at = ?, weight = ?, priority = ?, enabled = ?, updated_at = ? \
         WHERE id = ?",
        &[
            DbValue::text(&update.name),
            DbValue::text_opt(update.product_id.clone()),
            DbValue::text_opt(update.platform.clone()),
            DbValue::text_opt(update.channel_id.clone()),
            DbValue::text_opt(update.min_version.clone()),
            DbValue::text_opt(update.max_version.clone()),
            DbValue::text(&update.media_type),
            DbValue::text(&update.media_file_id),
            DbValue::text_opt(update.click_url.clone()),
            DbValue::int_opt(update.start_at),
            DbValue::int_opt(update.end_at),
            DbValue::int(update.weight),
            DbValue::int(update.priority),
            DbValue::bool(update.enabled),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_ad<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM splash_ads WHERE id = ?", &[DbValue::text(id)])
        .await
}

pub async fn record_impression<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE splash_ads SET impression_count = impression_count + 1 WHERE id = ?",
        &[DbValue::text(id)],
    )
    .await
}

pub async fn record_click<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE splash_ads SET click_count = click_count + 1 WHERE id = ?",
        &[DbValue::text(id)],
    )
    .await
}

/// Ads that are enabled, inside their time window, and match product/platform/channel.
/// Version range matching is done by the caller because it needs SemVer comparison.
pub async fn list_active_ads<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    platform: Option<&str>,
    channel_id: Option<&str>,
    now: i64,
) -> Result<Vec<SplashAd>, DbError> {
    let sql = format!(
        "SELECT {AD_COLUMNS} FROM splash_ads \
         WHERE enabled = ? \
           AND (product_id IS NULL OR product_id = ?) \
           AND (platform IS NULL OR platform = ?) \
           AND (channel_id IS NULL OR channel_id = ?) \
           AND (start_at IS NULL OR start_at <= ?) \
           AND (end_at IS NULL OR end_at > ?) \
         ORDER BY priority DESC, created_at DESC"
    );
    let rows = exec
        .fetch_all(
            &sql,
            &[
                DbValue::bool(true),
                DbValue::text(product_id),
                DbValue::text_opt(platform.map(str::to_owned)),
                DbValue::text_opt(channel_id.map(str::to_owned)),
                DbValue::int(now),
                DbValue::int(now),
            ],
        )
        .await?;
    rows.into_iter().map(map_ad).collect()
}
