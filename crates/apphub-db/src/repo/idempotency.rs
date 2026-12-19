use crate::models::IdempotencyRecord;
use crate::{DbAccess, DbError, DbValue};

pub async fn get_record<E: DbAccess + ?Sized>(
    exec: &mut E,
    actor: &str,
    idempotency_key: &str,
    method: &str,
    path: &str,
) -> Result<Option<IdempotencyRecord>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT request_hash, response_status, response_body, expires_at \
             FROM idempotency_keys \
             WHERE actor = ? AND idempotency_key = ? AND method = ? AND path = ?",
            &[
                DbValue::text(actor),
                DbValue::text(idempotency_key),
                DbValue::text(method),
                DbValue::text(path),
            ],
        )
        .await?;
    row.map(|row| {
        Ok(IdempotencyRecord {
            request_hash: row.string("request_hash")?,
            response_status: row.i64("response_status")?,
            response_body: row.string("response_body")?,
            expires_at: row.i64("expires_at")?,
        })
    })
    .transpose()
}

#[allow(clippy::too_many_arguments)]
pub async fn store_record<E: DbAccess + ?Sized>(
    exec: &mut E,
    actor: &str,
    idempotency_key: &str,
    method: &str,
    path: &str,
    request_hash: &str,
    response_status: i64,
    response_body: &str,
    now: i64,
    expires_at: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO idempotency_keys \
         (actor, idempotency_key, method, path, request_hash, response_status, response_body, \
          created_at, expires_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT (actor, idempotency_key, method, path) DO UPDATE SET \
         request_hash = excluded.request_hash, response_status = excluded.response_status, \
         response_body = excluded.response_body, created_at = excluded.created_at, \
         expires_at = excluded.expires_at",
        &[
            DbValue::text(actor),
            DbValue::text(idempotency_key),
            DbValue::text(method),
            DbValue::text(path),
            DbValue::text(request_hash),
            DbValue::int(response_status),
            DbValue::text(response_body),
            DbValue::int(now),
            DbValue::int(expires_at),
        ],
    )
    .await?;
    Ok(())
}

pub async fn delete_expired<E: DbAccess + ?Sized>(exec: &mut E, now: i64) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM idempotency_keys WHERE expires_at <= ?",
        &[DbValue::int(now)],
    )
    .await
}
