// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What Windows' service manager says about TunRay's service. When the engine can't reach the service's pipe, this
//! tells "not installed" from "installed but stopped", and lets the engine start a stopped service on its own.

use anyhow::{Context, Result};
use windows_service::service::{ServiceAccess, ServiceExitCode, ServiceState};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use crate::SERVICE_NAME;

#[derive(Debug, Clone, PartialEq)]
pub enum SvcState {
    NotInstalled,
    /// Stopped. A non-zero code is the error it last stopped with.
    Stopped {
        exit_code: u32,
    },
    Starting,
    Running,
    Unknown(String),
}

impl std::fmt::Display for SvcState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SvcState::NotInstalled => write!(f, "not installed"),
            SvcState::Stopped { exit_code: 0 } => write!(f, "stopped"),
            SvcState::Stopped { exit_code } => write!(f, "stopped (error {exit_code})"),
            SvcState::Starting => write!(f, "starting"),
            SvcState::Running => write!(f, "running"),
            SvcState::Unknown(e) => write!(f, "unknown ({e})"),
        }
    }
}

pub fn query() -> SvcState {
    let manager = match ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT) {
        Ok(m) => m,
        Err(e) => return SvcState::Unknown(e.to_string()),
    };
    let svc = match manager.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS) {
        Ok(s) => s,
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => return SvcState::NotInstalled,
        Err(e) => return SvcState::Unknown(e.to_string()),
    };
    match svc.query_status() {
        Ok(st) => match st.current_state {
            ServiceState::Running => SvcState::Running,
            ServiceState::StartPending | ServiceState::ContinuePending => SvcState::Starting,
            ServiceState::Stopped | ServiceState::StopPending | ServiceState::Paused | ServiceState::PausePending => {
                let exit_code = match st.exit_code {
                    ServiceExitCode::Win32(c) => c,
                    ServiceExitCode::ServiceSpecific(c) => c,
                };
                SvcState::Stopped { exit_code }
            }
        },
        Err(e) => SvcState::Unknown(e.to_string()),
    }
}

/// Starts the service. Signed-in users may do this because the installer grants them the start right. The service
/// doesn't run until VPN mode needs it, and stops again once the app is gone.
pub fn start() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).context("opening the service manager")?;
    let svc = manager.open_service(SERVICE_NAME, ServiceAccess::START).context("opening the TunRay service")?;
    match svc.start::<&str>(&[]) {
        // ERROR_SERVICE_ALREADY_RUNNING: Windows had restarted it after a crash.
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1056) => Ok(()),
        r => r.context("starting the TunRay service"),
    }
}

/// Whether Windows starts the service at boot. Only the service sets this, as SYSTEM: on while a session has changed
/// network settings, so a crash or power loss is put right at the next boot, and off again once they are restored.
pub fn set_boot_start(on: bool) -> Result<()> {
    let sc = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("sc.exe")).unwrap_or_else(|| "sc.exe".into());
    let mut cmd = std::process::Command::new(sc);
    cmd.args(["config", SERVICE_NAME, "start=", if on { "auto" } else { "demand" }]);
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().context("running sc.exe")?;
    anyhow::ensure!(out.status.success(), "sc.exe config failed: {}", String::from_utf8_lossy(&out.stdout).trim());
    Ok(())
}
