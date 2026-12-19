use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const NOTICE_COLUMNS: &str = "id, title, content_md, severity, product_id, platform, \
channel_id, min_version, max_version, start_at, end_at, pinned, requires_ack, enabled, \
created_at, updated_at";

fn map_notice(row: DbRow) -> Result<Notice, DbError> {
    Ok(Notice {
        id: row.string("id")?,
        title: row.string("title")?,
        content_md: row.string("content_md")?,
        severity: row.string("severity")?,
        product_id: row.opt_string("product_id")?,
        platform: row.opt_string("platform")?,
        channel_id: row.opt_string("channel_id")?,
        min_version: row.opt_string("min_version")?,
        max_version: row.opt_string("max_version")?,
        start_at: row.opt_i64("start_at")?,
        end_at: row.opt_i64("end_at")?,
        pinned: row.bool("pinned")?,
        requires_ack: row.bool("requires_ack")?,
        enabled: row.bool("enabled")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn list_notices<E: DbAccess + ?Sized>(exec: &mut E) -> Result<Vec<Notice>, DbError> {
    let sql = format!("SELECT {NOTICE_COLUMNS} FROM notices ORDER BY created_at DESC, id DESC");
    let rows = exec.fetch_all(&sql, &[]).await?;
    rows.into_iter().map(map_notice).collect()
}

pub async fn get_notice<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<Notice>, DbError> {
    let sql = format!("SELECT {NOTICE_COLUMNS} FROM notices WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_notice).transpose()
}

pub async fn create_notice<E: DbAccess + ?Sized>(
    exec: &mut E,
    notice: &NewNotice,
) -> Result<Notice, DbError> {
    exec.execute(
        "INSERT INTO notices \
         (id, title, content_md, severity, product_id, platform, channel_id, min_version, \
          max_version, start_at, end_at, pinned, requires_ack, enabled, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&notice.id),
            DbValue::text(&notice.title),
            DbValue::text(&notice.content_md),
            DbValue::text(&notice.severity),
            DbValue::text_opt(notice.product_id.clone()),
            DbValue::text_opt(notice.platform.clone()),
            DbValue::text_opt(notice.channel_id.clone()),
            DbValue::text_opt(notice.min_version.clone()),
            DbValue::text_opt(notice.max_version.clone()),
            DbValue::int_opt(notice.start_at),
            DbValue::int_opt(notice.end_at),
            DbValue::bool(notice.pinned),
            DbValue::bool(notice.requires_ack),
            DbValue::bool(notice.enabled),
            DbValue::int(notice.now),
            DbValue::int(notice.now),
        ],
    )
    .await?;
    Ok(Notice {
        id: notice.id.clone(),
        title: notice.title.clone(),
        content_md: notice.content_md.clone(),
        severity: notice.severity.clone(),
        product_id: notice.product_id.clone(),
        platform: notice.platform.clone(),
        channel_id: notice.channel_id.clone(),
        min_version: notice.min_version.clone(),
        max_version: notice.max_version.clone(),
        start_at: notice.start_at,
        end_at: notice.end_at,
        pinned: notice.pinned,
        requires_ack: notice.requires_ack,
        enabled: notice.enabled,
        created_at: notice.now,
        updated_at: notice.now,
    })
}

pub async fn update_notice<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateNoticeRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE notices SET title = ?, content_md = ?, severity = ?, product_id = ?, \
         platform = ?, channel_id = ?, min_version = ?, max_version = ?, start_at = ?, \
         end_at = ?, pinned = ?, requires_ack = ?, enabled = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(&update.title),
            DbValue::text(&update.content_md),
            DbValue::text(&update.severity),
            DbValue::text_opt(update.product_id.clone()),
            DbValue::text_opt(update.platform.clone()),
            DbValue::text_opt(update.channel_id.clone()),
            DbValue::text_opt(update.min_version.clone()),
            DbValue::text_opt(update.max_version.clone()),
            DbValue::int_opt(update.start_at),
            DbValue::int_opt(update.end_at),
            DbValue::bool(update.pinned),
            DbValue::bool(update.requires_ack),
            DbValue::bool(update.enabled),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_notice<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM notices WHERE id = ?", &[DbValue::text(id)])
        .await
}

pub async fn list_active_notices<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    platform: Option<&str>,
    channel_id: Option<&str>,
    now: i64,
) -> Result<Vec<Notice>, DbError> {
    let sql = format!(
        "SELECT {NOTICE_COLUMNS} FROM notices \
         WHERE enabled = ? \
           AND (product_id IS NULL OR product_id = ?) \
           AND (platform IS NULL OR platform = ?) \
           AND (channel_id IS NULL OR channel_id = ?) \
           AND (start_at IS NULL OR start_at <= ?) \
           AND (end_at IS NULL OR end_at > ?) \
         ORDER BY CASE severity WHEN 'critical' THEN 3 WHEN 'warning' THEN 2 ELSE 1 END DESC, \
                  pinned DESC, created_at DESC"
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
    rows.into_iter().map(map_notice).collect()
}

pub async fn ack_notice<E: DbAccess + ?Sized>(
    exec: &mut E,
    notice_id: &str,
    device_id: &str,
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO notice_acks (notice_id, device_id, acked_at) VALUES (?, ?, ?) \
         ON CONFLICT (notice_id, device_id) DO UPDATE SET acked_at = excluded.acked_at",
        &[
            DbValue::text(notice_id),
            DbValue::text(device_id),
            DbValue::int(now),
        ],
    )
    .await?;
    Ok(())
}

pub async fn acked_notice_ids<E: DbAccess + ?Sized>(
    exec: &mut E,
    device_id: &str,
) -> Result<Vec<String>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT notice_id FROM notice_acks WHERE device_id = ?",
            &[DbValue::text(device_id)],
        )
        .await?;
    rows.into_iter()
        .map(|row| row.string("notice_id"))
        .collect()
}
