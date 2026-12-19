//! Configuration loading: defaults < config.toml < APPHUB__* environment variables.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use apphub_db::DbTarget;
use serde::Deserialize;

pub const APP_NAME: &str = "apphub";
const ENV_PREFIX: &str = "APPHUB__";
const DEFAULT_CONFIG_PATH: &str = "config/config.toml";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub storage: StorageConfig,
    pub log: LogConfig,
    pub auth: AuthConfig,
    pub upload: UploadConfig,
    pub client: ClientConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub listen: String,
    pub public_base_url: String,
    pub cookie_secure: bool,
    #[allow(dead_code)]
    pub trusted_proxies: Vec<String>,
    pub max_body_bytes: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:8080".to_owned(),
            public_base_url: String::new(),
            cookie_secure: true,
            trusted_proxies: Vec::new(),
            max_body_bytes: 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatabaseConfig {
    pub driver: String,
    pub url: Option<String>,
    pub max_connections: u32,
    pub auto_migrate: bool,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            driver: "sqlite".to_owned(),
            url: None,
            max_connections: 8,
            auto_migrate: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct StorageConfig {
    pub driver: String,
    pub root: Option<PathBuf>,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            driver: "local".to_owned(),
            root: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LogConfig {
    pub level: String,
    pub format: String,
    pub dir: Option<PathBuf>,
    #[allow(dead_code)]
    pub retention_days: u32,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            format: "text".to_owned(),
            dir: None,
            retention_days: 14,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub session_ttl_hours: i64,
    pub session_idle_hours: i64,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            session_ttl_hours: 168,
            session_idle_hours: 12,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct UploadConfig {
    pub chunk_size_bytes: i64,
    pub max_size_bytes: i64,
    pub session_ttl_hours: i64,
    pub multipart_max_bytes: i64,
}

impl Default for UploadConfig {
    fn default() -> Self {
        Self {
            chunk_size_bytes: 8 * 1024 * 1024,
            max_size_bytes: 4 * 1024 * 1024 * 1024,
            session_ttl_hours: 24,
            multipart_max_bytes: 256 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ClientConfig {
    pub online_window_sec: i64,
    pub heartbeat_interval_sec: i64,
    pub min_heartbeat_interval_sec: i64,
    pub max_heartbeat_interval_sec: i64,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            online_window_sec: 300,
            heartbeat_interval_sec: 60,
            min_heartbeat_interval_sec: 30,
            max_heartbeat_interval_sec: 3600,
        }
    }
}

/// Configuration plus resolved platform paths.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: Config,
    pub base_dir: PathBuf,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub storage_root: PathBuf,
}

impl LoadedConfig {
    pub fn db_target(&self) -> Result<DbTarget> {
        resolve_db_target(&self.config, &self.data_dir)
    }
}

impl Config {
    /// Load configuration from an optional explicit path and resolve directories.
    pub fn load(
        config_arg: Option<PathBuf>,
        data_dir_arg: Option<PathBuf>,
    ) -> Result<LoadedConfig> {
        let base_dir = platform_base_dir();
        let config_path = config_arg
            .clone()
            .unwrap_or_else(|| base_dir.join(DEFAULT_CONFIG_PATH));

        let mut config = if config_path.exists() {
            let text = std::fs::read_to_string(&config_path)
                .with_context(|| format!("failed to read config {}", config_path.display()))?;
            toml::from_str::<Config>(&text)
                .with_context(|| format!("failed to parse config {}", config_path.display()))?
        } else if config_arg.is_some() {
            bail!("config file not found: {}", config_path.display());
        } else {
            Config::default()
        };

        apply_env_with(&mut config, |key| {
            std::env::var(format!("{ENV_PREFIX}{key}"))
                .ok()
                .filter(|value| !value.trim().is_empty())
        })?;

        validate(&config)?;

        let data_dir = data_dir_arg.unwrap_or_else(|| base_dir.join("data"));
        let log_dir = config
            .log
            .dir
            .clone()
            .unwrap_or_else(|| base_dir.join("logs"));
        let storage_root = config
            .storage
            .root
            .clone()
            .unwrap_or_else(|| data_dir.clone());

        Ok(LoadedConfig {
            config,
            base_dir,
            config_path,
            data_dir,
            log_dir,
            storage_root,
        })
    }
}

/// Default base directory: `/opt/apps/apphub` on Linux, `%ProgramData%\apphub` on Windows.
pub fn platform_base_dir() -> PathBuf {
    if cfg!(windows) {
        let program_data = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        program_data.join(APP_NAME)
    } else {
        PathBuf::from("/opt/apps").join(APP_NAME)
    }
}

pub fn resolve_db_target(config: &Config, data_dir: &Path) -> Result<DbTarget> {
    match config.database.driver.as_str() {
        "sqlite" => match config.database.url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => Ok(DbTarget::SqliteUrl(url.to_owned())),
            _ => Ok(DbTarget::SqlitePath(data_dir.join("apphub.db"))),
        },
        "postgres" | "postgresql" => match config.database.url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => Ok(DbTarget::PostgresUrl(url.to_owned())),
            _ => bail!("database.url is required when database.driver = \"postgres\""),
        },
        other => bail!("unsupported database.driver: {other} (expected sqlite or postgres)"),
    }
}

fn validate(config: &Config) -> Result<()> {
    config
        .server
        .listen
        .parse::<SocketAddr>()
        .with_context(|| format!("invalid server.listen: {}", config.server.listen))?;
    if config.server.max_body_bytes == 0 {
        bail!("server.max_body_bytes must be greater than 0");
    }
    match config.database.driver.as_str() {
        "sqlite" => {}
        "postgres" | "postgresql" => {
            let has_url = config
                .database
                .url
                .as_deref()
                .is_some_and(|url| !url.trim().is_empty());
            if !has_url {
                bail!("database.url is required when database.driver = \"postgres\"");
            }
        }
        other => bail!("unsupported database.driver: {other} (expected sqlite or postgres)"),
    }
    if config.database.max_connections == 0 {
        bail!("database.max_connections must be greater than 0");
    }
    if config.storage.driver != "local" {
        bail!(
            "unsupported storage.driver: {} (expected local)",
            config.storage.driver
        );
    }
    if config.log.level.trim().is_empty() {
        bail!("log.level must not be empty");
    }
    if !matches!(config.log.format.as_str(), "text" | "json") {
        bail!(
            "invalid log.format: {} (expected text or json)",
            config.log.format
        );
    }
    if !(1024 * 1024..=64 * 1024 * 1024).contains(&config.upload.chunk_size_bytes) {
        bail!("upload.chunk_size_bytes must be between 1 MiB and 64 MiB");
    }
    if config.upload.max_size_bytes <= 0 {
        bail!("upload.max_size_bytes must be greater than 0");
    }
    if config.upload.session_ttl_hours <= 0 {
        bail!("upload.session_ttl_hours must be greater than 0");
    }
    if config.upload.multipart_max_bytes <= 0 {
        bail!("upload.multipart_max_bytes must be greater than 0");
    }
    if config.auth.session_ttl_hours <= 0 || config.auth.session_idle_hours <= 0 {
        bail!("auth session ttl/idle hours must be greater than 0");
    }
    let client = &config.client;
    if !(10..=86_400).contains(&client.online_window_sec) {
        bail!("client.online_window_sec must be between 10 and 86400");
    }
    if !(10..=86_400).contains(&client.min_heartbeat_interval_sec)
        || !(10..=86_400).contains(&client.max_heartbeat_interval_sec)
        || client.min_heartbeat_interval_sec > client.max_heartbeat_interval_sec
    {
        bail!("client heartbeat interval bounds are invalid");
    }
    if client.heartbeat_interval_sec < client.min_heartbeat_interval_sec
        || client.heartbeat_interval_sec > client.max_heartbeat_interval_sec
    {
        bail!("client.heartbeat_interval_sec must be within min/max bounds");
    }
    Ok(())
}

fn apply_env_with<F>(config: &mut Config, lookup: F) -> Result<()>
where
    F: Fn(&str) -> Option<String>,
{
    if let Some(value) = lookup("SERVER__LISTEN") {
        config.server.listen = value;
    }
    if let Some(value) = lookup("SERVER__PUBLIC_BASE_URL") {
        config.server.public_base_url = value;
    }
    if let Some(value) = lookup("SERVER__MAX_BODY_BYTES") {
        config.server.max_body_bytes = value
            .parse()
            .context("invalid APPHUB__SERVER__MAX_BODY_BYTES (expected integer)")?;
    }
    if let Some(value) = lookup("SERVER__COOKIE_SECURE") {
        config.server.cookie_secure = parse_bool(&value)
            .context("invalid APPHUB__SERVER__COOKIE_SECURE (expected true/false)")?;
    }
    if let Some(value) = lookup("DATABASE__DRIVER") {
        config.database.driver = value;
    }
    if let Some(value) = lookup("DATABASE__URL") {
        config.database.url = Some(value);
    }
    if let Some(value) = lookup("DATABASE__MAX_CONNECTIONS") {
        config.database.max_connections = value
            .parse()
            .context("invalid APPHUB__DATABASE__MAX_CONNECTIONS (expected integer)")?;
    }
    if let Some(value) = lookup("DATABASE__AUTO_MIGRATE") {
        config.database.auto_migrate = parse_bool(&value)
            .context("invalid APPHUB__DATABASE__AUTO_MIGRATE (expected true/false)")?;
    }
    if let Some(value) = lookup("STORAGE__ROOT") {
        config.storage.root = Some(PathBuf::from(value));
    }
    if let Some(value) = lookup("LOG__LEVEL") {
        config.log.level = value;
    }
    if let Some(value) = lookup("LOG__FORMAT") {
        config.log.format = value;
    }
    if let Some(value) = lookup("LOG__DIR") {
        config.log.dir = Some(PathBuf::from(value));
    }
    if let Some(value) = lookup("UPLOAD__CHUNK_SIZE_BYTES") {
        config.upload.chunk_size_bytes = value
            .parse()
            .context("invalid APPHUB__UPLOAD__CHUNK_SIZE_BYTES (expected integer)")?;
    }
    if let Some(value) = lookup("UPLOAD__MAX_SIZE_BYTES") {
        config.upload.max_size_bytes = value
            .parse()
            .context("invalid APPHUB__UPLOAD__MAX_SIZE_BYTES (expected integer)")?;
    }
    if let Some(value) = lookup("UPLOAD__SESSION_TTL_HOURS") {
        config.upload.session_ttl_hours = value
            .parse()
            .context("invalid APPHUB__UPLOAD__SESSION_TTL_HOURS (expected integer)")?;
    }
    if let Some(value) = lookup("UPLOAD__MULTIPART_MAX_BYTES") {
        config.upload.multipart_max_bytes = value
            .parse()
            .context("invalid APPHUB__UPLOAD__MULTIPART_MAX_BYTES (expected integer)")?;
    }
    if let Some(value) = lookup("AUTH__SESSION_TTL_HOURS") {
        config.auth.session_ttl_hours = value
            .parse()
            .context("invalid APPHUB__AUTH__SESSION_TTL_HOURS (expected integer)")?;
    }
    if let Some(value) = lookup("AUTH__SESSION_IDLE_HOURS") {
        config.auth.session_idle_hours = value
            .parse()
            .context("invalid APPHUB__AUTH__SESSION_IDLE_HOURS (expected integer)")?;
    }
    if let Some(value) = lookup("CLIENT__ONLINE_WINDOW_SEC") {
        config.client.online_window_sec = value
            .parse()
            .context("invalid APPHUB__CLIENT__ONLINE_WINDOW_SEC (expected integer)")?;
    }
    if let Some(value) = lookup("CLIENT__HEARTBEAT_INTERVAL_SEC") {
        config.client.heartbeat_interval_sec = value
            .parse()
            .context("invalid APPHUB__CLIENT__HEARTBEAT_INTERVAL_SEC (expected integer)")?;
    }
    if let Some(value) = lookup("CLIENT__MIN_HEARTBEAT_INTERVAL_SEC") {
        config.client.min_heartbeat_interval_sec = value
            .parse()
            .context("invalid APPHUB__CLIENT__MIN_HEARTBEAT_INTERVAL_SEC (expected integer)")?;
    }
    if let Some(value) = lookup("CLIENT__MAX_HEARTBEAT_INTERVAL_SEC") {
        config.client.max_heartbeat_interval_sec = value
            .parse()
            .context("invalid APPHUB__CLIENT__MAX_HEARTBEAT_INTERVAL_SEC (expected integer)")?;
    }
    Ok(())
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup_from<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let cfg: Config = toml::from_str(
            r#"
            [server]
            listen = "127.0.0.1:9000"
            [database]
            driver = "sqlite"
            "#,
        )
        .expect("parse config");
        assert_eq!(cfg.server.listen, "127.0.0.1:9000");
        assert_eq!(cfg.server.max_body_bytes, 1024 * 1024);
        assert!(cfg.database.auto_migrate);
        assert_eq!(cfg.database.max_connections, 8);
        assert_eq!(cfg.log.level, "info");
        assert!(validate(&cfg).is_ok());
    }

    #[test]
    fn env_overrides_toml_values() {
        let mut cfg = Config::default();
        apply_env_with(
            &mut cfg,
            lookup_from(&[
                ("SERVER__LISTEN", "127.0.0.1:9100"),
                ("DATABASE__DRIVER", "postgres"),
                ("DATABASE__URL", "postgres://user:pass@localhost/apphub"),
                ("DATABASE__MAX_CONNECTIONS", "16"),
                ("DATABASE__AUTO_MIGRATE", "false"),
                ("LOG__LEVEL", "debug"),
                ("LOG__FORMAT", "json"),
            ]),
        )
        .expect("apply env");

        assert_eq!(cfg.server.listen, "127.0.0.1:9100");
        assert_eq!(cfg.database.driver, "postgres");
        assert_eq!(cfg.database.max_connections, 16);
        assert!(!cfg.database.auto_migrate);
        assert_eq!(cfg.log.level, "debug");
        assert_eq!(cfg.log.format, "json");
        assert!(validate(&cfg).is_ok());
    }

    #[test]
    fn rejects_invalid_values() {
        let mut cfg = Config::default();
        cfg.server.listen = "not-an-address".to_owned();
        assert!(validate(&cfg).is_err());

        let mut cfg = Config::default();
        cfg.database.driver = "postgres".to_owned();
        assert!(validate(&cfg).is_err());
        assert!(resolve_db_target(&cfg, Path::new("data")).is_err());

        let mut cfg = Config::default();
        cfg.log.format = "yaml".to_owned();
        assert!(validate(&cfg).is_err());
    }

    #[test]
    fn resolves_sqlite_default_and_custom_url() {
        let data_dir = Path::new("some-data-dir");
        let cfg = Config::default();
        match resolve_db_target(&cfg, data_dir).expect("target") {
            DbTarget::SqlitePath(path) => assert_eq!(path, data_dir.join("apphub.db")),
            other => panic!("unexpected target: {other:?}"),
        }

        let mut cfg = Config::default();
        cfg.database.url = Some("sqlite://custom.db".to_owned());
        match resolve_db_target(&cfg, data_dir).expect("target") {
            DbTarget::SqliteUrl(url) => assert_eq!(url, "sqlite://custom.db"),
            other => panic!("unexpected target: {other:?}"),
        }
    }
}
