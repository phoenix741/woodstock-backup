//! Windows service management, shared by the Agent (`ws_client_daemon`) and the
//! Updater. The service *hosting* entry points are in the Agent's own
//! `service_host` module.

use eyre::WrapErr;
use std::{
    ffi::OsString,
    thread::sleep,
    time::{Duration, Instant},
};
use tracing::error;
use windows_service::{
    service::{
        ServiceAccess, ServiceErrorControl, ServiceInfo, ServiceStartType, ServiceState,
        ServiceType,
    },
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use windows_sys::Win32::Foundation::ERROR_SERVICE_DOES_NOT_EXIST;

/// Name of the Agent service.
pub const SERVICE_NAME: &str = "woodstock_client_daemon";
/// Name shown in the services console.
pub const SERVICE_DISPLAY_NAME: &str = "Woodstock Client Daemon";
/// Type of the Agent service.
pub const SERVICE_TYPE: ServiceType = ServiceType::OWN_PROCESS;

/// Registers and starts the Agent service, for a portable installation (the
/// MSI registers it itself).
///
/// # Errors
/// Returns an error if the service cannot be created or started.
pub fn install_service(config_dir: Option<String>) -> eyre::Result<()> {
    let manager_access = ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE;
    let service_manager = ServiceManager::local_computer(None::<&str>, manager_access)?;

    let service_binary_path =
        ::std::env::current_exe().wrap_err("Can't find the current executable path")?;

    let launch_arguments = match config_dir {
        Some(dir) => vec![
            OsString::from("--config-dir"),
            OsString::from(dir),
            OsString::from("run-service"),
        ],
        None => vec![OsString::from("run-service")],
    };

    let service_info = ServiceInfo {
        name: OsString::from(SERVICE_NAME),
        display_name: OsString::from(SERVICE_DISPLAY_NAME),
        service_type: SERVICE_TYPE,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: service_binary_path,
        launch_arguments: launch_arguments.clone(),
        dependencies: vec![],
        account_name: None, // run as System
        account_password: None,
    };
    let service = service_manager.create_service(
        &service_info,
        ServiceAccess::CHANGE_CONFIG | ServiceAccess::START,
    )?;
    service.set_description("Woodstock Backup Software Daemon")?;

    // Start the service
    service.start(&launch_arguments)?;

    Ok(())
}

/// Stops and removes the Agent service.
///
/// # Errors
/// Returns an error if the service cannot be reached or removed.
pub fn uninstall_service() -> eyre::Result<()> {
    let manager_access = ServiceManagerAccess::CONNECT;
    let service_manager = ServiceManager::local_computer(None::<&str>, manager_access)?;

    let service_access = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE;
    let service = service_manager.open_service(SERVICE_NAME, service_access)?;

    service.delete()?;
    if service.query_status()?.current_state != ServiceState::Stopped {
        service.stop()?;
    }
    drop(service);

    let start = Instant::now();
    let timeout = Duration::from_secs(5);
    while start.elapsed() < timeout {
        if let Err(windows_service::Error::Winapi(e)) =
            service_manager.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS)
        {
            if e.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST as i32) {
                tracing::info!("{SERVICE_NAME} is deleted.");
                return Ok(());
            }
        }
        sleep(Duration::from_secs(1));
    }
    tracing::info!("{SERVICE_NAME} is marked for deletion.");

    Ok(())
}

/// Waits (polling) for the service to reach `target_state`, up to `timeout`.
fn wait_for_state(
    service: &windows_service::service::Service,
    target_state: ServiceState,
    timeout: Duration,
) -> eyre::Result<bool> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if service.query_status()?.current_state == target_state {
            return Ok(true);
        }
        sleep(Duration::from_secs(1));
    }
    Ok(false)
}

/// Stops then starts the service, verifying it actually comes back to
/// `Running` — retrying the start once before giving up. For manual use
/// (`ws_client_daemon restart-service`).
///
/// # Errors
/// Returns an error if the service cannot be reached, or if it fails to
/// reach `Running` after the stop/start cycle and one retry.
pub fn restart_service() -> eyre::Result<()> {
    let manager_access = ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE;
    let service_manager = ServiceManager::local_computer(None::<&str>, manager_access)?;

    tracing::info!("Opening service...");

    let service = service_manager.open_service(
        SERVICE_NAME,
        ServiceAccess::CHANGE_CONFIG
            | ServiceAccess::STOP
            | ServiceAccess::START
            | ServiceAccess::QUERY_STATUS,
    )?;

    if service.query_status()?.current_state == ServiceState::Running {
        tracing::info!("Stopping service for restart...");
        service.stop()?;

        tracing::info!("Waiting for service to stop...");
        if !wait_for_state(&service, ServiceState::Stopped, Duration::from_secs(5))? {
            error!("Service did not reach Stopped state within timeout, starting anyway");
        }
    }

    for attempt in 1..=2 {
        tracing::info!("Starting service (attempt {attempt}/2)...");
        if let Err(e) = service.start(&Vec::<OsString>::new()) {
            error!("service.start() failed on attempt {attempt}/2: {e:?}");
        } else if wait_for_state(&service, ServiceState::Running, Duration::from_secs(10))? {
            tracing::info!("Service restarted successfully");
            return Ok(());
        } else {
            error!(
                "Service did not reach Running state after start (attempt {attempt}/2), current state: {:?}",
                service.query_status()?.current_state
            );
        }
    }

    let final_state = service.query_status()?.current_state;
    error!("Failed to restart service after 2 attempts, final state: {final_state:?}");
    Err(eyre::eyre!(
        "Failed to restart service: did not reach Running state, final state: {final_state:?}"
    ))
}

/// Starts the Agent service if it is stopped.
///
/// # Errors
/// Returns an error if the service cannot be reached or started.
pub fn start_if_stopped() -> eyre::Result<()> {
    let service_manager =
        ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = service_manager.open_service(
        SERVICE_NAME,
        ServiceAccess::START | ServiceAccess::QUERY_STATUS,
    )?;

    if service.query_status()?.current_state == ServiceState::Stopped {
        service.start(&Vec::<OsString>::new())?;
    }
    Ok(())
}
