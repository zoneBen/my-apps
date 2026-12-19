use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const API_KEY_COLUMNS: &str = "id, name, key_prefix, key_hash, scopes_json, expires_at, \
last_used_at, last_used_ip_hash, revoked_at, created_at, updated_at";

fn map_key(row: DbRow) -> Result<ApiKeyRecord, DbError> {
    Ok(ApiKeyRecord {
        id: row.string("id")?,
        name: row.string("name")?,
        key_prefix: row.string("key_prefix")?,
        key_hash: row.string("key_hash")?,
        scopes_json: row.string("scopes_json")?,
        expires_at: row.opt_i64("expires_at")?,
        last_used_at: row.opt_i64("last_used_at")?,
        last_used_ip_hash: row.opt_string("last_used_ip_hash")?,
        revoked_at: row.opt_i64("revoked_at")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn list_api_keys<E: DbAccess + ?Sized>(
    exec: &mut E,
) -> Result<Vec<ApiKeyRecord>, DbError> {
    let sql = format!("SELECT {API_KEY_COLUMNS} FROM api_keys ORDER BY created_at DESC, id DESC");
    let rows = exec.fetch_all(&sql, &[]).await?;
    rows.into_iter().map(map_key).collect()
}

pub async fn get_api_key_by_id<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<ApiKeyRecord>, DbError> {
    let sql = format!("SELECT {API_KEY_COLUMNS} FROM api_keys WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_key).transpose()
}

pub async fn get_api_key_by_prefix<E: DbAccess + ?Sized>(
    exec: &mut E,
    prefix: &str,
) -> Result<Option<ApiKeyRecord>, DbError> {
    let sql = format!("SELECT {API_KEY_COLUMNS} FROM api_keys WHERE key_prefix = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(prefix)]).await?;
    row.map(map_key).transpose()
}

pub async fn create_api_key<E: DbAccess + ?Sized>(
    exec: &mut E,
    key: &NewApiKey,
) -> Result<ApiKeyRecord, DbError> {
    exec.execute(
        "INSERT INTO api_keys (id, name, key_prefix, key_hash, scopes_json, expires_at, \
         created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&key.id),
            DbValue::text(&key.name),
            DbValue::text(&key.key_prefix),
            DbValue::text(&key.key_hash),
            DbValue::text(&key.scopes_json),
            DbValue::int_opt(key.expires_at),
            DbValue::int(key.now),
            DbValue::int(key.now),
        ],
    )
    .await?;
    Ok(ApiKeyRecord {
        id: key.id.clone(),
        name: key.name.clone(),
        key_prefix: key.key_prefix.clone(),
        key_hash: key.key_hash.clone(),
        scopes_json: key.scopes_json.clone(),
        expires_at: key.expires_at,
        last_used_at: None,
        last_used_ip_hash: None,
        revoked_at: None,
        created_at: key.now,
        updated_at: key.now,
    })
}

pub async fn revoke_api_key<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE api_keys SET revoked_at = ?, updated_at = ? WHERE id = ? AND revoked_at IS NULL",
        &[DbValue::int(now), DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn update_api_key<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    name: &str,
    scopes_json: &str,
    expires_at: Option<i64>,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE api_keys SET name = ?, scopes_json = ?, expires_at = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(name),
            DbValue::text(scopes_json),
            DbValue::int_opt(expires_at),
            DbValue::int(now),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn touch_api_key<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
    ip_hash: Option<String>,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE api_keys SET last_used_at = ?, last_used_ip_hash = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::int(now),
            DbValue::text_opt(ip_hash),
            DbValue::int(now),
            DbValue::text(id),
        ],
    )
    .await
}
