use crate::{DbAccess, DbError, DbValue};

pub async fn list_settings<E: DbAccess + ?Sized>(
    exec: &mut E,
) -> Result<Vec<(String, String)>, DbError> {
    let rows = exec
        .fetch_all("SELECT key, value_json FROM settings ORDER BY key ASC", &[])
        .await?;
    rows.into_iter()
        .map(|row| Ok((row.string("key")?, row.string("value_json")?)))
        .collect()
}

pub async fn upsert_setting<E: DbAccess + ?Sized>(
    exec: &mut E,
    key: &str,
    value_json: &str,
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?, ?, ?) \
         ON CONFLICT (key) DO UPDATE SET value_json = excluded.value_json, \
         updated_at = excluded.updated_at",
        &[
            DbValue::text(key),
            DbValue::text(value_json),
            DbValue::int(now),
        ],
    )
    .await?;
    Ok(())
}
