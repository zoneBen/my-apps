mod config;
mod logging;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use apphub_api::{build_router, AppState};
use apphub_db::{ConnectOptions, Database};
use apphub_storage::LocalStorage;
use clap::{Parser, Subcommand};
use tracing::info;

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
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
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
    }
}

async fn serve(config_arg: Option<PathBuf>, data_dir_arg: Option<PathBuf>) -> Result<()> {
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

    let state = AppState {
        db,
        storage,
        version: env!("CARGO_PKG_VERSION"),
        max_body_bytes: cfg.server.max_body_bytes,
    };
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
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    info!("AppHub server stopped");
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
