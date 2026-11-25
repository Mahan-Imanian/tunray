//! Write-ahead journal for system changes that VPN mode depends on (register 4).
//!
//! Xray removes its own routes, WFP filters and Wintun adapter when it exits, even after a crash.
//! What it restores only on a clean stop is the "weak host send" setting it changes on the physical
//! adapter. Each change is written and flushed here before it is made, so if the engine is killed
//! the next start puts the previous values back.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    WeakHostSend { luid: u64, ipv6: bool, was_enabled: bool },
}

/// The system calls the journal needs; real on Windows, faked in tests.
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

    /// Records the current value before anything changes it. The first value recorded for a
    /// setting wins, so a repeated call can't overwrite the user's original with ours.
    pub fn remember_weak_host_send(&self, ops: &dyn SystemOps, luid: u64, ipv6: bool) -> Result<()> {
        let mut changes = self.pending();
        if changes.iter().any(|c| matches!(c, Change::WeakHostSend { luid: l, ipv6: v, .. } if *l == luid && *v == ipv6)) {
            return Ok(());
        }
        let was_enabled = ops.weak_host_send(luid, ipv6)?;
        changes.push(Change::WeakHostSend { luid, ipv6, was_enabled });
        self.write(&changes)
    }

    /// Puts every recorded setting back, newest first, then clears the journal. Entries that fail
    /// stay in the journal so the next start tries again. Returns what was restored.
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

#[cfg(windows)]
pub struct WindowsOps;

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

    /// Needs administrator rights; the engine only calls it once it runs as the service (M3).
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
