// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! `vpn-svc install` and `vpn-svc uninstall`, run by the installer as administrator.

use std::ffi::OsString;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use vpn_svc::{DISPLAY_NAME, SERVICE_NAME};
use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl, ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState, ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;

fn not_found(e: &windows_service::Error) -> bool {
    matches!(e, windows_service::Error::Winapi(io) if io.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST))
}

fn wait_stopped(svc: &windows_service::service::Service) -> Result<()> {
    let start = Instant::now();
    while svc.query_status()?.current_state != ServiceState::Stopped {
        if start.elapsed() > Duration::from_secs(30) {
            bail!("the service did not stop within 30 s");
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

fn stop(svc: &windows_service::service::Service) -> Result<()> {
    if svc.query_status()?.current_state != ServiceState::Stopped {
        let _ = svc.stop();
        wait_stopped(svc)?;
    }
    Ok(())
}

pub fn install() -> Result<()> {
    let exe = std::env::current_exe()?;
    if !vpn_svc::secure::in_program_files(&exe) {
        bail!("tunray-svc.exe must be installed under Program Files to run as a service ({} is not)", exe.display());
    }
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE).context("opening the service manager (run as administrator)")?;
    let info = ServiceInfo {
        name: OsString::from(SERVICE_NAME),
        display_name: OsString::from(DISPLAY_NAME),
        service_type: ServiceType::OWN_PROCESS,
        // Started by the engine when VPN mode is used, and stopped once the app is gone. While a session runs the
        // service switches itself to start at boot, so a crash or power loss is still cleaned up.
        start_type: ServiceStartType::OnDemand,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec![],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::STOP | ServiceAccess::CHANGE_CONFIG;
    let svc = match manager.open_service(SERVICE_NAME, access) {
        Ok(svc) => {
            stop(&svc)?;
            svc.change_config(&info)?;
            svc
        }
        Err(e) if not_found(&e) => manager.create_service(&info, access)?,
        Err(e) => return Err(e).context("opening the existing service"),
    };
    svc.set_description("Runs VPN mode for TunRay. It only accepts requests from this PC and builds every Xray config itself.")?;
    let restart = |s| ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(s) };
    svc.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86_400)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![restart(5), restart(30)]),
    })?;
    // Signed-in users may start it (RP for IU); the rest is Windows' default. The engine uses this to start it for
    // VPN mode without asking for administrator rights.
    let sc = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("sc.exe")).unwrap_or_else(|| "sc.exe".into());
    let sddl = "D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)(A;;CCLCSWRPLOCRRC;;;IU)(A;;CCLCSWLOCRRC;;;SU)";
    match std::process::Command::new(sc).args(["sdset", SERVICE_NAME, sddl]).output() {
        Ok(o) if o.status.success() => {}
        Ok(o) => eprintln!("Could not let users start the service: {}", String::from_utf8_lossy(&o.stdout).trim()),
        Err(e) => eprintln!("Could not let users start the service: {e}"),
    }
    println!("Installed {SERVICE_NAME}. It starts when VPN mode is used.");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).context("opening the service manager (run as administrator)")?;
    match manager.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE) {
        Ok(svc) => {
            // Stopping turns VPN mode off and restores the journal.
            stop(&svc)?;
            svc.delete()?;
            println!("Removed {SERVICE_NAME}.");
        }
        Err(e) if not_found(&e) => println!("{SERVICE_NAME} is not installed."),
        Err(e) => return Err(e).context("opening the service"),
    }
    if let Some(dir) = vpn_svc::secure::trusted_data_dir() {
        let journal = vpn_core::journal::Journal::new(dir.join("vpn.journal.json"));
        if !journal.pending().is_empty() {
            let _ = journal.restore(&vpn_core::journal::WindowsOps);
            if !journal.pending().is_empty() {
                eprintln!("Some network settings couldn't be put back, so {} is kept", dir.display());
                return Ok(());
            }
        }
        std::fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    Ok(())
}
