use crate::models::MetricPoint;
use crate::{DbAccess, DbError, DbRow, DbValue};

pub const HOUR_MS: i64 = 3_600_000;

/// Start of the UTC hour bucket containing `now` (unix millis).
pub fn hour_bucket(now: i64) -> i64 {
    now - now.rem_euclid(HOUR_MS)
}

pub async fn increment_hourly_views<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    delta: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, views) VALUES (?, ?, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET views = views + excluded.views",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(delta),
        ],
    )
    .await?;
    Ok(())
}

pub async fn increment_hourly_likes_delta<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    delta: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, likes_delta) VALUES (?, ?, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET \
         likes_delta = likes_delta + excluded.likes_delta",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(delta),
        ],
    )
    .await?;
    Ok(())
}

pub async fn increment_hourly_downloads<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    delta: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, downloads) VALUES (?, ?, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET \
         downloads = downloads + excluded.downloads",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(delta),
        ],
    )
    .await?;
    Ok(())
}

pub async fn increment_hourly_new_installs<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    delta: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, new_installs) VALUES (?, ?, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET \
         new_installs = new_installs + excluded.new_installs",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(delta),
        ],
    )
    .await?;
    Ok(())
}

pub async fn increment_hourly_uninstalls<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    delta: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, uninstalls) VALUES (?, ?, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET \
         uninstalls = uninstalls + excluded.uninstalls",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(delta),
        ],
    )
    .await?;
    Ok(())
}

pub async fn record_online_sample<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    bucket_start_ms: i64,
    online: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO metrics_hourly (product_id, bucket_start_ms, online_sum, online_samples, \
         peak_online) VALUES (?, ?, ?, 1, ?) \
         ON CONFLICT (product_id, bucket_start_ms) DO UPDATE SET \
         online_sum = online_sum + excluded.online_sum, \
         online_samples = online_samples + excluded.online_samples, \
         peak_online = CASE WHEN excluded.peak_online > peak_online THEN excluded.peak_online \
         ELSE peak_online END",
        &[
            DbValue::text(product_id),
            DbValue::int(bucket_start_ms),
            DbValue::int(online),
            DbValue::int(online),
        ],
    )
    .await?;
    Ok(())
}

/// Reaggregate completed hourly buckets into daily metrics rows.
pub async fn rollup_hourly_to_daily<E: DbAccess + ?Sized>(
    exec: &mut E,
    now: i64,
) -> Result<u64, DbError> {
    let cutoff = hour_bucket(now);
    let rows = exec
        .fetch_all(
            "SELECT product_id, (bucket_start_ms / 86400000) * 86400000 AS day_start_ms, \
             SUM(views) AS views, SUM(likes_delta) AS likes_delta, SUM(downloads) AS downloads, \
             SUM(new_installs) AS new_installs, SUM(uninstalls) AS uninstalls, \
             MAX(peak_online) AS peak_online, \
             CASE WHEN SUM(online_samples) > 0 \
                  THEN CAST(SUM(online_sum) AS REAL) / SUM(online_samples) \
                  ELSE 0 END AS avg_online \
             FROM metrics_hourly WHERE bucket_start_ms < ? \
             GROUP BY product_id, (bucket_start_ms / 86400000) * 86400000",
            &[DbValue::int(cutoff)],
        )
        .await?;
    let mut updated = 0u64;
    for row in rows {
        let product_id = row.string("product_id")?;
        let day_start_ms = row.i64("day_start_ms")?;
        let views = row.i64("views")?;
        let likes_delta = row.i64("likes_delta")?;
        let downloads = row.i64("downloads")?;
        let new_installs = row.i64("new_installs")?;
        let uninstalls = row.i64("uninstalls")?;
        let peak_online = row.i64("peak_online")?;
        let avg_online = row.f64("avg_online")?;
        exec.execute(
            "INSERT INTO metrics_daily (product_id, day_start_ms, views, likes_delta, downloads, \
             new_installs, uninstalls, peak_online, avg_online) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (product_id, day_start_ms) DO UPDATE SET views = excluded.views, \
             likes_delta = excluded.likes_delta, downloads = excluded.downloads, \
             new_installs = excluded.new_installs, uninstalls = excluded.uninstalls, \
             peak_online = excluded.peak_online, avg_online = excluded.avg_online",
            &[
                DbValue::text(&product_id),
                DbValue::int(day_start_ms),
                DbValue::int(views),
                DbValue::int(likes_delta),
                DbValue::int(downloads),
                DbValue::int(new_installs),
                DbValue::int(uninstalls),
                DbValue::int(peak_online),
                DbValue::real(avg_online),
            ],
        )
        .await?;
        updated += 1;
    }
    Ok(updated)
}

fn map_point(row: DbRow) -> Result<MetricPoint, DbError> {
    Ok(MetricPoint {
        bucket_start_ms: row.i64("bucket_start_ms")?,
        views: row.i64("views")?,
        likes_delta: row.i64("likes_delta")?,
        downloads: row.i64("downloads")?,
        new_installs: row.i64("new_installs")?,
        uninstalls: row.i64("uninstalls")?,
        peak_online: row.i64("peak_online")?,
        avg_online: row.f64("avg_online")?,
    })
}

pub async fn list_hourly_points<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<MetricPoint>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT bucket_start_ms, views, likes_delta, downloads, new_installs, uninstalls, \
             peak_online, online_sum, online_samples FROM metrics_hourly \
             WHERE product_id = ? AND bucket_start_ms >= ? AND bucket_start_ms <= ? \
             ORDER BY bucket_start_ms ASC",
            &[
                DbValue::text(product_id),
                DbValue::int(from_ms),
                DbValue::int(to_ms),
            ],
        )
        .await?;
    let mut points = Vec::with_capacity(rows.len());
    for row in rows {
        let online_sum = row.i64("online_sum")?;
        let samples = row.i64("online_samples")?;
        let avg_online = if samples > 0 {
            online_sum as f64 / samples as f64
        } else {
            0.0
        };
        points.push(MetricPoint {
            bucket_start_ms: row.i64("bucket_start_ms")?,
            views: row.i64("views")?,
            likes_delta: row.i64("likes_delta")?,
            downloads: row.i64("downloads")?,
            new_installs: row.i64("new_installs")?,
            uninstalls: row.i64("uninstalls")?,
            peak_online: row.i64("peak_online")?,
            avg_online,
        });
    }
    Ok(points)
}

pub async fn list_daily_points<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<MetricPoint>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT day_start_ms AS bucket_start_ms, views, likes_delta, downloads, \
             new_installs, uninstalls, peak_online, avg_online FROM metrics_daily \
             WHERE product_id = ? AND day_start_ms >= ? AND day_start_ms <= ? \
             ORDER BY day_start_ms ASC",
            &[
                DbValue::text(product_id),
                DbValue::int(from_ms),
                DbValue::int(to_ms),
            ],
        )
        .await?;
    rows.into_iter().map(map_point).collect()
}

/// Sum of views, likes delta and downloads for a product since `since_ms`.
pub async fn product_today_totals<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    since_ms: i64,
) -> Result<(i64, i64, i64), DbError> {
    let row = exec
        .fetch_one(
            "SELECT COALESCE(SUM(views), 0) AS views, \
             COALESCE(SUM(likes_delta), 0) AS likes_delta, \
             COALESCE(SUM(downloads), 0) AS downloads \
             FROM metrics_hourly WHERE product_id = ? AND bucket_start_ms >= ?",
            &[DbValue::text(product_id), DbValue::int(since_ms)],
        )
        .await?;
    Ok((
        row.i64("views")?,
        row.i64("likes_delta")?,
        row.i64("downloads")?,
    ))
}
