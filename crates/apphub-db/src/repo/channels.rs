use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

fn map_channel(row: DbRow) -> Result<Channel, DbError> {
    Ok(Channel {
        id: row.string("id")?,
        product_id: row.string("product_id")?,
        slug: row.string("slug")?,
        name: row.string("name")?,
        description: row.string("description")?,
        is_default: row.bool("is_default")?,
        sort_order: row.i64("sort_order")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

const CHANNEL_COLUMNS: &str =
    "id, product_id, slug, name, description, is_default, sort_order, created_at, updated_at";

pub async fn list_channels<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<Channel>, DbError> {
    let sql = format!(
        "SELECT {CHANNEL_COLUMNS} FROM channels WHERE product_id = ? \
         ORDER BY is_default DESC, sort_order ASC, created_at ASC"
    );
    let rows = exec.fetch_all(&sql, &[DbValue::text(product_id)]).await?;
    rows.into_iter().map(map_channel).collect()
}

pub async fn get_channel<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<Channel>, DbError> {
    let sql = format!("SELECT {CHANNEL_COLUMNS} FROM channels WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_channel).transpose()
}

pub async fn create_channel<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewChannel,
) -> Result<Channel, DbError> {
    exec.execute(
        "INSERT INTO channels \
         (id, product_id, slug, name, description, is_default, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.product_id),
            DbValue::text(&new.slug),
            DbValue::text(&new.name),
            DbValue::text(&new.description),
            DbValue::bool(new.is_default),
            DbValue::int(new.sort_order),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(Channel {
        id: new.id.clone(),
        product_id: new.product_id.clone(),
        slug: new.slug.clone(),
        name: new.name.clone(),
        description: new.description.clone(),
        is_default: new.is_default,
        sort_order: new.sort_order,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub async fn clear_default_channels<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    except_id: Option<&str>,
    now: i64,
) -> Result<u64, DbError> {
    match except_id {
        Some(except) => {
            exec.execute(
                "UPDATE channels SET is_default = ?, updated_at = ? \
                 WHERE product_id = ? AND id != ?",
                &[
                    DbValue::bool(false),
                    DbValue::int(now),
                    DbValue::text(product_id),
                    DbValue::text(except),
                ],
            )
            .await
        }
        None => {
            exec.execute(
                "UPDATE channels SET is_default = ?, updated_at = ? WHERE product_id = ?",
                &[
                    DbValue::bool(false),
                    DbValue::int(now),
                    DbValue::text(product_id),
                ],
            )
            .await
        }
    }
}

pub async fn update_channel<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateChannelRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE channels SET slug = ?, name = ?, description = ?, is_default = ?, \
         sort_order = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(&update.slug),
            DbValue::text(&update.name),
            DbValue::text(&update.description),
            DbValue::bool(update.is_default),
            DbValue::int(update.sort_order),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_channel<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM channels WHERE id = ?", &[DbValue::text(id)])
        .await
}

pub async fn channel_has_releases<E: DbAccess + ?Sized>(
    exec: &mut E,
    channel_id: &str,
) -> Result<bool, DbError> {
    let row = exec
        .fetch_one(
            "SELECT COUNT(*) AS count FROM releases WHERE channel_id = ?",
            &[DbValue::text(channel_id)],
        )
        .await?;
    Ok(row.i64("count")? > 0)
}
