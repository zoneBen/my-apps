use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

fn map_file(row: DbRow) -> Result<FileRecord, DbError> {
    Ok(FileRecord {
        id: row.string("id")?,
        storage_key: row.string("storage_key")?,
        original_name: row.string("original_name")?,
        content_type: row.string("content_type")?,
        size_bytes: row.i64("size_bytes")?,
        sha256: row.string("sha256")?,
        visibility: row.string("visibility")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

fn map_upload(row: DbRow) -> Result<UploadSession, DbError> {
    Ok(UploadSession {
        id: row.string("id")?,
        filename: row.string("filename")?,
        content_type: row.string("content_type")?,
        size_bytes: row.i64("size_bytes")?,
        sha256: row.string("sha256")?,
        chunk_size: row.i64("chunk_size")?,
        total_chunks: row.i64("total_chunks")?,
        purpose: row.string("purpose")?,
        status: row.string("status")?,
        file_id: row.opt_string("file_id")?,
        expires_at: row.i64("expires_at")?,
        completed_at: row.opt_i64("completed_at")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn insert_file<E: DbAccess + ?Sized>(
    exec: &mut E,
    file: &FileRecord,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO files \
         (id, storage_key, original_name, content_type, size_bytes, sha256, visibility, \
          created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&file.id),
            DbValue::text(&file.storage_key),
            DbValue::text(&file.original_name),
            DbValue::text(&file.content_type),
            DbValue::int(file.size_bytes),
            DbValue::text(&file.sha256),
            DbValue::text(&file.visibility),
            DbValue::int(file.created_at),
            DbValue::int(file.updated_at),
        ],
    )
    .await?;
    Ok(())
}

pub async fn get_file<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<FileRecord>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, storage_key, original_name, content_type, size_bytes, sha256, visibility, \
             created_at, updated_at FROM files WHERE id = ?",
            &[DbValue::text(id)],
        )
        .await?;
    row.map(map_file).transpose()
}

pub async fn mark_files_public<E: DbAccess + ?Sized>(
    exec: &mut E,
    ids: &[String],
    now: i64,
) -> Result<(), DbError> {
    let mut seen: Vec<&str> = Vec::new();
    for id in ids {
        if id.is_empty() || seen.contains(&id.as_str()) {
            continue;
        }
        seen.push(id.as_str());
        exec.execute(
            "UPDATE files SET visibility = 'public', updated_at = ? WHERE id = ?",
            &[DbValue::int(now), DbValue::text(id)],
        )
        .await?;
    }
    Ok(())
}

pub async fn file_in_use<E: DbAccess + ?Sized>(
    exec: &mut E,
    file_id: &str,
) -> Result<bool, DbError> {
    let row = exec
        .fetch_one(
            "SELECT \
             (SELECT COUNT(*) FROM product_media WHERE file_id = ?) + \
             (SELECT COUNT(*) FROM product_media WHERE poster_file_id = ?) + \
             (SELECT COUNT(*) FROM release_artifacts WHERE file_id = ?) + \
             (SELECT COUNT(*) FROM products WHERE cover_file_id = ? OR video_file_id = ? \
              OR video_poster_file_id = ?) + \
             (SELECT COUNT(*) FROM splash_ads WHERE media_file_id = ?) AS refs",
            &[
                DbValue::text(file_id),
                DbValue::text(file_id),
                DbValue::text(file_id),
                DbValue::text(file_id),
                DbValue::text(file_id),
                DbValue::text(file_id),
                DbValue::text(file_id),
            ],
        )
        .await?;
    Ok(row.i64("refs")? > 0)
}

pub async fn delete_file_row<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM files WHERE id = ?", &[DbValue::text(id)])
        .await
}

pub async fn insert_upload_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewUploadSession,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO upload_sessions \
         (id, filename, content_type, size_bytes, sha256, chunk_size, total_chunks, purpose, \
          status, expires_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'uploading', ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.filename),
            DbValue::text(&new.content_type),
            DbValue::int(new.size_bytes),
            DbValue::text(&new.sha256),
            DbValue::int(new.chunk_size),
            DbValue::int(new.total_chunks),
            DbValue::text(&new.purpose),
            DbValue::int(new.expires_at),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(())
}

pub async fn get_upload_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<UploadSession>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, filename, content_type, size_bytes, sha256, chunk_size, total_chunks, \
             purpose, status, file_id, expires_at, completed_at, created_at, updated_at \
             FROM upload_sessions WHERE id = ?",
            &[DbValue::text(id)],
        )
        .await?;
    row.map(map_upload).transpose()
}

pub async fn update_upload_status<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    status: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE upload_sessions SET status = ?, updated_at = ? WHERE id = ?",
        &[DbValue::text(status), DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn complete_upload_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    file_id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE upload_sessions SET status = 'completed', file_id = ?, completed_at = ?, \
         updated_at = ? WHERE id = ?",
        &[
            DbValue::text(file_id),
            DbValue::int(now),
            DbValue::int(now),
            DbValue::text(id),
        ],
    )
    .await
}

/// Mark expired in-progress upload sessions as expired and return their IDs
/// so the storage layer can remove temporary chunks.
pub async fn expire_upload_sessions<E: DbAccess + ?Sized>(
    exec: &mut E,
    now: i64,
) -> Result<Vec<String>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT id FROM upload_sessions \
             WHERE status = 'uploading' AND expires_at <= ? LIMIT 500",
            &[DbValue::int(now)],
        )
        .await?;
    let mut ids = Vec::with_capacity(rows.len());
    for row in rows {
        let id = row.string("id")?;
        exec.execute(
            "UPDATE upload_sessions SET status = 'expired', updated_at = ? WHERE id = ?",
            &[DbValue::int(now), DbValue::text(&id)],
        )
        .await?;
        ids.push(id);
    }
    Ok(ids)
}

pub async fn increment_download_counts<E: DbAccess + ?Sized>(
    exec: &mut E,
    file_id: &str,
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "UPDATE release_artifacts SET download_count = download_count + 1, updated_at = ? \
         WHERE file_id = ?",
        &[DbValue::int(now), DbValue::text(file_id)],
    )
    .await?;
    exec.execute(
        "UPDATE products SET download_count = download_count + 1, updated_at = ? \
         WHERE id IN (SELECT r.product_id FROM releases r \
                      JOIN release_artifacts a ON a.release_id = r.id WHERE a.file_id = ?)",
        &[DbValue::int(now), DbValue::text(file_id)],
    )
    .await?;
    let rows = exec
        .fetch_all(
            "SELECT DISTINCT r.product_id AS product_id FROM releases r \
             JOIN release_artifacts a ON a.release_id = r.id WHERE a.file_id = ?",
            &[DbValue::text(file_id)],
        )
        .await?;
    let bucket = crate::repo::metrics::hour_bucket(now);
    for row in rows {
        let product_id = row.string("product_id")?;
        crate::repo::metrics::increment_hourly_downloads(exec, &product_id, bucket, 1).await?;
    }
    Ok(())
}
