//! Database connection management and embedded migrations.
//!
//! SQLite is the default driver; PostgreSQL is available behind the
//! `db-postgres` feature. Both share the same logical schema under
//! `migrations/sqlite` and `migrations/postgres`.

use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

#[cfg(not(any(feature = "db-sqlite", feature = "db-postgres")))]
compile_error!("enable at least one of the `db-sqlite` or `db-postgres` features");

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid database configuration: {0}")]
    Config(String),
    #[error("database driver `{0}` is not enabled in this build")]
    DriverNotEnabled(String),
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
                sqlx::query("SELECT 1").execute(pool).await?;
            }
            #[cfg(feature = "db-postgres")]
            Self::Postgres(pool) => {
                sqlx::query("SELECT 1").execute(pool).await?;
            }
        }
        Ok(())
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
}

#[cfg(all(test, feature = "db-postgres"))]
mod postgres_tests {
    use super::*;

    #[tokio::test]
    async fn postgres_connect_migrates_when_url_is_provided() {
        let Ok(url) = std::env::var("TEST_POSTGRES_URL") else {
            eprintln!("TEST_POSTGRES_URL not set; skipping PostgreSQL integration test");
            return;
        };
        let db = Database::connect(
            &DbTarget::PostgresUrl(url),
            ConnectOptions {
                max_connections: 4,
                auto_migrate: true,
            },
        )
        .await
        .expect("connect postgres");

        assert_eq!(db.kind(), "postgres");
        db.ping().await.expect("ping");
    }
}
