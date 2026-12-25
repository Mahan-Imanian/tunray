// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Write-ahead journal for system changes VPN mode depends on.
//!
//! Xray removes its routes, WFP filters and Wintun adapter even after a crash, but restores "weak host send" only on a clean
//! stop, so each change is flushed here first and the next start puts the previous values back.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    WeakHostSend { luid: u64, ipv6: bool, was_enabled: bool },
}

/// Real on Windows, faked in tests.
pub trait SystemOps {
    fn weak_host_send(&self, luid: u64, ipv6: bool) -> Result<bool>;
    fn set_weak_host_send(&self, luid: u64, ipv6: bool, enabled: bool) -> Result<()>;
}

pub struct Journal {
    path: PathBuf,
}

impl Journal {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn pending(&self) -> Vec<Change> {
        std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write(&self, changes: &[Change]) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(changes)?)?;
        std::fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()?;
        std::fs::rename(&tmp, &self.path).context("saving the change journal")?;
        Ok(())
    }

    /// The first value recorded wins, so a repeated call can't overwrite the user's original with ours.
    pub fn remember_weak_host_send(&self, ops: &dyn SystemOps, luid: u64, ipv6: bool) -> Result<()> {
        let mut changes = self.pending();
        if changes.iter().any(|c| matches!(c, Change::WeakHostSend { luid: l, ipv6: v, .. } if *l == luid && *v == ipv6)) {
            return Ok(());
        }
        let was_enabled = ops.weak_host_send(luid, ipv6)?;
        changes.push(Change::WeakHostSend { luid, ipv6, was_enabled });
        self.write(&changes)
    }

    /// Restores newest first. Entries that fail stay so the next start tries again.
    pub fn restore(&self, ops: &dyn SystemOps) -> Result<Vec<Change>> {
        let changes = self.pending();
        let mut done = Vec::new();
        let mut failed = Vec::new();
        for c in changes.into_iter().rev() {
            let r = match &c {
                Change::WeakHostSend { luid, ipv6, was_enabled } => ops.set_weak_host_send(*luid, *ipv6, *was_enabled),
            };
            match r {
                Ok(()) => done.push(c),
                Err(e) => {
                    tracing::warn!("could not restore {c:?}: {e:#}");
                    failed.push(c);
                }
            }
        }
        if failed.is_empty() {
            let _ = std::fs::remove_file(&self.path);
        } else {
            failed.reverse();
            self.write(&failed)?;
        }
        Ok(done)
    }
}

pub struct WindowsOps;

/// Only Windows has these settings, so elsewhere nothing is changed or remembered.
#[cfg(not(windows))]
impl SystemOps for WindowsOps {
    fn weak_host_send(&self, _: u64, _: bool) -> Result<bool> {
        anyhow::bail!("this system has no such setting")
    }

    fn set_weak_host_send(&self, _: u64, _: bool, _: bool) -> Result<()> {
        Ok(())
    }
}

#[cfg(windows)]
impl WindowsOps {
    fn row(luid: u64, ipv6: bool) -> Result<windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPINTERFACE_ROW> {
        use windows_sys::Win32::NetworkManagement::IpHelper::*;
        use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
        let mut row: MIB_IPINTERFACE_ROW = unsafe { std::mem::zeroed() };
        unsafe { InitializeIpInterfaceEntry(&mut row) };
        row.Family = if ipv6 { AF_INET6 } else { AF_INET };
        row.InterfaceLuid.Value = luid;
        let rc = unsafe { GetIpInterfaceEntry(&mut row) };
        anyhow::ensure!(rc == 0, "GetIpInterfaceEntry failed with {rc}");
        Ok(row)
    }
}

#[cfg(windows)]
impl SystemOps for WindowsOps {
    fn weak_host_send(&self, luid: u64, ipv6: bool) -> Result<bool> {
        Ok(Self::row(luid, ipv6)?.WeakHostSend)
    }

    /// Needs administrator rights, so only the service calls it.
    fn set_weak_host_send(&self, luid: u64, ipv6: bool, enabled: bool) -> Result<()> {
        use windows_sys::Win32::NetworkManagement::IpHelper::{GetIpInterfaceEntry, InitializeIpInterfaceEntry, MIB_IPINTERFACE_ROW, SetIpInterfaceEntry};
        use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
        // An adapter that no longer exists (another VPN that disconnected) took its setting with it.
        let mut probe: MIB_IPINTERFACE_ROW = unsafe { std::mem::zeroed() };
        unsafe { InitializeIpInterfaceEntry(&mut probe) };
        probe.Family = if ipv6 { AF_INET6 } else { AF_INET };
        probe.InterfaceLuid.Value = luid;
        if matches!(unsafe { GetIpInterfaceEntry(&mut probe) }, 2 | 1168) {
            return Ok(());
        }
        let mut row = Self::row(luid, ipv6)?;
        row.WeakHostSend = enabled;
        // SetIpInterfaceEntry rejects a row whose SitePrefixLength is set for IPv4.
        if !ipv6 {
            row.SitePrefixLength = 0;
        }
        let rc = unsafe { SetIpInterfaceEntry(&mut row) };
        anyhow::ensure!(rc == 0, "SetIpInterfaceEntry failed with {rc}");
        Ok(())
    }
}
