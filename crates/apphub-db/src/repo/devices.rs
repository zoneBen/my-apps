use super::{like_pattern, pagination};
use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const DEVICE_COLUMNS: &str = "id, product_id, device_id, platform, arch, os_version, \
channel_id, current_version, first_seen_at, installed_at, last_seen_at, uninstalled_at, \
last_ip_hash, created_at, updated_at";

fn map_device(row: DbRow) -> Result<Device, DbError> {
    Ok(Device {
        id: row.string("id")?,
        product_id: row.string("product_id")?,
        device_id: row.string("device_id")?,
        platform: row.string("platform")?,
        arch: row.string("arch")?,
        os_version: row.opt_string("os_version")?,
        channel_id: row.opt_string("channel_id")?,
        current_version: row.opt_string("current_version")?,
        first_seen_at: row.i64("first_seen_at")?,
        installed_at: row.i64("installed_at")?,
        last_seen_at: row.i64("last_seen_at")?,
        uninstalled_at: row.opt_i64("uninstalled_at")?,
        last_ip_hash: row.opt_string("last_ip_hash")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

fn map_event(row: DbRow) -> Result<DeviceEvent, DbError> {
    Ok(DeviceEvent {
        id: row.string("id")?,
        product_id: row.string("product_id")?,
        device_id: row.string("device_id")?,
        event_type: row.string("event_type")?,
        from_version: row.opt_string("from_version")?,
        to_version: row.opt_string("to_version")?,
        occurred_at: row.i64("occurred_at")?,
        created_at: row.i64("created_at")?,
    })
}

pub async fn get_device_by_device_id<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    device_id: &str,
) -> Result<Option<Device>, DbError> {
    let sql =
        format!("SELECT {DEVICE_COLUMNS} FROM devices WHERE product_id = ? AND device_id = ?");
    let row = exec
        .fetch_optional(&sql, &[DbValue::text(product_id), DbValue::text(device_id)])
        .await?;
    row.map(map_device).transpose()
}

pub async fn insert_device<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewDevice,
) -> Result<Device, DbError> {
    exec.execute(
        "INSERT INTO devices \
         (id, product_id, device_id, platform, arch, os_version, channel_id, current_version, \
          first_seen_at, installed_at, last_seen_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.product_id),
            DbValue::text(&new.device_id),
            DbValue::text(&new.platform),
            DbValue::text(&new.arch),
            DbValue::text_opt(new.os_version.clone()),
            DbValue::text_opt(new.channel_id.clone()),
            DbValue::text_opt(new.current_version.clone()),
            DbValue::int(new.now),
            DbValue::int(new.now),
            DbValue::int(new.now),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(Device {
        id: new.id.clone(),
        product_id: new.product_id.clone(),
        device_id: new.device_id.clone(),
        platform: new.platform.clone(),
        arch: new.arch.clone(),
        os_version: new.os_version.clone(),
        channel_id: new.channel_id.clone(),
        current_version: new.current_version.clone(),
        first_seen_at: new.now,
        installed_at: new.now,
        last_seen_at: new.now,
        uninstalled_at: None,
        last_ip_hash: None,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub struct DeviceUpdate<'a> {
    pub id: &'a str,
    pub platform: &'a str,
    pub arch: &'a str,
    pub os_version: Option<String>,
    pub channel_id: Option<String>,
    pub current_version: Option<String>,
    pub now: i64,
}

pub async fn update_device_active<E: DbAccess + ?Sized>(
    exec: &mut E,
    update: &DeviceUpdate<'_>,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE devices SET platform = ?, arch = ?, os_version = ?, channel_id = ?, \
         current_version = ?, last_seen_at = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(update.platform),
            DbValue::text(update.arch),
            DbValue::text_opt(update.os_version.clone()),
            DbValue::text_opt(update.channel_id.clone()),
            DbValue::text_opt(update.current_version.clone()),
            DbValue::int(update.now),
            DbValue::int(update.now),
            DbValue::text(update.id),
        ],
    )
    .await
}

pub async fn reinstall_device<E: DbAccess + ?Sized>(
    exec: &mut E,
    update: &DeviceUpdate<'_>,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE devices SET platform = ?, arch = ?, os_version = ?, channel_id = ?, \
         current_version = ?, installed_at = ?, last_seen_at = ?, uninstalled_at = NULL, \
         updated_at = ? WHERE id = ?",
        &[
            DbValue::text(update.platform),
            DbValue::text(update.arch),
            DbValue::text_opt(update.os_version.clone()),
            DbValue::text_opt(update.channel_id.clone()),
            DbValue::text_opt(update.current_version.clone()),
            DbValue::int(update.now),
            DbValue::int(update.now),
            DbValue::int(update.now),
            DbValue::text(update.id),
        ],
    )
    .await
}

pub async fn mark_device_uninstalled<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE devices SET uninstalled_at = ?, updated_at = ? \
         WHERE id = ? AND uninstalled_at IS NULL",
        &[DbValue::int(now), DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn insert_device_event<E: DbAccess + ?Sized>(
    exec: &mut E,
    event: &NewDeviceEvent,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO device_events \
         (id, product_id, device_id, event_type, from_version, to_version, occurred_at, \
          created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&event.id),
            DbValue::text(&event.product_id),
            DbValue::text(&event.device_id),
            DbValue::text(&event.event_type),
            DbValue::text_opt(event.from_version.clone()),
            DbValue::text_opt(event.to_version.clone()),
            DbValue::int(event.occurred_at),
            DbValue::int(event.occurred_at),
        ],
    )
    .await?;
    Ok(())
}

pub async fn online_count<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    online_cutoff: i64,
) -> Result<i64, DbError> {
    let row = exec
        .fetch_one(
            "SELECT COUNT(*) AS total FROM devices \
             WHERE product_id = ? AND uninstalled_at IS NULL AND last_seen_at >= ?",
            &[DbValue::text(product_id), DbValue::int(online_cutoff)],
        )
        .await?;
    row.i64("total")
}

pub async fn product_live_stats<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    online_cutoff: i64,
) -> Result<ProductLiveStats, DbError> {
    let row = exec
        .fetch_one(
            "SELECT \
             (SELECT COUNT(*) FROM devices WHERE product_id = ? AND uninstalled_at IS NULL \
              AND last_seen_at >= ?) AS online, \
             (SELECT COUNT(*) FROM devices WHERE product_id = ? \
              AND uninstalled_at IS NULL) AS installed, \
             (SELECT COUNT(*) FROM device_events WHERE product_id = ? \
              AND event_type = 'install') AS total_installs, \
             (SELECT COUNT(*) FROM device_events WHERE product_id = ? \
              AND event_type = 'uninstall') AS total_uninstalls",
            &[
                DbValue::text(product_id),
                DbValue::int(online_cutoff),
                DbValue::text(product_id),
                DbValue::text(product_id),
                DbValue::text(product_id),
            ],
        )
        .await?;
    Ok(ProductLiveStats {
        online: row.i64("online")?,
        installed: row.i64("installed")?,
        total_installs: row.i64("total_installs")?,
        total_uninstalls: row.i64("total_uninstalls")?,
    })
}

pub async fn list_devices<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &DeviceListFilter,
) -> Result<(Vec<Device>, i64), DbError> {
    let (page, page_size) = pagination(filter.page, filter.page_size);
    let cutoff = filter.now - filter.online_window_ms;
    let mut conditions: Vec<&str> = vec!["product_id = ?"];
    let mut args: Vec<DbValue> = vec![DbValue::text(&filter.product_id)];

    match filter.online {
        Some(true) => {
            conditions.push("uninstalled_at IS NULL AND last_seen_at >= ?");
            args.push(DbValue::int(cutoff));
        }
        Some(false) => {
            conditions.push("(uninstalled_at IS NOT NULL OR last_seen_at < ?)");
            args.push(DbValue::int(cutoff));
        }
        None => {}
    }
    if let Some(version) = filter.version.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("current_version = ?");
        args.push(DbValue::text(version));
    }
    if let Some(channel_id) = filter.channel_id.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("channel_id = ?");
        args.push(DbValue::text(channel_id));
    }
    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        conditions.push("device_id LIKE ? ESCAPE '!'");
        args.push(DbValue::text(like_pattern(q)));
    }
    let where_clause = format!(" WHERE {}", conditions.join(" AND "));

    let total = exec
        .fetch_one(
            &format!("SELECT COUNT(*) AS total FROM devices{where_clause}"),
            &args,
        )
        .await?
        .i64("total")?;

    let mut query_args = args;
    query_args.push(DbValue::int(page_size));
    query_args.push(DbValue::int((page - 1) * page_size));
    let sql = format!(
        "SELECT {DEVICE_COLUMNS} FROM devices{where_clause} \
         ORDER BY last_seen_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let rows = exec.fetch_all(&sql, &query_args).await?;
    let items = rows
        .into_iter()
        .map(map_device)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, total))
}

pub async fn list_device_events<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    page: i64,
    page_size: i64,
) -> Result<(Vec<DeviceEvent>, i64), DbError> {
    let (page, page_size) = pagination(page, page_size);
    let total = exec
        .fetch_one(
            "SELECT COUNT(*) AS total FROM device_events WHERE product_id = ?",
            &[DbValue::text(product_id)],
        )
        .await?
        .i64("total")?;
    let rows = exec
        .fetch_all(
            "SELECT id, product_id, device_id, event_type, from_version, to_version, \
             occurred_at, created_at FROM device_events WHERE product_id = ? \
             ORDER BY occurred_at DESC, id DESC LIMIT ? OFFSET ?",
            &[
                DbValue::text(product_id),
                DbValue::int(page_size),
                DbValue::int((page - 1) * page_size),
            ],
        )
        .await?;
    let items = rows
        .into_iter()
        .map(map_event)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, total))
}

async fn scalar<E: DbAccess + ?Sized>(
    exec: &mut E,
    sql: &str,
    args: &[DbValue],
) -> Result<i64, DbError> {
    exec.fetch_one(sql, args).await?.i64("total")
}

pub async fn global_overview<E: DbAccess + ?Sized>(
    exec: &mut E,
    online_cutoff: i64,
    day_start_ms: i64,
) -> Result<DashboardOverview, DbError> {
    let products_total = scalar(exec, "SELECT COUNT(*) AS total FROM products", &[]).await?;
    let products_published = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM products WHERE status = 'published'",
        &[],
    )
    .await?;
    let draft_releases = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM releases WHERE status = 'draft'",
        &[],
    )
    .await?;
    let online_total = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM devices \
         WHERE uninstalled_at IS NULL AND last_seen_at >= ?",
        &[DbValue::int(online_cutoff)],
    )
    .await?;
    let installed_total = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM devices WHERE uninstalled_at IS NULL",
        &[],
    )
    .await?;
    let today_new_installs = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM device_events \
         WHERE event_type = 'install' AND occurred_at >= ?",
        &[DbValue::int(day_start_ms)],
    )
    .await?;
    let today_uninstalls = scalar(
        exec,
        "SELECT COUNT(*) AS total FROM device_events \
         WHERE event_type = 'uninstall' AND occurred_at >= ?",
        &[DbValue::int(day_start_ms)],
    )
    .await?;
    let today_views = scalar(
        exec,
        "SELECT COALESCE(SUM(views), 0) AS total FROM metrics_hourly WHERE bucket_start_ms >= ?",
        &[DbValue::int(day_start_ms)],
    )
    .await?;
    let today_likes_delta = scalar(
        exec,
        "SELECT COALESCE(SUM(likes_delta), 0) AS total FROM metrics_hourly \
         WHERE bucket_start_ms >= ?",
        &[DbValue::int(day_start_ms)],
    )
    .await?;
    let today_downloads = scalar(
        exec,
        "SELECT COALESCE(SUM(downloads), 0) AS total FROM metrics_hourly \
         WHERE bucket_start_ms >= ?",
        &[DbValue::int(day_start_ms)],
    )
    .await?;

    Ok(DashboardOverview {
        products_total,
        products_published,
        draft_releases,
        online_total,
        installed_total,
        today_new_installs,
        today_uninstalls,
        today_views,
        today_likes_delta,
        today_downloads,
    })
}
