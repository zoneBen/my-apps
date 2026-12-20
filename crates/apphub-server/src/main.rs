mod config;
mod logging;
#[cfg(windows)]
mod windows_service;

use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use apphub_api::counters::flush_views;
use apphub_api::{build_router, AppState};
use apphub_core::crypto::{hash_password, validate_password_policy};
use apphub_db::models::{NewAdmin, NewAudit, ProductFilter};
use apphub_db::{now_ms, repo, ConnectOptions, Database};
use apphub_storage::LocalStorage;
use clap::{Parser, Subcommand};
use tracing::info;
use uuid::Uuid;

use crate::config::Config;

#[derive(Debug, Parser)]
#[command(name = "apphub", version, about = "AppHub asset management service")]
struct Cli {
    /// Path to config.toml (defaults to <base>/config/config.toml)
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Override the data directory (database, files, uploads)
    #[arg(long, global = true, value_name = "PATH")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the HTTP server (default command)
    Serve,
    /// Print version information
    Version,
    /// Manage the single administrator account
    Admin {
        #[command(subcommand)]
        command: AdminCommand,
    },
    /// Install AppHub as a Windows service (Windows only)
    InstallService {
        /// Optional explicit path to apphub.exe (defaults to the current executable)
        #[arg(long, value_name = "PATH")]
        exe_path: Option<PathBuf>,
    },
    /// Remove the AppHub Windows service (Windows only)
    UninstallService {
        /// Also delete the data directory (config/data/logs)
        #[arg(long)]
        purge_data: bool,
    },
    /// Internal entrypoint invoked by the Windows Service Control Manager
    RunService,
    /// Create an online backup of the SQLite database (PostgreSQL: use pg_dump)
    Backup {
        /// Destination file path for the backup snapshot
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum AdminCommand {
    /// Create the administrator account (no default password)
    Create {
        #[arg(long, default_value = "admin")]
        username: String,
    },
    /// Reset the administrator password and invalidate all sessions
    ResetPassword {
        #[arg(long, default_value = "admin")]
        username: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    #[cfg(windows)]
    if matches!(&cli.command, Some(Command::RunService)) {
        return match windows_service::run_dispatcher(cli.config.clone(), cli.data_dir.clone()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err:#}");
                ExitCode::FAILURE
            }
        };
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("error: failed to start async runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    match cli.command.unwrap_or(Command::Serve) {
        Command::Version => {
            println!("apphub {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Serve => serve(cli.config, cli.data_dir).await,
        Command::Backup { out } => backup_command(cli.config, cli.data_dir, out).await,
        Command::Admin { command } => admin_command(cli.config, cli.data_dir, command).await,
        Command::InstallService { exe_path } => {
            #[cfg(windows)]
            {
                windows_service::install_service(exe_path, cli.config, cli.data_dir)
            }
            #[cfg(not(windows))]
            {
                let _ = exe_path;
                anyhow::bail!("install-service is only supported on Windows")
            }
        }
        Command::UninstallService { purge_data } => {
            #[cfg(windows)]
            {
                windows_service::uninstall_service(cli.data_dir, purge_data)
            }
            #[cfg(not(windows))]
            {
                let _ = purge_data;
                anyhow::bail!("uninstall-service is only supported on Windows")
            }
        }
        Command::RunService => {
            anyhow::bail!("run-service is invoked by the Windows Service Control Manager")
        }
    }
}

async fn serve(config_arg: Option<PathBuf>, data_dir_arg: Option<PathBuf>) -> Result<()> {
    serve_with_shutdown(config_arg, data_dir_arg, shutdown_signal()).await
}

pub(crate) async fn serve_with_shutdown<F>(
    config_arg: Option<PathBuf>,
    data_dir_arg: Option<PathBuf>,
    shutdown: F,
) -> Result<()>
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let loaded = Config::load(config_arg, data_dir_arg)?;
    let _logging_guard = logging::init(
        &loaded.config.log.level,
        &loaded.config.log.format,
        &loaded.log_dir,
    );
    let cfg = &loaded.config;

    let target = loaded.db_target()?;
    let db = Database::connect(
        &target,
        ConnectOptions {
            max_connections: cfg.database.max_connections,
            auto_migrate: cfg.database.auto_migrate,
        },
    )
    .await
    .context("failed to connect to database")?;

    let storage = LocalStorage::new(loaded.storage_root.clone());
    storage
        .ensure_dirs()
        .await
        .context("failed to prepare storage directories")?;

    let listen: SocketAddr = cfg
        .server
        .listen
        .parse()
        .with_context(|| format!("invalid server.listen: {}", cfg.server.listen))?;

    let mut state = AppState::with_defaults(
        db,
        storage,
        env!("CARGO_PKG_VERSION"),
        cfg.server.max_body_bytes,
    );
    state.cookie_secure = cfg.server.cookie_secure;
    state.session_ttl_hours = cfg.auth.session_ttl_hours;
    state.session_idle_hours = cfg.auth.session_idle_hours;
    state.upload_chunk_size_bytes = cfg.upload.chunk_size_bytes;
    state.upload_max_size_bytes = cfg.upload.max_size_bytes;
    state.upload_session_ttl_hours = cfg.upload.session_ttl_hours;
    state.upload_multipart_max_bytes = cfg.upload.multipart_max_bytes;
    state.public_base_url = cfg.server.public_base_url.trim().to_owned();
    state.online_window_seconds = cfg.client.online_window_sec;
    state.heartbeat_interval_seconds = cfg.client.heartbeat_interval_sec;
    state.min_heartbeat_interval_seconds = cfg.client.min_heartbeat_interval_sec;
    state.max_heartbeat_interval_seconds = cfg.client.max_heartbeat_interval_sec;

    let cleanup_state = state.clone();
    tokio::spawn(async move {
        run_cleanup_loop(cleanup_state).await;
    });
    let view_state = state.clone();
    tokio::spawn(async move {
        run_view_flush_loop(view_state).await;
    });
    let hot_state = state.clone();
    tokio::spawn(async move {
        run_hot_score_loop(hot_state).await;
    });
    let online_state = state.clone();
    tokio::spawn(async move {
        run_online_sample_loop(online_state).await;
    });
    let rollup_state = state.clone();
    tokio::spawn(async move {
        run_metrics_rollup_loop(rollup_state).await;
    });
    let shutdown_state = state.clone();

    let app = build_router(state);

    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .with_context(|| format!("failed to bind {listen}"))?;

    info!(
        %listen,
        version = env!("CARGO_PKG_VERSION"),
        base_dir = %loaded.base_dir.display(),
        config = %loaded.config_path.display(),
        data_dir = %loaded.data_dir.display(),
        storage_root = %loaded.storage_root.display(),
        log_dir = %loaded.log_dir.display(),
        "AppHub server started"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
        .context("server error")?;

    flush_views(&shutdown_state).await;
    info!("AppHub server stopped");
    Ok(())
}

async fn backup_command(
    config_arg: Option<PathBuf>,
    data_dir_arg: Option<PathBuf>,
    out: PathBuf,
) -> Result<()> {
    let loaded = Config::load(config_arg, data_dir_arg)?;
    let target = loaded.db_target()?;
    if let apphub_db::DbTarget::SqlitePath(path) = &target {
        if !path.exists() {
            bail!("database file not found: {}", path.display());
        }
    }
    let db = Database::connect(
        &target,
        ConnectOptions {
            max_connections: 1,
            auto_migrate: false,
        },
    )
    .await
    .context("failed to connect to database")?;
    db.backup_sqlite_to(&out)
        .await
        .context("failed to create backup")?;
    println!("backup written to {}", out.display());
    Ok(())
}

async fn admin_command(
    config_arg: Option<PathBuf>,
    data_dir_arg: Option<PathBuf>,
    command: AdminCommand,
) -> Result<()> {
    let loaded = Config::load(config_arg, data_dir_arg)?;
    let _logging_guard = logging::init(
        &loaded.config.log.level,
        &loaded.config.log.format,
        &loaded.log_dir,
    );
    let cfg = &loaded.config;
    let target = loaded.db_target()?;
    let db = Database::connect(
        &target,
        ConnectOptions {
            max_connections: cfg.database.max_connections,
            auto_migrate: true,
        },
    )
    .await
    .context("failed to connect to database")?;

    match command {
        AdminCommand::Create { username } => {
            let username = username.trim().to_owned();
            if username.is_empty() || username.chars().count() > 64 {
                bail!("username must be 1-64 characters");
            }
            if username.chars().any(char::is_control) {
                bail!("username contains control characters");
            }
            let mut db = db;
            if repo::auth::count_admins(&mut db).await? > 0 {
                bail!("an administrator already exists; use `admin reset-password` instead");
            }
            let password = read_password("Password: ")?;
            validate_password_policy(&password).map_err(|err| anyhow::anyhow!("{err}"))?;
            let password_hash =
                hash_password(&password).map_err(|_| anyhow::anyhow!("failed to hash password"))?;
            let now = now_ms();
            let admin_id = Uuid::now_v7().to_string();
            let mut tx = db.begin().await?;
            repo::auth::create_admin(
                &mut tx,
                &NewAdmin {
                    id: admin_id.clone(),
                    username: username.clone(),
                    password_hash,
                    now,
                },
            )
            .await?;
            repo::audit::insert_audit(
                &mut tx,
                &NewAudit {
                    id: Uuid::now_v7().to_string(),
                    actor_type: "system".to_owned(),
                    actor_id: None,
                    action: "admin.create".to_owned(),
                    resource_type: "admin".to_owned(),
                    resource_id: Some(admin_id),
                    summary: format!("通过 CLI 创建管理员：{username}"),
                    detail_json: None,
                    ip_hash: None,
                    created_at: now,
                },
            )
            .await?;
            tx.commit().await?;
            println!("administrator created: {username}");
            Ok(())
        }
        AdminCommand::ResetPassword { username } => {
            let username = username.trim().to_owned();
            let mut db = db;
            let admin = repo::auth::get_admin_by_username(&mut db, &username)
                .await?
                .ok_or_else(|| anyhow::anyhow!("administrator not found: {username}"))?;
            let password = read_password("New password: ")?;
            validate_password_policy(&password).map_err(|err| anyhow::anyhow!("{err}"))?;
            let password_hash =
                hash_password(&password).map_err(|_| anyhow::anyhow!("failed to hash password"))?;
            let now = now_ms();
            let mut tx = db.begin().await?;
            repo::auth::update_admin_password(&mut tx, &admin.id, &password_hash, now).await?;
            repo::auth::delete_all_sessions(&mut tx, &admin.id).await?;
            repo::audit::insert_audit(
                &mut tx,
                &NewAudit {
                    id: Uuid::now_v7().to_string(),
                    actor_type: "system".to_owned(),
                    actor_id: None,
                    action: "admin.password.reset".to_owned(),
                    resource_type: "admin".to_owned(),
                    resource_id: Some(admin.id),
                    summary: format!("通过 CLI 重置管理员密码：{username}"),
                    detail_json: None,
                    ip_hash: None,
                    created_at: now,
                },
            )
            .await?;
            tx.commit().await?;
            println!("password reset for administrator: {username}");
            Ok(())
        }
    }
}

fn read_password(prompt: &str) -> Result<String> {
    if let Ok(value) = std::env::var("APPHUB_ADMIN_PASSWORD") {
        if !value.is_empty() {
            return Ok(value);
        }
    }
    print!("{prompt}");
    io::stdout().flush().ok();
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .context("failed to read password from stdin")?;
    let password = line.trim_end_matches(['\r', '\n']).to_owned();
    if password.is_empty() {
        bail!("password must not be empty");
    }
    Ok(password)
}

async fn run_online_sample_loop(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    loop {
        interval.tick().await;
        if let Err(err) = sample_online_once(&state).await {
            tracing::warn!(error = %err, "online sampler failed");
        }
    }
}

async fn sample_online_once(state: &AppState) -> Result<()> {
    let now = now_ms();
    let cutoff = now - state.online_window_seconds.max(1) * 1000;
    let bucket = repo::metrics::hour_bucket(now);
    let mut db = state.db.clone();
    let filter = ProductFilter {
        status: Some("published".to_owned()),
        page: 1,
        page_size: 100,
        ..Default::default()
    };
    let (products, _) = repo::products::list_admin_products(&mut db, &filter)
        .await
        .context("failed to list published products for online sampling")?;
    for product in products {
        let online = repo::devices::online_count(&mut db, &product.id, cutoff).await?;
        repo::metrics::record_online_sample(&mut db, &product.id, bucket, online).await?;
    }
    Ok(())
}

async fn run_metrics_rollup_loop(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(900));
    loop {
        interval.tick().await;
        let now = now_ms();
        let db = state.db.clone();
        let result = async {
            let mut tx = db.begin().await?;
            repo::metrics::rollup_hourly_to_daily(&mut tx, now).await?;
            tx.commit().await
        }
        .await;
        if let Err(err) = result {
            tracing::warn!(error = %err, "metrics rollup failed");
        }
    }
}

async fn run_view_flush_loop(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    loop {
        interval.tick().await;
        flush_views(&state).await;
    }
}

async fn run_hot_score_loop(state: AppState) {
    loop {
        let delay = match recompute_hot_once(&state).await {
            Ok(()) => hot_recompute_interval_secs(&state).await,
            Err(err) => {
                tracing::warn!(error = %err, "hot score recompute failed");
                10
            }
        };
        tokio::time::sleep(Duration::from_secs(delay)).await;
    }
}

async fn recompute_hot_once(state: &AppState) -> Result<()> {
    let now = now_ms();
    let mut db = state.db.clone();
    let weights = repo::settings::hot_weights(&mut db)
        .await
        .context("failed to load hot weights")?;
    let mut tx = db.begin().await?;
    repo::products::recompute_hot_scores(&mut tx, &weights, now).await?;
    tx.commit().await?;
    Ok(())
}

async fn hot_recompute_interval_secs(state: &AppState) -> u64 {
    let mut db = state.db.clone();
    let Ok(rows) = repo::settings::list_settings(&mut db).await else {
        return 300;
    };
    for (key, value_json) in rows {
        if key == "hot.recompute_interval_sec" {
            if let Ok(value) = serde_json::from_str::<i64>(&value_json) {
                return value.clamp(30, 86_400) as u64;
            }
        }
    }
    300
}

async fn run_cleanup_loop(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(3600));
    loop {
        interval.tick().await;
        if let Err(err) = cleanup_once(&state).await {
            tracing::warn!(error = %err, "cleanup task failed");
        }
    }
}

async fn cleanup_once(state: &AppState) -> Result<()> {
    let now = now_ms();
    let mut db = state.db.clone();
    let expired_uploads = repo::files::expire_upload_sessions(&mut db, now)
        .await
        .context("failed to expire upload sessions")?;
    for upload_id in expired_uploads {
        if let Err(err) = state.storage.remove_upload_dir(&upload_id).await {
            tracing::warn!(error = %err, upload_id = %upload_id, "failed to remove expired upload chunks");
        }
    }
    repo::auth::delete_expired_sessions(&mut db, now)
        .await
        .context("failed to delete expired admin sessions")?;
    repo::idempotency::delete_expired(&mut db, now)
        .await
        .context("failed to delete expired idempotency keys")?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(%err, "failed to listen for Ctrl-C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                tracing::error!(%err, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn parses_windows_service_subcommands_with_global_args() {
        let cli = Cli::try_parse_from([
            "apphub",
            "install-service",
            "--exe-path",
            "C:/apphub.exe",
            "--config",
            "C:/cfg.toml",
            "--data-dir",
            "C:/data",
        ])
        .expect("parse install-service");
        assert!(matches!(cli.command, Some(Command::InstallService { .. })));
        assert_eq!(
            cli.config.as_deref(),
            Some(std::path::Path::new("C:/cfg.toml"))
        );
        assert_eq!(
            cli.data_dir.as_deref(),
            Some(std::path::Path::new("C:/data"))
        );

        let cli = Cli::try_parse_from(["apphub", "run-service", "--config", "x.toml"])
            .expect("parse run-service");
        assert!(matches!(cli.command, Some(Command::RunService)));
        assert_eq!(cli.config.as_deref(), Some(std::path::Path::new("x.toml")));

        let cli = Cli::try_parse_from(["apphub", "uninstall-service", "--purge-data"])
            .expect("parse uninstall-service");
        assert!(matches!(
            cli.command,
            Some(Command::UninstallService { purge_data: true })
        ));
    }
}
