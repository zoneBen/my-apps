use super::pagination;
use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const RELEASE_COLUMNS: &str = "id, product_id, channel_id, version, platform, arch, title, \
notes_md, status, mandatory, min_supported_version, rollout_percent, published_at, \
created_at, updated_at";

fn map_release(row: DbRow) -> Result<Release, DbError> {
    Ok(Release {
        id: row.string("id")?,
        product_id: row.string("product_id")?,
        channel_id: row.string("channel_id")?,
        version: row.string("version")?,
        platform: row.string("platform")?,
        arch: row.string("arch")?,
        title: row.string("title")?,
        notes_md: row.string("notes_md")?,
        status: row.string("status")?,
        mandatory: row.bool("mandatory")?,
        min_supported_version: row.opt_string("min_supported_version")?,
        rollout_percent: row.i64("rollout_percent")?,
        published_at: row.opt_i64("published_at")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

fn map_artifact(row: DbRow) -> Result<ReleaseArtifact, DbError> {
    Ok(ReleaseArtifact {
        id: row.string("id")?,
        release_id: row.string("release_id")?,
        file_id: row.opt_string("file_id")?,
        external_url: row.opt_string("external_url")?,
        name: row.string("name")?,
        kind: row.string("kind")?,
        size_bytes: row.i64("size_bytes")?,
        sha256: row.string("sha256")?,
        signature: row.opt_string("signature")?,
        sort_order: row.i64("sort_order")?,
        download_count: row.i64("download_count")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn create_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewRelease,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO releases \
         (id, product_id, channel_id, version, platform, arch, title, notes_md, status, \
          mandatory, min_supported_version, rollout_percent, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'draft', ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.product_id),
            DbValue::text(&new.channel_id),
            DbValue::text(&new.version),
            DbValue::text(&new.platform),
            DbValue::text(&new.arch),
            DbValue::text(&new.title),
            DbValue::text(&new.notes_md),
            DbValue::bool(new.mandatory),
            DbValue::text_opt(new.min_supported_version.clone()),
            DbValue::int(new.rollout_percent),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(())
}

pub async fn get_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<Release>, DbError> {
    let sql = format!("SELECT {RELEASE_COLUMNS} FROM releases WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_release).transpose()
}

pub async fn list_releases<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &ReleaseFilter,
) -> Result<(Vec<Release>, i64), DbError> {
    let (page, page_size) = pagination(filter.page, filter.page_size);
    let mut conditions: Vec<&str> = Vec::new();
    let mut args: Vec<DbValue> = Vec::new();

    if let Some(product_id) = filter.product_id.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("product_id = ?");
        args.push(DbValue::text(product_id));
    }
    if let Some(channel_id) = filter.channel_id.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("channel_id = ?");
        args.push(DbValue::text(channel_id));
    }
    if let Some(platform) = filter.platform.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("platform = ?");
        args.push(DbValue::text(platform));
    }
    if let Some(arch) = filter.arch.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("arch = ?");
        args.push(DbValue::text(arch));
    }
    if let Some(status) = filter.status.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("status = ?");
        args.push(DbValue::text(status));
    }
    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };

    let total = exec
        .fetch_one(
            &format!("SELECT COUNT(*) AS count FROM releases{where_clause}"),
            &args,
        )
        .await?
        .i64("count")?;

    let mut query_args = args;
    query_args.push(DbValue::int(page_size));
    query_args.push(DbValue::int((page - 1) * page_size));
    let sql = format!(
        "SELECT {RELEASE_COLUMNS} FROM releases{where_clause} \
         ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let rows = exec.fetch_all(&sql, &query_args).await?;
    let items = rows
        .into_iter()
        .map(map_release)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, total))
}

pub async fn update_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateReleaseRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE releases SET title = ?, notes_md = ?, mandatory = ?, \
         min_supported_version = ?, rollout_percent = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(&update.title),
            DbValue::text(&update.notes_md),
            DbValue::bool(update.mandatory),
            DbValue::text_opt(update.min_supported_version.clone()),
            DbValue::int(update.rollout_percent),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_release<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM releases WHERE id = ?", &[DbValue::text(id)])
        .await
}

pub async fn publish_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE releases SET status = 'published', published_at = ?, updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn yank_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE releases SET status = 'yanked', updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn add_artifact<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewArtifact,
) -> Result<ReleaseArtifact, DbError> {
    exec.execute(
        "INSERT INTO release_artifacts \
         (id, release_id, file_id, external_url, name, kind, size_bytes, sha256, signature, \
          sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.release_id),
            DbValue::text_opt(new.file_id.clone()),
            DbValue::text_opt(new.external_url.clone()),
            DbValue::text(&new.name),
            DbValue::text(&new.kind),
            DbValue::int(new.size_bytes),
            DbValue::text(&new.sha256),
            DbValue::text_opt(new.signature.clone()),
            DbValue::int(new.sort_order),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(ReleaseArtifact {
        id: new.id.clone(),
        release_id: new.release_id.clone(),
        file_id: new.file_id.clone(),
        external_url: new.external_url.clone(),
        name: new.name.clone(),
        kind: new.kind.clone(),
        size_bytes: new.size_bytes,
        sha256: new.sha256.clone(),
        signature: new.signature.clone(),
        sort_order: new.sort_order,
        download_count: 0,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub async fn list_artifacts<E: DbAccess + ?Sized>(
    exec: &mut E,
    release_id: &str,
) -> Result<Vec<ReleaseArtifact>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT id, release_id, file_id, external_url, name, kind, size_bytes, sha256, \
             signature, sort_order, download_count, created_at, updated_at FROM release_artifacts \
             WHERE release_id = ? ORDER BY sort_order ASC, created_at ASC, id ASC",
            &[DbValue::text(release_id)],
        )
        .await?;
    rows.into_iter().map(map_artifact).collect()
}

pub async fn get_artifact<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<ReleaseArtifact>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, release_id, file_id, external_url, name, kind, size_bytes, sha256, \
             signature, sort_order, download_count, created_at, updated_at FROM release_artifacts \
             WHERE id = ?",
            &[DbValue::text(id)],
        )
        .await?;
    row.map(map_artifact).transpose()
}

pub async fn update_artifact<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateArtifactRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE release_artifacts SET name = ?, kind = ?, signature = ?, sort_order = ?, \
         updated_at = ? WHERE id = ?",
        &[
            DbValue::text(&update.name),
            DbValue::text(&update.kind),
            DbValue::text_opt(update.signature.clone()),
            DbValue::int(update.sort_order),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_artifact<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM release_artifacts WHERE id = ?",
        &[DbValue::text(id)],
    )
    .await
}

pub async fn count_artifacts<E: DbAccess + ?Sized>(
    exec: &mut E,
    release_id: &str,
) -> Result<i64, DbError> {
    let row = exec
        .fetch_one(
            "SELECT COUNT(*) AS count FROM release_artifacts WHERE release_id = ?",
            &[DbValue::text(release_id)],
        )
        .await?;
    row.i64("count")
}

pub async fn artifact_file_ids<E: DbAccess + ?Sized>(
    exec: &mut E,
    release_id: &str,
) -> Result<Vec<String>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT file_id FROM release_artifacts WHERE release_id = ? AND file_id IS NOT NULL",
            &[DbValue::text(release_id)],
        )
        .await?;
    rows.into_iter().map(|row| row.string("file_id")).collect()
}

pub async fn mark_release_artifacts_public<E: DbAccess + ?Sized>(
    exec: &mut E,
    release_id: &str,
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "UPDATE files SET visibility = 'public', updated_at = ? \
         WHERE id IN (SELECT file_id FROM release_artifacts WHERE release_id = ? AND file_id IS NOT NULL)",
        &[DbValue::int(now), DbValue::text(release_id)],
    )
    .await?;
    Ok(())
}

pub async fn list_published_releases<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    platform: Option<&str>,
    arch: Option<&str>,
    channel_slug: Option<&str>,
) -> Result<Vec<Release>, DbError> {
    let mut conditions: Vec<&str> = vec!["r.product_id = ?", "r.status = 'published'"];
    let mut args: Vec<DbValue> = vec![DbValue::text(product_id)];

    if let Some(platform) = platform.filter(|value| !value.is_empty()) {
        conditions.push("r.platform = ?");
        args.push(DbValue::text(platform));
    }
    if let Some(arch) = arch.filter(|value| !value.is_empty()) {
        conditions.push("r.arch = ?");
        args.push(DbValue::text(arch));
    }
    if let Some(channel_slug) = channel_slug.filter(|value| !value.is_empty()) {
        conditions.push("c.slug = ?");
        args.push(DbValue::text(channel_slug));
    }

    let sql = format!(
        "SELECT r.id, r.product_id, r.channel_id, r.version, r.platform, r.arch, r.title, \
         r.notes_md, r.status, r.mandatory, r.min_supported_version, r.rollout_percent, \
         r.published_at, r.created_at, r.updated_at \
         FROM releases r JOIN channels c ON c.id = r.channel_id \
         WHERE {} ORDER BY COALESCE(r.published_at, 0) DESC, r.created_at DESC LIMIT 100",
        conditions.join(" AND ")
    );
    let rows = exec.fetch_all(&sql, &args).await?;
    rows.into_iter().map(map_release).collect()
}

pub async fn list_published_for_target<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    channel_id: &str,
    platform: &str,
    arch: &str,
) -> Result<Vec<Release>, DbError> {
    let sql = format!(
        "SELECT {RELEASE_COLUMNS} FROM releases WHERE product_id = ? AND channel_id = ? \
         AND platform = ? AND arch = ? AND status = 'published'"
    );
    let rows = exec
        .fetch_all(
            &sql,
            &[
                DbValue::text(product_id),
                DbValue::text(channel_id),
                DbValue::text(platform),
                DbValue::text(arch),
            ],
        )
        .await?;
    rows.into_iter().map(map_release).collect()
}
