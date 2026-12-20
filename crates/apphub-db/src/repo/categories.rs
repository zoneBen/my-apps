use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

fn map_category(row: DbRow) -> Result<Category, DbError> {
    Ok(Category {
        id: row.string("id")?,
        slug: row.string("slug")?,
        name: row.string("name")?,
        parent_id: row.opt_string("parent_id")?,
        sort_order: row.i64("sort_order")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn list_categories<E: DbAccess + ?Sized>(exec: &mut E) -> Result<Vec<Category>, DbError> {
    let rows = exec
        .fetch_all(
            "SELECT id, slug, name, parent_id, sort_order, created_at, updated_at \
             FROM categories ORDER BY sort_order ASC, name ASC",
            &[],
        )
        .await?;
    rows.into_iter().map(map_category).collect()
}

pub async fn get_category<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<Category>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, slug, name, parent_id, sort_order, created_at, updated_at \
             FROM categories WHERE id = ?",
            &[DbValue::text(id)],
        )
        .await?;
    row.map(map_category).transpose()
}

pub async fn get_category_by_slug<E: DbAccess + ?Sized>(
    exec: &mut E,
    slug: &str,
) -> Result<Option<Category>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, slug, name, parent_id, sort_order, created_at, updated_at \
             FROM categories WHERE slug = ?",
            &[DbValue::text(slug)],
        )
        .await?;
    row.map(map_category).transpose()
}

pub async fn create_category<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewCategory,
) -> Result<Category, DbError> {
    exec.execute(
        "INSERT INTO categories (id, slug, name, parent_id, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.slug),
            DbValue::text(&new.name),
            DbValue::text_opt(new.parent_id.clone()),
            DbValue::int(new.sort_order),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(Category {
        id: new.id.clone(),
        slug: new.slug.clone(),
        name: new.name.clone(),
        parent_id: new.parent_id.clone(),
        sort_order: new.sort_order,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub async fn update_category<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
    update: &UpdateCategory,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE categories SET slug = ?, name = ?, parent_id = ?, sort_order = ?, updated_at = ? \
         WHERE id = ?",
        &[
            DbValue::text(&update.slug),
            DbValue::text(&update.name),
            DbValue::text_opt(update.parent_id.clone()),
            DbValue::int(update.sort_order),
            DbValue::int(now),
            DbValue::text(id),
        ],
    )
    .await
}

pub async fn delete_category<E: DbAccess + ?Sized>(exec: &mut E, id: &str) -> Result<u64, DbError> {
    exec.execute("DELETE FROM categories WHERE id = ?", &[DbValue::text(id)])
        .await
}
