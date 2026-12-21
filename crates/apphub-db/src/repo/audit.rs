use super::pagination;
use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

fn map_audit(row: DbRow) -> Result<AuditLog, DbError> {
    Ok(AuditLog {
        id: row.string("id")?,
        actor_type: row.string("actor_type")?,
        actor_id: row.opt_string("actor_id")?,
        action: row.string("action")?,
        resource_type: row.string("resource_type")?,
        resource_id: row.opt_string("resource_id")?,
        summary: row.string("summary")?,
        detail_json: row.opt_string("detail_json")?,
        created_at: row.i64("created_at")?,
    })
}

pub async fn insert_audit<E: DbAccess + ?Sized>(
    exec: &mut E,
    entry: &NewAudit,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO audit_logs \
         (id, actor_type, actor_id, action, resource_type, resource_id, summary, detail_json, \
          ip_hash, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&entry.id),
            DbValue::text(&entry.actor_type),
            DbValue::text_opt(entry.actor_id.clone()),
            DbValue::text(&entry.action),
            DbValue::text(&entry.resource_type),
            DbValue::text_opt(entry.resource_id.clone()),
            DbValue::text(&entry.summary),
            DbValue::text_opt(entry.detail_json.clone()),
            DbValue::text_opt(entry.ip_hash.clone()),
            DbValue::int(entry.created_at),
        ],
    )
    .await?;
    Ok(())
}

fn audit_where(filter: &AuditFilter) -> (String, Vec<DbValue>) {
    let mut conditions: Vec<&str> = Vec::new();
    let mut args: Vec<DbValue> = Vec::new();

    if let Some(actor_type) = filter.actor_type.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("actor_type = ?");
        args.push(DbValue::text(actor_type));
    }
    if let Some(actor_id) = filter
        .actor_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        conditions.push("actor_id = ?");
        args.push(DbValue::text(actor_id));
    }
    if let Some(action) = filter
        .action
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        conditions.push("action = ?");
        args.push(DbValue::text(action));
    }
    if let Some(resource_type) = filter
        .resource_type
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        conditions.push("resource_type = ?");
        args.push(DbValue::text(resource_type));
    }
    if let Some(from_ms) = filter.from_ms {
        conditions.push("created_at >= ?");
        args.push(DbValue::int(from_ms));
    }
    if let Some(to_ms) = filter.to_ms {
        conditions.push("created_at <= ?");
        args.push(DbValue::int(to_ms));
    }

    let clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };
    (clause, args)
}

pub async fn list_audit_logs<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &AuditFilter,
) -> Result<(Vec<AuditLog>, i64), DbError> {
    let (page, page_size) = pagination(filter.page, filter.page_size);
    let (where_clause, args) = audit_where(filter);

    let count_sql = format!("SELECT COUNT(*) AS count FROM audit_logs{where_clause}");
    let total = exec.fetch_one(&count_sql, &args).await?.i64("count")?;

    let mut query_args = args;
    query_args.push(DbValue::int(page_size));
    query_args.push(DbValue::int((page - 1) * page_size));
    let sql = format!(
        "SELECT id, actor_type, actor_id, action, resource_type, resource_id, summary, \
         detail_json, created_at FROM audit_logs{where_clause} \
         ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let rows = exec.fetch_all(&sql, &query_args).await?;
    let items = rows
        .into_iter()
        .map(map_audit)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, total))
}

/// List filtered audit logs without pagination (bounded by `limit`) for CSV export.
pub async fn list_audit_logs_export<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &AuditFilter,
    limit: i64,
) -> Result<Vec<AuditLog>, DbError> {
    let (where_clause, mut args) = audit_where(filter);
    args.push(DbValue::int(limit.clamp(1, 20_000)));
    let sql = format!(
        "SELECT id, actor_type, actor_id, action, resource_type, resource_id, summary, \
         detail_json, created_at FROM audit_logs{where_clause} \
         ORDER BY created_at DESC, id DESC LIMIT ?"
    );
    let rows = exec.fetch_all(&sql, &args).await?;
    rows.into_iter().map(map_audit).collect()
}
