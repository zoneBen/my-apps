//! Repository functions shared by SQLite and PostgreSQL.

pub mod ads;
pub mod api_keys;
pub mod audit;
pub mod auth;
pub mod categories;
pub mod channels;
pub mod devices;
pub mod files;
pub mod idempotency;
pub mod likes;
pub mod metrics;
pub mod notices;
pub mod products;
pub mod releases;
pub mod settings;

/// Build a case-insensitive LIKE pattern with `!` as the escape character.
pub fn like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len() + 2);
    escaped.push('%');
    for ch in input.chars() {
        match ch {
            '!' => escaped.push_str("!!"),
            '%' => escaped.push_str("!%"),
            '_' => escaped.push_str("!_"),
            other => escaped.push(other),
        }
    }
    escaped.push('%');
    escaped
}

pub fn pagination(page: i64, page_size: i64) -> (i64, i64) {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    (page, page_size)
}

pub fn total_pages(total: i64, page_size: i64) -> i64 {
    if total <= 0 || page_size <= 0 {
        0
    } else {
        (total + page_size - 1) / page_size
    }
}
