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

#[cfg(windows)]
pub fn read_system() -> Result<ProxySettings> {
    reg::read(SYSTEM_KEY)
}

pub struct SystemProxy {
    key: String,
    journal: PathBuf,
    notify: bool,
}

impl SystemProxy {
    pub fn new(journal: impl Into<PathBuf>) -> Self {
        Self { key: SYSTEM_KEY.into(), journal: journal.into(), notify: true }
    }

    pub fn with_key(journal: impl Into<PathBuf>, key: &str) -> Self {
        Self { key: key.into(), journal: journal.into(), notify: false }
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
        reg::write(&self.key, &ProxySettings { enable: 1, server: Some(format!("127.0.0.1:{http_port}")), bypass: Some(bypass.into()), auto_config_url: None })?;
        if self.notify {
            reg::notify();
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn restore(&self) -> Result<bool> {
        let Ok(bytes) = std::fs::read(&self.journal) else { return Ok(false) };
        let before: ProxySettings = serde_json::from_slice(&bytes)?;
        reg::write(&self.key, &before)?;
        if self.notify {
            reg::notify();
        }
        std::fs::remove_file(&self.journal)?;
        Ok(true)
    }

    #[cfg(not(windows))]
    pub fn enable(&self, _http_port: u16) -> Result<()> {
        anyhow::bail!("system proxy is only implemented on Windows")
    }

    #[cfg(not(windows))]
    pub fn enable_with(&self, _http_port: u16, _bypass: &str) -> Result<()> {
        anyhow::bail!("system proxy is only implemented on Windows")
    }

    #[cfg(not(windows))]
    pub fn restore(&self) -> Result<bool> {
        Ok(false)
    }
}
