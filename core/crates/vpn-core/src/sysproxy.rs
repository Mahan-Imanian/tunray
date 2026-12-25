// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const BYPASS: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.2*;172.30.*;172.31.*;192.168.*;<local>";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProxySettings {
    pub enable: u32,
    pub server: Option<String>,
    pub bypass: Option<String>,
    pub auto_config_url: Option<String>,
}

#[cfg(windows)]
mod reg {
    use super::ProxySettings;
    use anyhow::Result;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    pub fn open(path: &str) -> Result<RegKey> {
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(path, KEY_READ | KEY_WRITE)?;
        Ok(k)
    }

    fn put(k: &RegKey, name: &str, v: &Option<String>) -> Result<()> {
        match v {
            Some(s) => k.set_value(name, s)?,
            None => {
                let _ = k.delete_value(name);
            }
        }
        Ok(())
    }

    pub fn read(path: &str) -> Result<ProxySettings> {
        let k = open(path)?;
        Ok(ProxySettings {
            enable: k.get_value::<u32, _>("ProxyEnable").unwrap_or(0),
            server: k.get_value("ProxyServer").ok(),
            bypass: k.get_value("ProxyOverride").ok(),
            auto_config_url: k.get_value("AutoConfigURL").ok(),
        })
    }

    pub fn write(path: &str, s: &ProxySettings) -> Result<()> {
        let k = open(path)?;
        k.set_value("ProxyEnable", &s.enable)?;
        put(&k, "ProxyServer", &s.server)?;
        put(&k, "ProxyOverride", &s.bypass)?;
        put(&k, "AutoConfigURL", &s.auto_config_url)?;
        Ok(())
    }

    pub fn notify() {
        use windows_sys::Win32::Networking::WinInet::{INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED, InternetSetOptionW};
        unsafe {
            InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null_mut(), 0);
            InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_REFRESH, std::ptr::null_mut(), 0);
        }
    }
}

pub const SYSTEM_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
/// Windows runs each value here once, at this user's next sign-in, and deletes it first.
pub const RUN_ONCE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
pub const RUN_ONCE_NAME: &str = "TunRayRestoreProxy";

/// One change to the proxy journal at a time, across processes: the engine and `tunrayd --restore-proxy`. A wait
/// that times out goes ahead anyway, so a stuck process can't hold the proxy setting hostage.
#[cfg(windows)]
struct JournalLock(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl JournalLock {
    fn take() -> Self {
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let name: Vec<u16> = "Local\\TunRay.SystemProxyJournal\0".encode_utf16().collect();
        // SAFETY: a named mutex with default security, waited on once. The handle is closed in Drop.
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if !h.is_null() {
                WaitForSingleObject(h, 5000);
            }
            Self(h)
        }
    }
}

#[cfg(windows)]
impl Drop for JournalLock {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        if !self.0.is_null() {
            // SAFETY: the handle came from CreateMutexW above. ReleaseMutex fails harmlessly when the wait timed out.
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
}

/// A RunOnce value that puts the proxy back at the next sign-in, in case Windows shuts down while TunRay holds it.
/// On Linux and macOS `command` is the text of the sign-in entry.
struct RunOnce {
    key: String,
    command: String,
}

#[cfg(windows)]
pub fn read_system() -> Result<ProxySettings> {
    reg::read(SYSTEM_KEY)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use crate::unixproxy::current as read_system;

pub struct SystemProxy {
    key: String,
    journal: PathBuf,
    notify: bool,
    run_once: Option<RunOnce>,
}

impl SystemProxy {
    pub fn new(journal: impl Into<PathBuf>) -> Self {
        Self { key: SYSTEM_KEY.into(), journal: journal.into(), notify: true, run_once: None }
    }

    pub fn with_key(journal: impl Into<PathBuf>, key: &str) -> Self {
        Self { key: key.into(), journal: journal.into(), notify: false, run_once: None }
    }

    /// While the proxy is set, `command` sits under `key` (RUN_ONCE_KEY outside tests) as RUN_ONCE_NAME, so a shutdown
    /// that ends TunRay before it can restore the proxy is undone at the next sign-in. Every restore removes it.
    pub fn restore_at_sign_in(mut self, key: &str, command: String) -> Self {
        self.run_once = Some(RunOnce { key: key.into(), command });
        self
    }

    /// The RunOnce command, if it is set.
    #[cfg(windows)]
    pub fn sign_in_command(&self) -> Option<String> {
        let r = self.run_once.as_ref()?;
        reg::open(&r.key).ok()?.get_value(RUN_ONCE_NAME).ok()
    }

    pub fn journal_path(&self) -> &Path {
        &self.journal
    }

    pub fn is_ours(&self) -> bool {
        self.journal.exists()
    }

    #[cfg(windows)]
    pub fn read(&self) -> Result<ProxySettings> {
        reg::read(&self.key)
    }

    #[cfg(windows)]
    pub fn enable(&self, http_port: u16) -> Result<()> {
        self.enable_with(http_port, BYPASS)
    }

    #[cfg(windows)]
    pub fn enable_with(&self, http_port: u16, bypass: &str) -> Result<()> {
        let _lock = JournalLock::take();
        if !self.journal.exists() {
            let before = reg::read(&self.key)?;
            if let Some(dir) = self.journal.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.journal.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&before)?)?;
            std::fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()?;
            std::fs::rename(&tmp, &self.journal)?;
        }
        if let Some(r) = &self.run_once
            && let Err(e) = reg::open(&r.key).and_then(|k| Ok(k.set_value(RUN_ONCE_NAME, &r.command)?))
        {
            tracing::warn!("couldn't set the proxy to be restored at the next sign-in: {e:#}");
        }
        reg::write(&self.key, &ProxySettings { enable: 1, server: Some(format!("127.0.0.1:{http_port}")), bypass: Some(bypass.into()), auto_config_url: None })?;
        if self.notify {
            reg::notify();
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn restore(&self) -> Result<bool> {
        let _lock = JournalLock::take();
        let restored = match std::fs::read(&self.journal) {
            Ok(bytes) => {
                let before: ProxySettings = serde_json::from_slice(&bytes)?;
                reg::write(&self.key, &before)?;
                if self.notify {
                    reg::notify();
                }
                std::fs::remove_file(&self.journal)?;
                true
            }
            Err(_) => false,
        };
        // Also when there was no journal, so a value left by a crash doesn't run at the next sign-in for nothing.
        if let Some(r) = &self.run_once
            && let Ok(k) = reg::open(&r.key)
        {
            let _ = k.delete_value(RUN_ONCE_NAME);
        }
        Ok(restored)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub fn enable(&self, http_port: u16) -> Result<()> {
        self.enable_with(http_port, BYPASS)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub fn enable_with(&self, http_port: u16, bypass: &str) -> Result<()> {
        let _lock = crate::unixproxy::Lock::take(&self.journal);
        let before = match std::fs::read(&self.journal) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(_) => {
                let before = crate::unixproxy::snapshot()?;
                let tmp = self.journal.with_extension("tmp");
                std::fs::write(&tmp, serde_json::to_vec_pretty(&before)?)?;
                std::fs::File::open(&tmp)?.sync_all()?;
                std::fs::rename(&tmp, &self.journal)?;
                before
            }
        };
        if let (Some(r), Some(entry)) = (&self.run_once, crate::unixproxy::sign_in_entry()) {
            let put = entry.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&entry, &r.command));
            if let Err(e) = put {
                tracing::warn!("couldn't set the proxy to be restored at the next sign-in: {e:#}");
            }
        }
        crate::unixproxy::set(&before, http_port, bypass)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub fn restore(&self) -> Result<bool> {
        let _lock = crate::unixproxy::Lock::take(&self.journal);
        self.restore_locked()
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn restore_locked(&self) -> Result<bool> {
        let restored = match std::fs::read(&self.journal) {
            Ok(bytes) => {
                let before: Vec<crate::unixproxy::Saved> = serde_json::from_slice(&bytes)?;
                crate::unixproxy::put_back(&before)?;
                std::fs::remove_file(&self.journal)?;
                true
            }
            Err(_) => false,
        };
        if self.run_once.is_some()
            && let Some(entry) = crate::unixproxy::sign_in_entry()
        {
            let _ = std::fs::remove_file(entry);
        }
        Ok(restored)
    }

    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    pub fn enable(&self, _http_port: u16) -> Result<()> {
        anyhow::bail!("system proxy is only implemented on Windows")
    }

    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    pub fn enable_with(&self, _http_port: u16, _bypass: &str) -> Result<()> {
        anyhow::bail!("system proxy is only implemented on Windows")
    }

    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    pub fn restore(&self) -> Result<bool> {
        Ok(false)
    }
}

/// What `tunrayd --restore-proxy` does at sign-in: puts the proxy back from the journal and removes the RunOnce value,
/// unless an engine is running. A live engine owns the journal and restores it itself when it starts.
/// `engine_running` is asked while the journal lock is held. An engine opens its pipe before it touches the journal,
/// so one that starts after the answer waits for this restore and then journals the restored setting.
pub fn restore_at_sign_in(proxy: &SystemProxy, engine_running: impl FnOnce() -> bool) -> Result<bool> {
    #[cfg(windows)]
    let _lock = JournalLock::take();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let _lock = crate::unixproxy::Lock::take(&proxy.journal);
    if engine_running() {
        return Ok(false);
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return proxy.restore_locked();
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    // The mutex is recursive for this thread, so restore's own lock doesn't wait on this one.
    proxy.restore()
}
