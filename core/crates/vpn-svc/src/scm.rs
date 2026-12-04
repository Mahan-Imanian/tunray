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
/// starts at boot anyway, so this only brings back one that stopped.
pub fn start() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).context("opening the service manager")?;
    let svc = manager.open_service(SERVICE_NAME, ServiceAccess::START).context("opening the TunRay service")?;
    svc.start::<&str>(&[]).context("starting the TunRay service")
}
