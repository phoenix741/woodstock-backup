//! Windows service *hosting* entry points for `ws_client_daemon`.
//!
//! The service *management* helpers are in the shared
//! `woodstock_client_rs::winserv` module.

use crate::{start_client, Cli};
use clap::Parser;
use std::time::Duration;
use std::{
    ffi::OsString,
    sync::{Arc, Mutex},
};
use tokio::sync::oneshot;
use tracing::{error, info};
use windows_service::{
    define_windows_service,
    service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus},
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher, Result,
};
use woodstock_client_rs::winserv::{SERVICE_NAME, SERVICE_TYPE};

/// Time the service manager is asked to wait for the Agent to be ready.
const START_WAIT_HINT: Duration = Duration::from_secs(30);
/// Time announced to stop: removing a VSS snapshot can be slow.
const STOP_WAIT_HINT: Duration = Duration::from_secs(120);
/// Any non-zero Win32 code marks the service as failed.
const ERROR_EXIT_CODE: u32 = 1;

pub fn run() -> Result<()> {
    service_dispatcher::start(SERVICE_NAME, ffi_service_main)
}

define_windows_service!(ffi_service_main, woodstock_service_main);

pub fn woodstock_service_main(_arguments: Vec<OsString>) {
    let args = Cli::parse();
    let config_dir = args.config_dir;

    info!(
        "Starting Woodstock service with config_dir: {:?}",
        config_dir
    );

    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            error!("Failed to create Tokio runtime: {:?}", e);
            return;
        }
    };

    rt.block_on(async {
        if let Err(e) = run_service(config_dir).await {
            error!("Service error: {:?}", e);
        } else {
            info!("Service completed successfully");
        }
    });
}

pub async fn run_service(config_dir: Option<String>) -> eyre::Result<()> {
    // Create a channel to be able to poll a stop event from the service worker loop.
    let (signal_tx, signal_rx) = oneshot::channel::<()>();
    let signal_tx = Arc::new(Mutex::new(Some(signal_tx)));

    // Define system service event handler that will be receiving service events.
    let event_handler = {
        let signal_tx = Arc::clone(&signal_tx);
        move |control_event| -> ServiceControlHandlerResult {
            match control_event {
                // Notifies a service to report its current status information to the service
                // control manager. Always return NoError even if not implemented.
                ServiceControl::Interrogate => {
                    info!("Service control: Interrogate received");
                    ServiceControlHandlerResult::NoError
                }

                // Handle stop
                ServiceControl::Stop => {
                    info!("Service control: Stop signal received - initiating shutdown");
                    if let Ok(mut signal_tx) = signal_tx.lock() {
                        if let Some(signal_tx) = signal_tx.take() {
                            info!("Sending shutdown signal to main service");
                            if let Err(e) = signal_tx.send(()) {
                                error!("Failed to send shutdown signal: {:?}", e);
                            } else {
                                info!("Shutdown signal sent successfully");
                            }
                        } else {
                            info!("Shutdown signal already sent");
                        }
                    } else {
                        error!("Failed to acquire lock on shutdown signal sender");
                    }

                    ServiceControlHandlerResult::NoError
                }

                ServiceControl::Shutdown => {
                    info!("Service control: Shutdown signal received");
                    if let Ok(mut signal_tx) = signal_tx.lock() {
                        if let Some(signal_tx) = signal_tx.take() {
                            info!("Sending shutdown signal to main service (shutdown)");
                            let _ = signal_tx.send(());
                        }
                    }
                    ServiceControlHandlerResult::NoError
                }

                ServiceControl::Pause => {
                    info!("Service control: Pause received (not implemented)");
                    ServiceControlHandlerResult::NotImplemented
                }

                ServiceControl::Continue => {
                    info!("Service control: Continue received (not implemented)");
                    ServiceControlHandlerResult::NotImplemented
                }

                other => {
                    info!(
                        "Service control: Unknown control event received: {:?}",
                        other
                    );
                    ServiceControlHandlerResult::NotImplemented
                }
            }
        }
    };

    info!("Registering service control handler...");
    let status_handle = service_control_handler::register(SERVICE_NAME, event_handler)?;

    let report = move |state: ServiceState, exit_code: u32| {
        status_handle.set_service_status(ServiceStatus {
            service_type: SERVICE_TYPE,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(exit_code),
            checkpoint: 0,
            wait_hint: match state {
                ServiceState::StartPending => START_WAIT_HINT,
                ServiceState::StopPending => STOP_WAIT_HINT,
                _ => Duration::default(),
            },
            process_id: None,
        })
    };

    // Running is reported only once the Agent can serve, so that a failed
    // start is seen by the installer, which then rolls an update back.
    report(ServiceState::StartPending, 0)?;
    let ready = move || {
        info!("Service is now running");
        report(ServiceState::Running, 0)?;
        Ok(())
    };

    // The service manager is told that stopping has begun.
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        if signal_rx.await.is_ok() {
            if let Err(err) = report(ServiceState::StopPending, 0) {
                error!("Failed to report the service as stopping: {err}");
            }
            let _ = stop_tx.send(());
        }
    });

    let result = start_client(config_dir, ready, stop_rx).await;

    info!("Main client stopped, setting service status to Stopped...");
    report(
        ServiceState::Stopped,
        if result.is_ok() { 0 } else { ERROR_EXIT_CODE },
    )?;
    result
}
