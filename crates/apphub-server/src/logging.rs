//! Logging initialization: console output plus optional daily rolling file.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

/// Keeps the non-blocking file appender alive for the lifetime of the process.
pub struct LoggingGuard {
    pub _file_guard: Option<WorkerGuard>,
}

/// Initialize tracing. Console output is always enabled; file logging is added
/// when `log_dir` can be created. `RUST_LOG` takes precedence over `level`.
pub fn init(level: &str, format: &str, log_dir: &Path) -> LoggingGuard {
    let filter = std::env::var("RUST_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .and_then(|value| EnvFilter::try_new(value).ok())
        .unwrap_or_else(|| EnvFilter::new(level));

    let (file_writer, guard) = match std::fs::create_dir_all(log_dir) {
        Ok(()) => {
            let appender = tracing_appender::rolling::daily(log_dir, "apphub.log");
            let (writer, guard) = tracing_appender::non_blocking(appender);
            (Some(writer), Some(guard))
        }
        Err(err) => {
            eprintln!(
                "warning: cannot create log directory {}: {err}; file logging disabled",
                log_dir.display()
            );
            (None, None)
        }
    };

    if format.eq_ignore_ascii_case("json") {
        let console = fmt::layer().with_target(true).json();
        let file = file_writer.map(|writer| {
            fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .json()
                .with_writer(writer)
        });
        tracing_subscriber::registry()
            .with(filter)
            .with(console)
            .with(file)
            .init();
    } else {
        let console = fmt::layer().with_target(true);
        let file = file_writer.map(|writer| {
            fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .with_writer(writer)
        });
        tracing_subscriber::registry()
            .with(filter)
            .with(console)
            .with(file)
            .init();
    }

    LoggingGuard { _file_guard: guard }
}
