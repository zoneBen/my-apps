use crate::{DbAccess, DbError, DbValue};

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
