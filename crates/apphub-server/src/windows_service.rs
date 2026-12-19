//! Windows Service Control Manager integration.
//!
//! `install-service` registers the service with auto-start; the SCM launches
//! `apphub.exe run-service ...`, which connects back through the dispatcher,
//! reports status and serves until a Stop/Shutdown control event.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result};
use windows_service::service::{
    ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode,
    ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

const SERVICE_NAME: &str = "AppHub";
const SERVICE_DISPLAY_NAME: &str = "AppHub Asset Management Service";
const SERVICE_DESCRIPTION: &str =
    "AppHub asset management platform (firmware, images, apps, PC and CLI artifacts).";

#[derive(Debug, Clone)]
struct ServiceArgs {
    config: Option<PathBuf>,
    data_dir: Option<PathBuf>,
}

static SERVICE_ARGS: OnceLock<ServiceArgs> = OnceLock::new();

define_windows_service!(ffi_service_main, service_main);

fn service_main(_arguments: Vec<OsString>) {
    if let Err(err) = run_service() {
        eprintln!("service error: {err:#}");
    }
}

/// Entry point called from `main` when the SCM launches `run-service`.
pub fn run_dispatcher(config: Option<PathBuf>, data_dir: Option<PathBuf>) -> Result<()> {
    let _ = SERVICE_ARGS.set(ServiceArgs { config, data_dir });
    service_dispatcher::start(SERVICE_NAME, ffi_service_main)
        .context("failed to connect to the Windows Service Control Manager")
}

fn run_service() -> Result<()> {
    let (stop_tx, mut stop_rx) = tokio::sync::mpsc::unbounded_channel::<()>();

    let event_handler = move |control_event| -> ServiceControlHandlerResult {
        match control_event {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = stop_tx.send(());
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        }
    };
    let status_handle = service_control_handler::register(SERVICE_NAME, event_handler)
        .context("failed to register service control handler")?;

    status_handle
        .set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Running,
            controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        })
        .context("failed to report running status")?;

    let args = SERVICE_ARGS.get().cloned().unwrap_or(ServiceArgs {
        config: None,
        data_dir: None,
    });
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("failed to create async runtime")?;

    let result = runtime.block_on(async move {
        crate::serve_with_shutdown(args.config, args.data_dir, async move {
            let _ = stop_rx.recv().await;
        })
        .await
    });

    let exit_code = if result.is_ok() {
        ServiceExitCode::Win32(0)
    } else {
        ServiceExitCode::ServiceSpecific(1)
    };
    let _ = status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Stopped,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code,
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    });
    result
}

fn default_data_root() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("apphub")
}

/// Register the service with the SCM. Must be run from an elevated prompt.
pub fn install_service(
    exe_path: Option<PathBuf>,
    config: Option<PathBuf>,
    data_dir: Option<PathBuf>,
) -> Result<()> {
    let exe = match exe_path {
        Some(path) => path,
        None => std::env::current_exe().context("failed to resolve current executable")?,
    };
    let exe = exe.canonicalize().unwrap_or(exe);

    let mut launch_arguments: Vec<OsString> = vec![OsString::from("run-service")];
    if let Some(config) = config.as_ref() {
        launch_arguments.push(OsString::from("--config"));
        launch_arguments.push(config.as_os_str().to_os_string());
    }
    if let Some(data_dir) = data_dir.as_ref() {
        launch_arguments.push(OsString::from("--data-dir"));
        launch_arguments.push(data_dir.as_os_str().to_os_string());
    }

    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .context("failed to open Service Control Manager (run as Administrator)")?;

    let service_info = ServiceInfo {
        name: OsString::from(SERVICE_NAME),
        display_name: OsString::from(SERVICE_DISPLAY_NAME),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments,
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };

    let service = manager
        .create_service(&service_info, ServiceAccess::CHANGE_CONFIG)
        .context("failed to create Windows service (is it already installed?)")?;
    let _ = service.set_description(SERVICE_DESCRIPTION);

    // Configure restart-on-failure via sc.exe (reset counter daily).
    let _ = std::process::Command::new("sc.exe")
        .args([
            "failure",
            SERVICE_NAME,
            "reset=",
            "86400",
            "actions=",
            "restart/5000/restart/5000/restart/5000",
        ])
        .status();

    println!("Windows service '{SERVICE_NAME}' installed with automatic startup.");
    println!("Start it with: sc.exe start {SERVICE_NAME}");
    Ok(())
}

/// Stop and remove the service. Data under ProgramData is kept unless `purge_data` is set.
pub fn uninstall_service(data_dir: Option<PathBuf>, purge_data: bool) -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .context("failed to open Service Control Manager (run as Administrator)")?;

    match manager.open_service(SERVICE_NAME, ServiceAccess::STOP | ServiceAccess::DELETE) {
        Ok(service) => {
            if let Ok(status) = service.query_status() {
                if status.current_state != ServiceState::Stopped {
                    let _ = service.stop();
                    for _ in 0..30 {
                        std::thread::sleep(Duration::from_millis(500));
                        match service.query_status() {
                            Ok(status) if status.current_state == ServiceState::Stopped => break,
                            _ => {}
                        }
                    }
                }
            }
            if let Err(err) = service.delete() {
                eprintln!("warning: failed to delete service: {err}");
            } else {
                println!("Windows service '{SERVICE_NAME}' removed.");
            }
        }
        Err(_) => {
            println!("Windows service '{SERVICE_NAME}' is not installed.");
        }
    }

    if purge_data {
        let root = data_dir.unwrap_or_else(default_data_root);
        if root.exists() {
            std::fs::remove_dir_all(&root)
                .with_context(|| format!("failed to remove {}", root.display()))?;
            println!("Removed data directory: {}", root.display());
        } else {
            println!("Data directory does not exist: {}", root.display());
        }
    }
    Ok(())
}
