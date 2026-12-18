//! Database connection management, portable query helpers and embedded migrations.
//!
//! SQLite is the default driver; PostgreSQL is available behind the
//! `db-postgres` feature. Both share the same logical schema under
//! `migrations/sqlite` and `migrations/postgres` and the same repository code:
//! SQL is written with `?` placeholders and portable syntax, and the helper
//! layer rewrites placeholders for PostgreSQL.

pub mod models;
pub mod repo;

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

#[cfg(not(any(feature = "db-sqlite", feature = "db-postgres")))]
compile_error!("enable at least one of the `db-sqlite` or `db-postgres` features");

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(sqlx::Error),
    #[error("unique constraint violated: {0}")]
    Conflict(String),
    #[error("record not found: {0}")]
    NotFound(String),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid database configuration: {0}")]
    Config(String),
    #[error("database driver `{0}` is not enabled in this build")]
    DriverNotEnabled(String),
}

impl From<sqlx::Error> for DbError {
    fn from(err: sqlx::Error) -> Self {
        map_sqlx_error(err)
    }
}

fn map_sqlx_error(err: sqlx::Error) -> DbError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.is_unique_violation() {
            return DbError::Conflict(db_err.message().to_owned());
        }
    }
    DbError::Sqlx(err)
}

/// Where to connect to. The server resolves configuration into one of these.
#[derive(Debug, Clone)]
pub enum DbTarget {
    /// SQLite file path; parent directories are created if needed.
    SqlitePath(PathBuf),
    /// Full SQLite URL (e.g. `sqlite://data/apphub.db?mode=rwc`).
    SqliteUrl(String),
    /// PostgreSQL connection URL.
    PostgresUrl(String),
}

#[derive(Debug, Clone, Copy)]
pub struct ConnectOptions {
    pub max_connections: u32,
    pub auto_migrate: bool,
}

impl Default for ConnectOptions {
    fn default() -> Self {
        Self {
            max_connections: 8,
            auto_migrate: true,
        }
    }
}

/// A bound value understood by both SQLite and PostgreSQL.
#[derive(Debug, Clone)]
pub enum DbValue {
    Text(Option<String>),
    Int(Option<i64>),
    Real(Option<f64>),
    Bool(Option<bool>),
}

impl DbValue {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(Some(value.into()))
    }

    pub fn text_opt(value: Option<String>) -> Self {
        Self::Text(value)
    }

    pub fn int(value: i64) -> Self {
        Self::Int(Some(value))
    }

    pub fn int_opt(value: Option<i64>) -> Self {
        Self::Int(value)
    }

    pub fn real(value: f64) -> Self {
        Self::Real(Some(value))
    }

    pub fn real_opt(value: Option<f64>) -> Self {
        Self::Real(value)
    }

    pub fn bool(value: bool) -> Self {
        Self::Bool(Some(value))
    }

    pub fn bool_opt(value: Option<bool>) -> Self {
        Self::Bool(value)
    }
}

/// A result row that can be read by column name regardless of the driver.
pub enum DbRow {
    #[cfg(feature = "db-sqlite")]
    Sqlite(sqlx::sqlite::SqliteRow),
    #[cfg(feature = "db-postgres")]
    Postgres(sqlx::postgres::PgRow),
}

macro_rules! row_getter {
    ($name:ident, $ty:ty) => {
        pub fn $name(&self, column: &str) -> Result<$ty, DbError> {
            match self {
                #[cfg(feature = "db-sqlite")]
                Self::Sqlite(row) => Ok(sqlx::Row::try_get::<$ty, _>(row, column)?),
                #[cfg(feature = "db-postgres")]
                Self::Postgres(row) => Ok(sqlx::Row::try_get::<$ty, _>(row, column)?),
            }
        }
    };
}

impl DbRow {
    row_getter!(string, String);
    row_getter!(opt_string, Option<String>);
    row_getter!(i64, i64);
    row_getter!(opt_i64, Option<i64>);
    row_getter!(f64, f64);
    row_getter!(opt_f64, Option<f64>);

    pub fn bool(&self, column: &str) -> Result<bool, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(row) => Ok(sqlx::Row::try_get::<i64, _>(row, column)? != 0),
            #[cfg(feature = "db-postgres")]
            Self::Postgres(row) => Ok(sqlx::Row::try_get::<bool, _>(row, column)?),
        }
    }

    pub fn opt_bool(&self, column: &str) -> Result<Option<bool>, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(row) => {
                Ok(sqlx::Row::try_get::<Option<i64>, _>(row, column)?.map(|v| v != 0))
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(row) => Ok(sqlx::Row::try_get::<Option<bool>, _>(row, column)?),
        }
    }
}

#[cfg(feature = "db-postgres")]
fn convert_placeholders(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len() + 8);
    let mut index = 0usize;
    let mut in_string = false;
    let mut chars = sql.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\'' {
            if in_string {
                if chars.peek() == Some(&'\'') {
                    out.push('\'');
                    out.push('\'');
                    chars.next();
                    continue;
                }
                in_string = false;
            } else {
                in_string = true;
            }
            out.push(ch);
        } else if ch == '?' && !in_string {
            index += 1;
            out.push('$');
            out.push_str(&index.to_string());
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(feature = "db-sqlite")]
mod sqlite_bind {
    use sqlx::query::Query;
    use sqlx::sqlite::{Sqlite, SqliteArguments};

    use super::DbValue;

    pub fn bind<'q>(
        mut query: Query<'q, Sqlite, SqliteArguments<'q>>,
        args: &[DbValue],
    ) -> Query<'q, Sqlite, SqliteArguments<'q>> {
        for arg in args {
            query = match arg {
                DbValue::Text(value) => query.bind(value.clone()),
                DbValue::Int(value) => query.bind(*value),
                DbValue::Real(value) => query.bind(*value),
                DbValue::Bool(value) => {
                    query.bind(value.map(|flag| if flag { 1_i64 } else { 0_i64 }))
                }
            };
        }
        query
    }
}

#[cfg(feature = "db-postgres")]
mod postgres_bind {
    use sqlx::postgres::{PgArguments, Postgres};
    use sqlx::query::Query;

    use super::DbValue;

    pub fn bind<'q>(
        mut query: Query<'q, Postgres, PgArguments>,
        args: &[DbValue],
    ) -> Query<'q, Postgres, PgArguments> {
        for arg in args {
            query = match arg {
                DbValue::Text(value) => query.bind(value.clone()),
                DbValue::Int(value) => query.bind(*value),
                DbValue::Real(value) => query.bind(*value),
                DbValue::Bool(value) => query.bind(*value),
            };
        }
        query
    }
}

/// Minimal portable query interface implemented by both a pool and a transaction.
#[async_trait]
pub trait DbAccess: Send {
    async fn execute(&mut self, sql: &str, args: &[DbValue]) -> Result<u64, DbError>;

    async fn fetch_all(&mut self, sql: &str, args: &[DbValue]) -> Result<Vec<DbRow>, DbError>;

    async fn fetch_optional(
        &mut self,
        sql: &str,
        args: &[DbValue],
    ) -> Result<Option<DbRow>, DbError>;

    async fn fetch_one(&mut self, sql: &str, args: &[DbValue]) -> Result<DbRow, DbError> {
        self.fetch_optional(sql, args)
            .await?
            .ok_or_else(|| DbError::NotFound("query returned no rows".to_owned()))
    }
}

#[derive(Clone)]
pub enum Database {
    #[cfg(feature = "db-sqlite")]
    Sqlite(sqlx::SqlitePool),
    #[cfg(feature = "db-postgres")]
    Postgres(sqlx::PgPool),
}

impl Database {
    pub async fn connect(target: &DbTarget, options: ConnectOptions) -> Result<Self, DbError> {
        match target {
            DbTarget::SqlitePath(path) => connect_sqlite_path(path, options).await,
            DbTarget::SqliteUrl(url) => connect_sqlite_url(url, options).await,
            DbTarget::PostgresUrl(url) => connect_postgres(url, options).await,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(_) => "sqlite",
            #[cfg(feature = "db-postgres")]
            Self::Postgres(_) => "postgres",
        }
    }

    pub async fn ping(&self) -> Result<(), DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(pool) => {
                sqlx::query("SELECT 1")
                    .execute(pool)
                    .await
                    .map_err(map_sqlx_error)?;
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => {
                sqlx::query("SELECT 1")
                    .execute(pool)
                    .await
                    .map_err(map_sqlx_error)?;
            }
        }
        Ok(())
    }

    pub async fn begin(&self) -> Result<DbTx<'_>, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(pool) => Ok(DbTx {
                inner: DbTxInner::Sqlite(pool.begin().await.map_err(map_sqlx_error)?),
            }),
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => Ok(DbTx {
                inner: DbTxInner::Postgres(pool.begin().await.map_err(map_sqlx_error)?),
            }),
        }
    }

    #[cfg(feature = "db-sqlite")]
    pub fn sqlite_pool(&self) -> Option<&sqlx::SqlitePool> {
        match self {
            Self::Sqlite(pool) => Some(pool),
            #[cfg(feature = "db-postgres")]
            Self::Postgres(_) => None,
        }
    }

    #[cfg(feature = "db-postgres")]
    pub fn postgres_pool(&self) -> Option<&sqlx::PgPool> {
        match self {
            Self::Postgres(pool) => Some(pool),
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(_) => None,
        }
    }
}

#[async_trait]
impl DbAccess for Database {
    async fn execute(&mut self, sql: &str, args: &[DbValue]) -> Result<u64, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(pool) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                query
                    .execute(&*pool)
                    .await
                    .map(|done| done.rows_affected())
                    .map_err(map_sqlx_error)
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                query
                    .execute(&*pool)
                    .await
                    .map(|done| done.rows_affected())
                    .map_err(map_sqlx_error)
            }
        }
    }

    async fn fetch_all(&mut self, sql: &str, args: &[DbValue]) -> Result<Vec<DbRow>, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(pool) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                let rows = query.fetch_all(&*pool).await.map_err(map_sqlx_error)?;
                Ok(rows.into_iter().map(DbRow::Sqlite).collect())
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                let rows = query.fetch_all(&*pool).await.map_err(map_sqlx_error)?;
                Ok(rows.into_iter().map(DbRow::Postgres).collect())
            }
        }
    }

    async fn fetch_optional(
        &mut self,
        sql: &str,
        args: &[DbValue],
    ) -> Result<Option<DbRow>, DbError> {
        match self {
            #[cfg(feature = "db-sqlite")]
            Self::Sqlite(pool) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                let row = query.fetch_optional(&*pool).await.map_err(map_sqlx_error)?;
                Ok(row.map(DbRow::Sqlite))
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                let row = query.fetch_optional(&*pool).await.map_err(map_sqlx_error)?;
                Ok(row.map(DbRow::Postgres))
            }
        }
    }
}

enum DbTxInner<'a> {
    #[cfg(feature = "db-sqlite")]
    Sqlite(sqlx::Transaction<'a, sqlx::Sqlite>),
    #[cfg(feature = "db-postgres")]
    Postgres(sqlx::Transaction<'a, sqlx::Postgres>),
}

pub struct DbTx<'a> {
    inner: DbTxInner<'a>,
}

impl DbTx<'_> {
    pub async fn commit(self) -> Result<(), DbError> {
        match self.inner {
            #[cfg(feature = "db-sqlite")]
            DbTxInner::Sqlite(tx) => tx.commit().await.map_err(map_sqlx_error),
            #[cfg(feature = "db-postgres")]
            DbTxInner::Postgres(tx) => tx.commit().await.map_err(map_sqlx_error),
        }
    }
}

#[async_trait]
impl DbAccess for DbTx<'_> {
    async fn execute(&mut self, sql: &str, args: &[DbValue]) -> Result<u64, DbError> {
        match &mut self.inner {
            #[cfg(feature = "db-sqlite")]
            DbTxInner::Sqlite(tx) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                query
                    .execute(&mut **tx)
                    .await
                    .map(|done| done.rows_affected())
                    .map_err(map_sqlx_error)
            }
            #[cfg(feature = "db-postgres")]
            DbTxInner::Postgres(tx) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                query
                    .execute(&mut **tx)
                    .await
                    .map(|done| done.rows_affected())
                    .map_err(map_sqlx_error)
            }
        }
    }

    async fn fetch_all(&mut self, sql: &str, args: &[DbValue]) -> Result<Vec<DbRow>, DbError> {
        match &mut self.inner {
            #[cfg(feature = "db-sqlite")]
            DbTxInner::Sqlite(tx) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                let rows = query.fetch_all(&mut **tx).await.map_err(map_sqlx_error)?;
                Ok(rows.into_iter().map(DbRow::Sqlite).collect())
            }
            #[cfg(feature = "db-postgres")]
            DbTxInner::Postgres(tx) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                let rows = query.fetch_all(&mut **tx).await.map_err(map_sqlx_error)?;
                Ok(rows.into_iter().map(DbRow::Postgres).collect())
            }
        }
    }

    async fn fetch_optional(
        &mut self,
        sql: &str,
        args: &[DbValue],
    ) -> Result<Option<DbRow>, DbError> {
        match &mut self.inner {
            #[cfg(feature = "db-sqlite")]
            DbTxInner::Sqlite(tx) => {
                let query = sqlite_bind::bind(sqlx::query(sql), args);
                let row = query
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(map_sqlx_error)?;
                Ok(row.map(DbRow::Sqlite))
            }
            #[cfg(feature = "db-postgres")]
            DbTxInner::Postgres(tx) => {
                let sql = convert_placeholders(sql);
                let query = postgres_bind::bind(sqlx::query(&sql), args);
                let row = query
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(map_sqlx_error)?;
                Ok(row.map(DbRow::Postgres))
            }
        }
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(feature = "db-sqlite")]
async fn run_sqlite_migrations(pool: &sqlx::SqlitePool) -> Result<(), DbError> {
    sqlx::migrate!("../../migrations/sqlite").run(pool).await?;
    Ok(())
}

#[cfg(feature = "db-sqlite")]
fn sqlite_connect_options() -> sqlx::sqlite::SqliteConnectOptions {
    sqlx::sqlite::SqliteConnectOptions::new()
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
}

#[cfg(feature = "db-sqlite")]
async fn connect_sqlite_path(path: &PathBuf, options: ConnectOptions) -> Result<Database, DbError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }
    let connect_options = sqlite_connect_options().filename(path);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(options.max_connections.max(1))
        .connect_with(connect_options)
        .await?;
    if options.auto_migrate {
        run_sqlite_migrations(&pool).await?;
    }
    Ok(Database::Sqlite(pool))
}

#[cfg(not(feature = "db-sqlite"))]
async fn connect_sqlite_path(
    _path: &PathBuf,
    _options: ConnectOptions,
) -> Result<Database, DbError> {
    Err(DbError::DriverNotEnabled("sqlite".to_owned()))
}

#[cfg(feature = "db-sqlite")]
async fn connect_sqlite_url(url: &str, options: ConnectOptions) -> Result<Database, DbError> {
    use std::str::FromStr;

    let parsed = sqlx::sqlite::SqliteConnectOptions::from_str(url)
        .map_err(|err| DbError::Config(format!("invalid sqlite url: {err}")))?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(options.max_connections.max(1))
        .connect_with(parsed)
        .await?;
    if options.auto_migrate {
        run_sqlite_migrations(&pool).await?;
    }
    Ok(Database::Sqlite(pool))
}

#[cfg(not(feature = "db-sqlite"))]
async fn connect_sqlite_url(_url: &str, _options: ConnectOptions) -> Result<Database, DbError> {
    Err(DbError::DriverNotEnabled("sqlite".to_owned()))
}

#[cfg(feature = "db-postgres")]
async fn connect_postgres(url: &str, options: ConnectOptions) -> Result<Database, DbError> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(options.max_connections.max(1))
        .connect(url)
        .await?;
    if options.auto_migrate {
        sqlx::migrate!("../../migrations/postgres")
            .run(&pool)
            .await?;
    }
    Ok(Database::Postgres(pool))
}

#[cfg(not(feature = "db-postgres"))]
async fn connect_postgres(_url: &str, _options: ConnectOptions) -> Result<Database, DbError> {
    Err(DbError::DriverNotEnabled("postgres".to_owned()))
}

#[cfg(all(test, feature = "db-sqlite"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_connect_migrates_and_pings() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target = DbTarget::SqlitePath(dir.path().join("nested").join("apphub.db"));
        let db = Database::connect(
            &target,
            ConnectOptions {
                max_connections: 4,
                auto_migrate: true,
            },
        )
        .await
        .expect("connect");

        assert_eq!(db.kind(), "sqlite");
        db.ping().await.expect("ping");

        let pool = db.sqlite_pool().expect("sqlite pool");
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' \
             AND name IN ('products', 'admin_users', 'api_keys', 'releases')",
        )
        .fetch_one(pool)
        .await
        .expect("count tables");
        assert_eq!(count, 4);
    }

    #[tokio::test]
    async fn portable_values_round_trip_through_sqlite() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut db = Database::connect(
            &DbTarget::SqlitePath(dir.path().join("values.db")),
            ConnectOptions::default(),
        )
        .await
        .expect("connect");

        let mut tx = db.begin().await.expect("begin");
        let created = repo::categories::create_category(
            &mut tx,
            &models::NewCategory {
                id: "cat-1".to_owned(),
                slug: "tools".to_owned(),
                name: "工具".to_owned(),
                sort_order: 3,
                now: 1000,
            },
        )
        .await
        .expect("create");
        assert_eq!(created.sort_order, 3);
        tx.commit().await.expect("commit");

        let row = db
            .fetch_optional(
                "SELECT name, sort_order, created_at FROM categories WHERE id = ?",
                &[DbValue::text("cat-1")],
            )
            .await
            .expect("query")
            .expect("row");
        assert_eq!(row.string("name").expect("name"), "工具");
        assert_eq!(row.i64("sort_order").expect("sort"), 3);
    }
}
