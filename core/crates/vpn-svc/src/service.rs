// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::ffi::OsString;
use std::time::Duration;

use anyhow::Result;
use tokio_util::sync::CancellationToken;
use vpn_svc::SERVICE_NAME;
use windows_service::service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::{define_windows_service, service_dispatcher};

use crate::vpn::Controller;

const ERROR_FAILED_SERVICE_CONTROLLER_CONNECT: i32 = 1063;

define_windows_service!(ffi_service_main, service_main);

pub fn run_dispatcher(usage: &str) -> Result<()> {
    match service_dispatcher::start(SERVICE_NAME, ffi_service_main) {
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(ERROR_FAILED_SERVICE_CONTROLLER_CONNECT) => {
            println!("{usage}");
            Ok(())
        }
        r => Ok(r?),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?)
}

pub fn run_console() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(std::env::var("VPN_LOG").unwrap_or_else(|_| "info".into())).with_ansi(false).with_writer(std::io::stderr).init();
    // Without administrator rights nothing is set up: no data folder, no journal, no recovery.
    let data = if vpn_core::netenv::is_elevated() { vpn_svc::secure::prepare_data_dir() } else { Err(anyhow::anyhow!("not running as administrator")) };
    runtime()?.block_on(async {
        vpn_core::decoy::start();
        let ctrl = Controller::new(data);
        tracing::info!("run-console: elevated = {}", ctrl.elevated);
        let cancel = CancellationToken::new();
        let c = cancel.clone();
        tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            c.cancel();
        });
        let r = crate::server::run(ctrl.clone(), cancel, false).await;
        ctrl.shutdown().await;
        r
    })
}

fn service_main(_args: Vec<OsString>) {
    let data = vpn_svc::secure::prepare_data_dir();
    if let Ok(dir) = &data
        && let Ok(f) = std::fs::File::create(dir.join("svc.log"))
    {
        tracing_subscriber::fmt().with_env_filter("info").with_ansi(false).with_writer(std::sync::Mutex::new(f)).init();
    }
    if let Err(e) = run_service(data) {
        tracing::error!("service failed: {e:#}");
    }
}

fn status(state: ServiceState, accept: ServiceControlAccept, wait: Duration, code: u32) -> ServiceStatus {
    ServiceStatus { service_type: ServiceType::OWN_PROCESS, current_state: state, controls_accepted: accept, exit_code: ServiceExitCode::Win32(code), checkpoint: 0, wait_hint: wait, process_id: None }
}

fn run_service(data: Result<std::path::PathBuf>) -> Result<()> {
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    let handle = service_control_handler::register(SERVICE_NAME, move |ev| match ev {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            c.cancel();
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    handle.set_service_status(status(ServiceState::StartPending, ServiceControlAccept::empty(), Duration::from_secs(10), 0))?;
    crate::vpn::AS_SERVICE.store(true, std::sync::atomic::Ordering::Relaxed);
    let rt = runtime()?;
    let r = rt.block_on(async {
        vpn_core::decoy::start();
        let ctrl = Controller::new(data);
        handle.set_service_status(status(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN, Duration::default(), 0))?;
        let r = crate::server::run(ctrl.clone(), cancel, true).await;
        handle.set_service_status(status(ServiceState::StopPending, ServiceControlAccept::empty(), Duration::from_secs(15), 0))?;
        ctrl.shutdown().await;
        let me = ctrl.clone();
        let _ = tokio::task::spawn_blocking(move || me.set_boot_start(me.needs_boot_recovery())).await;
        r
    });
    if let Err(e) = &r {
        tracing::error!("{e:#}");
    }
    handle.set_service_status(status(ServiceState::Stopped, ServiceControlAccept::empty(), Duration::default(), if r.is_ok() { 0 } else { 1 }))?;
    Ok(())
}
