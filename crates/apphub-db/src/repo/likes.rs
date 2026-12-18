use crate::repo::metrics::{hour_bucket, increment_hourly_likes_delta};
use crate::{DbAccess, DbError, DbValue};

async fn current_like_count<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<i64, DbError> {
    let row = exec
        .fetch_one(
            "SELECT like_count FROM products WHERE id = ?",
            &[DbValue::text(product_id)],
        )
        .await?;
    row.i64("like_count")
}

/// Idempotently like a product for a visitor.
/// Returns `(newly_inserted, current_like_count)`.
pub async fn like_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    like_id: &str,
    product_id: &str,
    visitor_id: &str,
    ip_hash: Option<String>,
    now: i64,
) -> Result<(bool, i64), DbError> {
    let inserted = exec
        .execute(
            "INSERT INTO likes (id, product_id, visitor_id, ip_hash, created_at) \
             VALUES (?, ?, ?, ?, ?) ON CONFLICT (product_id, visitor_id) DO NOTHING",
            &[
                DbValue::text(like_id),
                DbValue::text(product_id),
                DbValue::text(visitor_id),
                DbValue::text_opt(ip_hash),
                DbValue::int(now),
            ],
        )
        .await?;
    if inserted == 0 {
        return Ok((false, current_like_count(exec, product_id).await?));
    }

    exec.execute(
        "UPDATE products SET like_count = like_count + 1, updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(product_id)],
    )
    .await?;
    increment_hourly_likes_delta(exec, product_id, hour_bucket(now), 1).await?;
    Ok((true, current_like_count(exec, product_id).await?))
}

/// Idempotently remove a visitor's like.
/// Returns `(removed, current_like_count)`.
pub async fn unlike_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    visitor_id: &str,
    now: i64,
) -> Result<(bool, i64), DbError> {
    let deleted = exec
        .execute(
            "DELETE FROM likes WHERE product_id = ? AND visitor_id = ?",
            &[DbValue::text(product_id), DbValue::text(visitor_id)],
        )
        .await?;
    if deleted == 0 {
        return Ok((false, current_like_count(exec, product_id).await?));
    }

    exec.execute(
        "UPDATE products SET like_count = CASE WHEN like_count > 0 THEN like_count - 1 ELSE 0 END, \
         updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(product_id)],
    )
    .await?;
    increment_hourly_likes_delta(exec, product_id, hour_bucket(now), -1).await?;
    Ok((true, current_like_count(exec, product_id).await?))
}

pub async fn has_liked<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    visitor_id: &str,
) -> Result<bool, DbError> {
    let row = exec
        .fetch_one(
            "SELECT COUNT(*) AS count FROM likes WHERE product_id = ? AND visitor_id = ?",
            &[DbValue::text(product_id), DbValue::text(visitor_id)],
        )
        .await?;
    Ok(row.i64("count")? > 0)
}
