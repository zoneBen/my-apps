use crate::models::*;
use crate::{DbAccess, DbError, DbRow, DbValue};

fn map_admin(row: DbRow) -> Result<AdminUser, DbError> {
    Ok(AdminUser {
        id: row.string("id")?,
        username: row.string("username")?,
        password_hash: row.string("password_hash")?,
        totp_secret: row.opt_string("totp_secret")?,
        totp_enabled: row.bool("totp_enabled")?,
        last_login_at: row.opt_i64("last_login_at")?,
        created_at: row.i64("created_at")?,
        updated_at: row.i64("updated_at")?,
    })
}

pub async fn create_admin<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewAdmin,
) -> Result<AdminUser, DbError> {
    exec.execute(
        "INSERT INTO admin_users (id, username, password_hash, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.username),
            DbValue::text(&new.password_hash),
            DbValue::int(new.now),
            DbValue::int(new.now),
        ],
    )
    .await?;
    Ok(AdminUser {
        id: new.id.clone(),
        username: new.username.clone(),
        password_hash: new.password_hash.clone(),
        totp_secret: None,
        totp_enabled: false,
        last_login_at: None,
        created_at: new.now,
        updated_at: new.now,
    })
}

pub async fn count_admins<E: DbAccess + ?Sized>(exec: &mut E) -> Result<i64, DbError> {
    let row = exec
        .fetch_one("SELECT COUNT(*) AS count FROM admin_users", &[])
        .await?;
    row.i64("count")
}

pub async fn get_admin_by_username<E: DbAccess + ?Sized>(
    exec: &mut E,
    username: &str,
) -> Result<Option<AdminUser>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, username, password_hash, totp_secret, totp_enabled, last_login_at, \
             created_at, updated_at FROM admin_users WHERE username = ?",
            &[DbValue::text(username)],
        )
        .await?;
    row.map(map_admin).transpose()
}

pub async fn get_admin_by_id<E: DbAccess + ?Sized>(
    exec: &mut E,
    id: &str,
) -> Result<Option<AdminUser>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT id, username, password_hash, totp_secret, totp_enabled, last_login_at, \
             created_at, updated_at FROM admin_users WHERE id = ?",
            &[DbValue::text(id)],
        )
        .await?;
    row.map(map_admin).transpose()
}

pub async fn update_admin_password<E: DbAccess + ?Sized>(
    exec: &mut E,
    admin_id: &str,
    password_hash: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE admin_users SET password_hash = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text(password_hash),
            DbValue::int(now),
            DbValue::text(admin_id),
        ],
    )
    .await
}

pub async fn touch_admin_login<E: DbAccess + ?Sized>(
    exec: &mut E,
    admin_id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE admin_users SET last_login_at = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::int(now),
            DbValue::int(now),
            DbValue::text(admin_id),
        ],
    )
    .await
}

pub async fn create_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    new: &NewAdminSession,
) -> Result<(), DbError> {
    exec.execute(
        "INSERT INTO admin_sessions \
         (id, admin_id, csrf_token, ip_hash, user_agent, created_at, last_seen_at, expires_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            DbValue::text(&new.id),
            DbValue::text(&new.admin_id),
            DbValue::text(&new.csrf_token),
            DbValue::text_opt(new.ip_hash.clone()),
            DbValue::text_opt(new.user_agent.clone()),
            DbValue::int(new.created_at),
            DbValue::int(new.created_at),
            DbValue::int(new.expires_at),
        ],
    )
    .await?;
    Ok(())
}

pub async fn find_session_with_admin<E: DbAccess + ?Sized>(
    exec: &mut E,
    session_id: &str,
) -> Result<Option<SessionRecord>, DbError> {
    let row = exec
        .fetch_optional(
            "SELECT s.id, s.admin_id, s.csrf_token, s.created_at, s.last_seen_at, s.expires_at, \
             u.username \
             FROM admin_sessions s JOIN admin_users u ON u.id = s.admin_id WHERE s.id = ?",
            &[DbValue::text(session_id)],
        )
        .await?;
    row.map(|row| {
        Ok(SessionRecord {
            id: row.string("id")?,
            admin_id: row.string("admin_id")?,
            username: row.string("username")?,
            csrf_token: row.string("csrf_token")?,
            created_at: row.i64("created_at")?,
            last_seen_at: row.i64("last_seen_at")?,
            expires_at: row.i64("expires_at")?,
        })
    })
    .transpose()
}

pub async fn touch_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    session_id: &str,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE admin_sessions SET last_seen_at = ? WHERE id = ?",
        &[DbValue::int(now), DbValue::text(session_id)],
    )
    .await
}

pub async fn delete_session<E: DbAccess + ?Sized>(
    exec: &mut E,
    session_id: &str,
) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM admin_sessions WHERE id = ?",
        &[DbValue::text(session_id)],
    )
    .await
}

pub async fn delete_other_sessions<E: DbAccess + ?Sized>(
    exec: &mut E,
    admin_id: &str,
    keep_session_id: &str,
) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM admin_sessions WHERE admin_id = ? AND id != ?",
        &[DbValue::text(admin_id), DbValue::text(keep_session_id)],
    )
    .await
}

pub async fn delete_expired_sessions<E: DbAccess + ?Sized>(
    exec: &mut E,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM admin_sessions WHERE expires_at <= ?",
        &[DbValue::int(now)],
    )
    .await
}

pub async fn delete_all_sessions<E: DbAccess + ?Sized>(
    exec: &mut E,
    admin_id: &str,
) -> Result<u64, DbError> {
    exec.execute(
        "DELETE FROM admin_sessions WHERE admin_id = ?",
        &[DbValue::text(admin_id)],
    )
    .await
}

pub async fn set_admin_totp<E: DbAccess + ?Sized>(
    exec: &mut E,
    admin_id: &str,
    secret: Option<&str>,
    enabled: bool,
    now: i64,
) -> Result<u64, DbError> {
    exec.execute(
        "UPDATE admin_users SET totp_secret = ?, totp_enabled = ?, updated_at = ? WHERE id = ?",
        &[
            DbValue::text_opt(secret.map(str::to_owned)),
            DbValue::bool(enabled),
            DbValue::int(now),
            DbValue::text(admin_id),
        ],
    )
    .await
}
