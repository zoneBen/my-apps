use crate::repo::products::HotWeights;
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

pub async fn hot_weights<E: DbAccess + ?Sized>(exec: &mut E) -> Result<HotWeights, DbError> {
    let mut weights = HotWeights::default();
    for (key, value_json) in list_settings(exec).await? {
        let Ok(value) = serde_json::from_str::<f64>(&value_json) else {
            continue;
        };
        if !value.is_finite() {
            continue;
        }
        match key.as_str() {
            "hot.like_weight" if value >= 0.0 => weights.like_weight = value,
            "hot.view_weight" if value >= 0.0 => weights.view_weight = value,
            "hot.download_weight" if value >= 0.0 => weights.download_weight = value,
            "hot.gravity" if value > 0.0 => weights.gravity = value,
            _ => {}
        }
    }
    Ok(weights)
}
