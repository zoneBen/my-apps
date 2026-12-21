use super::{like_pattern, pagination};
use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

const PRODUCT_COLUMNS: &str = "id, slug, name, summary, description_md, type, status, \
category_id, cover_file_id, video_file_id, video_poster_file_id, featured, featured_rank, \
hidden, app_key, app_secret, signing_public_key, require_client_signature, like_count, \
view_count, download_count, hot_score, published_at, created_at, updated_at";

fn map_product(row: DbRow) -> Result<Product, DbError> {
    Ok(Product {
        id: row.string("id")?,
        slug: row.string("slug")?,
        name: row.string("name")?,
        summary: row.string("summary")?,
        description_md: row.string("description_md")?,
        product_type: row.string("type")?,
        status: row.string("status")?,
        category_id: row.opt_string("category_id")?,
        cover_file_id: row.opt_string("cover_file_id")?,
        video_file_id: row.opt_string("video_file_id")?,
        video_poster_file_id: row.opt_string("video_poster_file_id")?,
        featured: row.bool("featured")?,
        featured_rank: row.i64("featured_rank")?,
        hidden: row.bool("hidden")?,
        app_key: row.string("app_key")?,
        app_secret: row.string("app_secret")?,
        signing_public_key: row.opt_string("signing_public_key")?,
        require_client_signature: row.bool("require_client_signature")?,
        like_count: row.i64("like_count")?,
        view_count: row.i64("view_count")?,
        download_count: row.i64("download_count")?,
        hot_score: row.f64("hot_score")?,
        published_at: row.opt_i64("published_at")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

fn map_media(row: DbRow) -> Result<ProductMedia, DbError> {
    Ok(ProductMedia {
        id: row.string("id")?,
        product_id: row.string("product_id")?,
        kind: row.string("kind")?,
        file_id: row.string("file_id")?,
        poster_file_id: row.opt_string("poster_file_id")?,
        alt_text: row.string("alt_text")?,
        sort_order: row.i64("sort_order")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn create_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewProduct,
    tags: &[String],
) -> Result<Product, DbError> {
    exec.execute(
        "INSERT INTO products \
         (id, slug, name, summary, description_md, type, status, category_id, cover_file_id, \
          video_file_id, video_poster_file_id, featured, featured_rank, hidden, app_key, \
          app_secret, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'draft', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.slug),
            DbValue::text(&new.name),
            DbValue::text(&new.summary),
            DbValue::text(&new.description_md),
            DbValue::text(&new.product_type),
            DbValue::text_opt(new.category_id.clone()),
            DbValue::text_opt(new.cover_file_id.clone()),
            DbValue::text_opt(new.video_file_id.clone()),
            DbValue::text_opt(new.video_poster_file_id.clone()),
            DbValue::bool(new.featured),
            DbValue::int(new.featured_rank),
            DbValue::bool(new.hidden),
            DbValue::text(&new.app_key),
            DbValue::text(&new.app_secret),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    replace_product_tags(exec, &new.id, tags).await?;
    Ok(Product {
        id: new.id.clone(),
        slug: new.slug.clone(),
        name: new.name.clone(),
        summary: new.summary.clone(),
        description_md: new.description_md.clone(),
        product_type: new.product_type.clone(),
        status: "draft".to_owned(),
        category_id: new.category_id.clone(),
        cover_file_id: new.cover_file_id.clone(),
        video_file_id: new.video_file_id.clone(),
        video_poster_file_id: new.video_poster_file_id.clone(),
        featured: new.featured,
        featured_rank: new.featured_rank,
        hidden: new.hidden,
        app_key: new.app_key.clone(),
        app_secret: new.app_secret.clone(),
        signing_public_key: None,
        require_client_signature: false,
        like_count: 0,
        view_count: 0,
        download_count: 0,
        hot_score: 0.0,
        published_at: None,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub async fn get_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<Product>, DbError> {
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE id = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(id)]).await?;
    row.map(map_product).transpose()
}

pub async fn get_product_by_slug<E: DbAccess + ?Sized>(
    exec: &mut E,
    slug: &str,
) -> Result<Option<Product>, DbError> {
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE slug = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(slug)]).await?;
    row.map(map_product).transpose()
}

pub async fn get_product_by_app_key<E: DbAccess + ?Sized>(
    exec: &mut E,
    app_key: &str,
) -> Result<Option<Product>, DbError> {
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE app_key = ?");
    let row = exec.fetch_optional(&sql, &[DbValue::text(app_key)]).await?;
    row.map(map_product).transpose()
}

pub async fn update_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateProductRow,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET name = ?, summary = ?, description_md = ?, type = ?, \
         category_id = ?, cover_file_id = ?, video_file_id = ?, video_poster_file_id = ?, \
         featured = ?, featured_rank = ?, hidden = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(&update.name),
            DbValue::text(&update.summary),
            DbValue::text(&update.description_md),
            DbValue::text(&update.product_type),
            DbValue::text_opt(update.category_id.clone()),
            DbValue::text_opt(update.cover_file_id.clone()),
            DbValue::text_opt(update.video_file_id.clone()),
            DbValue::text_opt(update.video_poster_file_id.clone()),
            DbValue::bool(update.featured),
            DbValue::int(update.featured_rank),
            DbValue::bool(update.hidden),
            DbValue::int(update.updated_at),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn replace_product_tags<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    tags: &[String],
) -> Result<(), DbError> {
    exec.execute(
        "DELETE FROM product_tags WHERE product_id = ?",
        &[DbValue::text(product_id)],
    )
    .await?;
    for tag in tags {
        exec.execute(
            "INSERT INTO product_tags (product_id, tag) VALUES (?, ?)",
            &[DbValue::text(product_id), DbValue::text(tag)],
        )
        .await?;
    }
    Ok(())
}

pub async fn list_product_tags<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<String>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT tag FROM product_tags WHERE product_id = ? ORDER BY tag ASC",
            &[DbValue::text(product_id)],
        )
        .await?;
    rows.into_iter().map(|row| row.string("tag")).collect()
}

pub async fn list_related_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<Product>, DbError> {
    let sql = format!(
        "SELECT {PRODUCT_COLUMNS} FROM products \
         WHERE id IN (SELECT related_product_id FROM product_relations WHERE product_id = ?) \
         ORDER BY name ASC, id ASC"
    );
    let rows = exec.fetch_all(&sql, &[DbValue::text(product_id)]).await?;
    rows.into_iter().map(map_product).collect()
}

pub async fn list_published_related_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<Product>, DbError> {
    let sql = format!(
        "SELECT {PRODUCT_COLUMNS} FROM products \
         WHERE status = 'published' AND hidden = ? \
           AND id IN (SELECT related_product_id FROM product_relations WHERE product_id = ?) \
         ORDER BY COALESCE(published_at, 0) DESC, name ASC, id ASC"
    );
    let rows = exec
        .fetch_all(&sql, &[DbValue::bool(false), DbValue::text(product_id)])
        .await?;
    rows.into_iter().map(map_product).collect()
}

/// Replace outgoing relations for `product_id`.
///
/// Relations are directional: only this product shows the selected related
/// products; other products pointing to `product_id` are left untouched.
pub async fn replace_product_relations<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    related_ids: &[String],
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "DELETE FROM product_relations WHERE product_id = ?",
        &[DbValue::text(product_id)],
    )
    .await?;
    let mut seen: Vec<&str> = Vec::new();
    for related_id in related_ids {
        if related_id == product_id || seen.contains(&related_id.as_str()) {
            continue;
        }
        seen.push(related_id.as_str());
        exec.execute(
            "INSERT INTO product_relations (product_id, related_product_id, created_at) \
             VALUES (?, ?, ?)",
            &[
                DbValue::text(product_id),
                DbValue::text(related_id),
                DbValue::int(now),
            ],
        )
        .await?;
    }
    Ok(())
}

fn build_where(filter: &ProductFilter, public_only: bool) -> (String, Vec<DbValue>) {
    let mut conditions: Vec<&str> = Vec::new();
    let mut args: Vec<DbValue> = Vec::new();

    if public_only {
        conditions.push("status = 'published'");
        conditions.push("hidden = ?");
        args.push(DbValue::bool(false));
    } else if let Some(status) = filter.status.as_deref().filter(|value| !value.is_empty()) {
        conditions.push("status = ?");
        args.push(DbValue::text(status));
    }

    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        conditions.push("(LOWER(name) LIKE ? ESCAPE '!' OR LOWER(summary) LIKE ? ESCAPE '!')");
        let pattern = like_pattern(&q.to_lowercase());
        args.push(DbValue::text(pattern.clone()));
        args.push(DbValue::text(pattern));
    }
    if let Some(product_type) = filter.product_type.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("type = ?");
        args.push(DbValue::text(product_type));
    }
    if let Some(featured) = filter.featured {
        conditions.push("featured = ?");
        args.push(DbValue::bool(featured));
    }
    if let Some(category_id) = filter.category_id.as_deref().filter(|v| !v.is_empty()) {
        conditions.push("category_id = ?");
        args.push(DbValue::text(category_id));
    }
    if let Some(tag) = filter
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        conditions.push("id IN (SELECT product_id FROM product_tags WHERE tag = ?)");
        args.push(DbValue::text(tag.to_lowercase()));
    }

    let clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };
    (clause, args)
}

fn order_clause(sort: Option<&str>, public_only: bool) -> &'static str {
    if public_only {
        match sort {
            Some("hot") => "hot_score DESC, COALESCE(published_at, 0) DESC, id DESC",
            Some("likes") => "like_count DESC, COALESCE(published_at, 0) DESC, id DESC",
            Some("views") => "view_count DESC, COALESCE(published_at, 0) DESC, id DESC",
            Some("downloads") => "download_count DESC, COALESCE(published_at, 0) DESC, id DESC",
            _ => "COALESCE(published_at, 0) DESC, created_at DESC, id DESC",
        }
    } else {
        match sort {
            Some("created") => "created_at DESC, id DESC",
            Some("name") => "name ASC, id ASC",
            _ => "updated_at DESC, created_at DESC, id DESC",
        }
    }
}

async fn query_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &ProductFilter,
    public_only: bool,
) -> Result<(Vec<Product>, i64), DbError> {
    let (page, page_size) = pagination(filter.page, filter.page_size);
    let (where_clause, args) = build_where(filter, public_only);

    let total = exec
        .fetch_one(
            &format!("SELECT COUNT(*) AS count FROM products{where_clause}"),
            &args,
        )
        .await?
        .i64("count")?;

    let mut query_args = args;
    query_args.push(DbValue::int(page_size));
    query_args.push(DbValue::int((page - 1) * page_size));
    let order = order_clause(filter.sort.as_deref(), public_only);
    let sql = format!(
        "SELECT {PRODUCT_COLUMNS} FROM products{where_clause} ORDER BY {order} LIMIT ? OFFSET ?"
    );
    let rows = exec.fetch_all(&sql, &query_args).await?;
    let items = rows
        .into_iter()
        .map(map_product)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, total))
}

pub async fn list_admin_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &ProductFilter,
) -> Result<(Vec<Product>, i64), DbError> {
    query_products(exec, filter, false).await
}

pub async fn list_public_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    filter: &ProductFilter,
) -> Result<(Vec<Product>, i64), DbError> {
    query_products(exec, filter, true).await
}

async fn fetch_simple_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    where_clause: &str,
    order: &str,
    limit: i64,
) -> Result<Vec<Product>, DbError> {
    let sql = format!(
        "SELECT {PRODUCT_COLUMNS} FROM products WHERE status = 'published' AND hidden = ? AND {where_clause} \
         ORDER BY {order} LIMIT ?"
    );
    let rows = exec
        .fetch_all(
            &sql,
            &[DbValue::bool(false), DbValue::int(limit.clamp(1, 50))],
        )
        .await?;
    rows.into_iter().map(map_product).collect()
}

pub async fn home_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    limit: i64,
) -> Result<HomeProducts, DbError> {
    let featured = home_featured_products(exec, limit).await?;
    let latest = fetch_simple_products(
        exec,
        "1 = 1",
        "COALESCE(published_at, 0) DESC, created_at DESC",
        limit,
    )
    .await?;
    let hot = fetch_simple_products(
        exec,
        "1 = 1",
        "hot_score DESC, COALESCE(published_at, 0) DESC, id DESC",
        limit,
    )
    .await?;
    Ok(HomeProducts {
        featured,
        latest,
        hot,
    })
}

// The featured query uses a parameter for `featured = ?` but fetch_simple_products
// binds only the limit. Keep a dedicated implementation to avoid mismatched binds.
pub async fn home_featured_products<E: DbAccess + ?Sized>(
    exec: &mut E,
    limit: i64,
) -> Result<Vec<Product>, DbError> {
    let sql = format!(
        "SELECT {PRODUCT_COLUMNS} FROM products WHERE status = 'published' AND hidden = ? \
         AND featured = ? ORDER BY featured_rank ASC, COALESCE(published_at, 0) DESC, \
         id DESC LIMIT ?"
    );
    let rows = exec
        .fetch_all(
            &sql,
            &[
                DbValue::bool(false),
                DbValue::bool(true),
                DbValue::int(limit.clamp(1, 50)),
            ],
        )
        .await?;
    rows.into_iter().map(map_product).collect()
}

pub async fn list_public_product_sitemap<E: DbAccess + ?Sized>(
    exec: &mut E,
) -> Result<Vec<(String, Option<i64>)>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT slug, updated_at FROM products \
             WHERE status = 'published' AND hidden = ? \
             ORDER BY COALESCE(published_at, 0) DESC, id DESC LIMIT 10000",
            &[DbValue::bool(false)],
        )
        .await?;
    rows.into_iter()
        .map(|row| Ok((row.string("slug")?, row.opt_i64("updated_at")?)))
        .collect()
}

pub async fn publish_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET status = 'published', published_at = ?, updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn unpublish_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET status = 'draft', updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn archive_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET status = 'archived', updated_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(id)],
    )
    .await
}

pub async fn update_product_featured<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    featured: bool,
    featured_rank: i64,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET featured = ?, featured_rank = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::bool(featured),
            DbValue::int(featured_rank),
            DbValue::int(now),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn mark_product_assets_public<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    now: i64,
) -> Result<(), DbError> {
    exec.execute(
        "UPDATE files SET visibility = 'public', updated_at = ? WHERE id IN ( \
         SELECT cover_file_id FROM products WHERE id = ? AND cover_file_id IS NOT NULL \
         UNION SELECT video_file_id FROM products WHERE id = ? AND video_file_id IS NOT NULL \
         UNION SELECT video_poster_file_id FROM products WHERE id = ? \
         AND video_poster_file_id IS NOT NULL \
         UNION SELECT file_id FROM product_media WHERE product_id = ? \
         UNION SELECT poster_file_id FROM product_media WHERE product_id = ? \
         AND poster_file_id IS NOT NULL)",
        &[
            DbValue::int(now),
            DbValue::text(product_id),
            DbValue::text(product_id),
            DbValue::text(product_id),
            DbValue::text(product_id),
            DbValue::text(product_id),
        ],
    )
    .await?;
    Ok(())
}

pub async fn product_has_published_release<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<bool, DbError> {
    let row = exec
        .fetch_one(
            "SELECT COUNT(*) AS count FROM releases WHERE product_id = ? AND status = 'published'",
            &[DbValue::text(product_id)],
        )
        .await?;
    Ok(row.i64("count")? > 0)
}

pub async fn latest_version_for_product<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Option<String>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT r.version FROM releases r JOIN channels c ON c.id = r.channel_id \
             WHERE r.product_id = ? AND r.status = 'published' AND c.is_default = ? \
             ORDER BY COALESCE(r.published_at, 0) DESC, r.created_at DESC LIMIT 1",
            &[DbValue::text(product_id), DbValue::bool(true)],
        )
        .await?;
    row.map(|row| row.string("version")).transpose()
}

pub async fn release_summaries<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<ReleaseSummary>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT c.slug AS channel_slug, r.version, r.platform, r.arch, r.published_at \
             FROM releases r JOIN channels c ON c.id = r.channel_id \
             WHERE r.product_id = ? AND r.status = 'published' \
             ORDER BY COALESCE(r.published_at, 0) DESC, r.created_at DESC LIMIT 50",
            &[DbValue::text(product_id)],
        )
        .await?;
    rows.into_iter()
        .map(|row| {
            Ok(ReleaseSummary {
                channel_slug: row.string("channel_slug")?,
                version: row.string("version")?,
                platform: row.string("platform")?,
                arch: row.string("arch")?,
                published_at: row.opt_i64("published_at")?,
            })
        })
        .collect()
}

pub async fn list_product_media<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
) -> Result<Vec<ProductMedia>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT id, product_id, kind, file_id, poster_file_id, alt_text, sort_order, \
             created_at, updated_at FROM product_media WHERE product_id = ? \
             ORDER BY sort_order ASC, created_at ASC, id ASC",
            &[DbValue::text(product_id)],
        )
        .await?;
    rows.into_iter().map(map_media).collect()
}

pub async fn replace_product_media<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    items: &[NewProductMedia],
) -> Result<(), DbError> {
    exec.execute(
        "DELETE FROM product_media WHERE product_id = ?",
        &[DbValue::text(product_id)],
    )
    .await?;
    for item in items {
        exec.execute(
            "INSERT INTO product_media \
             (id, product_id, kind, file_id, poster_file_id, alt_text, sort_order, \
              created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                DbValue::text(&item.id),
                DbValue::text(&item.product_id),
                DbValue::text(&item.kind),
                DbValue::text(&item.file_id),
                DbValue::text_opt(item.poster_file_id.clone()),
                DbValue::text(&item.alt_text),
                DbValue::int(item.sort_order),
                DbValue::int(item.now),
                DbValue::int(item.now),
            ],
        )
        .await?;
    }
    Ok(())
}

/// Weights used by the "hot" ranking formula (see docs/02-data-model.md).
#[derive(Debug, Clone, Copy)]
pub struct HotWeights {
    pub like_weight: f64,
    pub view_weight: f64,
    pub download_weight: f64,
    pub gravity: f64,
}

impl Default for HotWeights {
    fn default() -> Self {
        Self {
            like_weight: 5.0,
            view_weight: 1.0,
            download_weight: 3.0,
            gravity: 1.5,
        }
    }
}

/// `score = (like*w_like + view*w_view + download*w_download) / (age_hours + 2)^gravity`
pub fn compute_hot_score(
    like_count: i64,
    view_count: i64,
    download_count: i64,
    published_at: Option<i64>,
    now: i64,
    weights: &HotWeights,
) -> f64 {
    let Some(published_at) = published_at else {
        return 0.0;
    };
    let age_hours = ((now - published_at).max(0) as f64) / 3_600_000.0;
    let numerator = weights.like_weight * like_count.max(0) as f64
        + weights.view_weight * view_count.max(0) as f64
        + weights.download_weight * download_count.max(0) as f64;
    let denominator = (age_hours + 2.0).powf(weights.gravity);
    if !denominator.is_finite() || denominator <= 0.0 {
        return 0.0;
    }
    let score = numerator / denominator;
    if score.is_finite() {
        score
    } else {
        0.0
    }
}

pub async fn set_hot_score<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    score: f64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE products SET hot_score = ? WHERE id = ?",
        &[DbValue::real(score), DbValue::text(product_id)],
    )
    .await
}

/// Recompute and persist `hot_score` for every published product.
pub async fn recompute_hot_scores<E: DbAccess + ?Sized>(
    exec: &mut E,
    weights: &HotWeights,
    now: i64,
) -> Result<u64, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT id, like_count, view_count, download_count, published_at \
             FROM products WHERE status = 'published'",
            &[],
        )
        .await?;
    let mut updated = 0u64;
    for row in rows {
        let id = row.string("id")?;
        let score = compute_hot_score(
            row.i64("like_count")?,
            row.i64("view_count")?,
            row.i64("download_count")?,
            row.opt_i64("published_at")?,
            now,
            weights,
        );
        set_hot_score(exec, &id, score).await?;
        updated += 1;
    }
    Ok(updated)
}

pub async fn increment_views<E: DbAccess + ?Sized>(
    exec: &mut E,
    product_id: &str,
    delta: i64,
    now: i64,
) -> Result<u64, DbError> {
    if delta <= 0 {
        return Ok(0);
    }
    let updated = exec
        .execute(
            "UPDATE products SET view_count = view_count + ?, updated_at = ? WHERE id = ?",
            &[
                DbValue::int(delta),
                DbValue::int(now),
                DbValue::text(product_id),
            ],
        )
        .await?;
    super::metrics::increment_hourly_views(
        exec,
        product_id,
        super::metrics::hour_bucket(now),
        delta,
    )
    .await?;
    Ok(updated)
}

#[cfg(test)]
mod hot_tests {
    use super::*;

    #[test]
    fn scores_match_formula_and_decay_with_age() {
        let weights = HotWeights::default();
        let now = 1_000_000_000_i64;
        let fresh = compute_hot_score(10, 0, 0, Some(now), now, &weights);
        let expected = (10.0 * 5.0) / 2.0_f64.powf(1.5);
        assert!((fresh - expected).abs() < 1e-9);

        let older = compute_hot_score(10, 0, 0, Some(now - 48 * 3_600_000), now, &weights);
        assert!(older < fresh);
        assert_eq!(compute_hot_score(10, 10, 10, None, now, &weights), 0.0);
    }

    #[test]
    fn combines_all_weights() {
        let weights = HotWeights {
            like_weight: 2.37,
            view_weight: 1.0,
            download_weight: 3.0,
            gravity: 0.0,
        };
        let score = compute_hot_score(3, 4, 2, Some(0), 0, &weights);
        let expected = 3.0 * 2.37 + 4.0 + 2.0 * 3.0;
        assert!((score - expected).abs() < 1e-9);
    }
}
