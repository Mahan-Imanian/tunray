// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// Xray's own Windows builds. `scripts/fetch-cores.ps1` downloads them and checks these hashes.
#[cfg(all(windows, target_arch = "x86_64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "c23874c287c218c3371bb115a9e95d30fa722725899b7e1e11b3fcf3006b9a40")];
#[cfg(all(windows, target_arch = "x86"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "dd622c131b82a399b55e5b8d5ae380988f27d7fb2b6d02233932ad1ef3c7efc3")];
#[cfg(all(windows, target_arch = "aarch64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "9b4680ad58d345b2b7a00455d5200614242f6262e704bfca96563c81894b2784")];
/// Xray's own Linux and macOS builds. `scripts/fetch-cores.sh` downloads them and checks these hashes.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "ef3092f3fd22a027102a4bada7119a5e4741f8eccc3f182be44d30490cb8d956")];
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "baa3c10832fd2c53b7a0c113c7130c3db373b7b1b9804bef9f82159cd9e76673")];
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "7de14feb0675e20e43f4179b923ea935e43f127b7115e18d49fed54ec7a79fb4")];
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "6637be75bad1a35e17b2c389e04d18044861545edc9b45c6118f329b8f8b3643")];
#[cfg(target_os = "ios")]
pub const PINNED: &[(&str, &str)] = &[("26.11.9", "")];
/// Xray's own Android builds for the 64-bit phones. It publishes none for 32-bit ones, so those two are built from the
/// same release with `scripts/build-xray-android.sh`.
#[cfg(all(target_os = "android", target_arch = "aarch64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "34a8d46bbd59954026463c01331767bdff1a1f99f8fb94de62ffc767b342e85a")];
#[cfg(all(target_os = "android", target_arch = "x86_64"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "6d054d94d3e2a5c9f723deedac2db4f7cdf3985e2544255408f1c2fc98788089")];
#[cfg(all(target_os = "android", target_arch = "arm"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "f1c7280c18832864fbfd2f5f759deec6c3e86fb07ef2f93c5c92300899bbe71c")];
#[cfg(all(target_os = "android", target_arch = "x86"))]
pub const PINNED: &[(&str, &str)] = &[("26.12.31", "273a0a79be4725ab2d5f7a6b929f8e3fce4798a5118c416352f75c37e884ab3b")];

/// Wintun 0.14.1, signed by WireGuard LLC. Xray loads it from its own folder for VPN mode.
pub const WINTUN_SHA256: &str = if cfg!(target_arch = "x86") {
    "d694fa46ab4cfebcb2632d094c7aa97278eef2f8052438621766d863ae98a931"
} else if cfg!(target_arch = "aarch64") {
    "f7ba89005544be9d85231a9e0d5f23b2d15b3311667e2dad0debd344918a3f80"
} else {
    "e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce"
};

/// Xray's file name. The macOS app holds one for each kind of Mac, since joining them would change their hashes.
pub const XRAY_FILE: &str = if cfg!(windows) {
    "xray.exe"
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "xray-arm64"
} else if cfg!(target_os = "macos") {
    "xray-x86_64"
} else {
    "xray"
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoreState {
    pub active: String,
    pub previous: Option<String>,
}

pub struct CoreStore {
    root: PathBuf,
}

/// Read in pieces, since Xray is over 30 MB. ring uses the processor's own SHA instructions, on phones too.
pub fn sha256_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
    let mut piece = vec![0; 256 * 1024];
    loop {
        match file.read(&mut piece) {
            Ok(0) => return Ok(hex::encode(sum.finish())),
            Ok(n) => sum.update(&piece[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }
}

type HashCache = std::collections::HashMap<PathBuf, (std::time::SystemTime, u64, String)>;
static HASH_CACHE: std::sync::Mutex<Option<HashCache>> = std::sync::Mutex::new(None);

pub fn sha256_cached(path: &Path) -> Result<String> {
    let meta = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    let key = (meta.modified()?, meta.len());
    if let Some((m, l, h)) = HASH_CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|c| c.get(path).cloned()))
        && (m, l) == key
    {
        return Ok(h);
    }
    let h = sha256_file(path)?;
    if let Ok(mut c) = HASH_CACHE.lock() {
        c.get_or_insert_with(Default::default).insert(path.to_path_buf(), (key.0, key.1, h.clone()));
    }
    Ok(h)
}

impl CoreStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn binary(&self, version: &str) -> PathBuf {
        // Android only runs programs from the folder it unpacked the app's libraries to.
        if cfg!(target_os = "android") {
            return self.root.join("libxray.so");
        }
        self.root.join(version).join(XRAY_FILE)
    }

    fn state_path(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn state(&self) -> Result<CoreState> {
        match std::fs::read(self.state_path()) {
            Ok(b) => Ok(serde_json::from_slice(&b)?),
            Err(_) => {
                let v = PINNED.first().map(|p| p.0).unwrap_or_default().to_string();
                Ok(CoreState { active: v, previous: None })
            }
        }
    }

    fn save(&self, s: &CoreState) -> Result<()> {
        let tmp = self.state_path().with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
        std::fs::rename(tmp, self.state_path())?;
        Ok(())
    }

    pub fn expected_hash(&self, version: &str) -> Option<String> {
        if let Some((_, h)) = PINNED.iter().find(|(v, _)| *v == version) {
            return Some(h.to_string());
        }
        std::fs::read_to_string(self.root.join(version).join("sha256")).ok().map(|s| s.trim().to_string())
    }

    pub fn verify(&self, version: &str) -> Result<PathBuf> {
        let bin = self.binary(version);
        let expected = self.expected_hash(version).with_context(|| format!("no pinned hash for Xray {version}"))?;
        let actual = sha256_cached(&bin)?;
        if actual != expected {
            bail!("Xray {version} failed its integrity check (expected {expected}, got {actual})");
        }
        Ok(bin)
    }

    pub fn verify_wintun(&self, version: &str) -> Result<PathBuf> {
        let dll = self.root.join(version).join("wintun.dll");
        let actual = sha256_cached(&dll).context("wintun.dll is missing, so VPN mode cannot start")?;
        if actual != WINTUN_SHA256 {
            bail!("wintun.dll failed its integrity check");
        }
        Ok(dll)
    }

    pub fn active_binary(&self) -> Result<(String, PathBuf)> {
        let s = self.state()?;
        let bin = self.verify(&s.active)?;
        Ok((s.active, bin))
    }

    pub fn stage(&self, version: &str, binary: &Path, sha256: &str) -> Result<()> {
        let actual = sha256_file(binary)?;
        if actual != sha256 {
            bail!("candidate core does not match its published hash");
        }
        let dir = self.root.join(version);
        std::fs::create_dir_all(&dir)?;
        std::fs::copy(binary, self.binary(version))?;
        std::fs::write(dir.join("sha256"), sha256)?;
        Ok(())
    }

    pub async fn activate<F, Fut>(&self, version: &str, health_check: F) -> Result<CoreState>
    where
        F: FnOnce(PathBuf) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let before = self.state()?;
        let bin = self.verify(version)?;
        match health_check(bin).await {
            Ok(()) => {
                let next = CoreState { active: version.to_string(), previous: Some(before.active.clone()) };
                self.save(&next)?;
                Ok(next)
            }
            Err(e) => {
                tracing::warn!("core {version} failed its health check, keeping {}: {e:#}", before.active);
                self.save(&before)?;
                bail!("Xray {version} failed its health check, so {} stays active: {e:#}", before.active)
            }
        }
    }
}

pub async fn version_of(bin: &Path) -> Result<String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.arg("version");
    super::process::hide_window(&mut cmd);
    let out = tokio::time::timeout(std::time::Duration::from_secs(10), cmd.output()).await.context("xray version timed out")??;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next().unwrap_or_default();
    let v = line.split_whitespace().nth(1).unwrap_or_default().to_string();
    if !out.status.success() || v.is_empty() {
        bail!("xray did not report a version");
    }
    Ok(v)
}

/// The innermost cause from Xray's "Failed to start: a > b > cause" line, or the whole output.
pub fn rejection_reason(output: &str) -> String {
    match output.lines().find(|l| l.contains("Failed to start")) {
        Some(l) => l.rsplit(" > ").next().unwrap_or(l).trim_start_matches("infra/conf: ").trim().to_string(),
        None => output.trim().to_string(),
    }
}

/// Why Xray didn't start: its own refusal of the config when it gives one, otherwise the start error. A check that
/// times out or can't run, as on a busy PC just after waking, says nothing about the server.
pub async fn explain_start_failure(bin: &Path, config: &serde_json::Value, start: anyhow::Error) -> anyhow::Error {
    match config_check(bin, config).await {
        Err(c) if format!("{c}").starts_with("Xray rejected") => c,
        _ => start,
    }
}

pub async fn config_check(bin: &Path, config: &serde_json::Value) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(["run", "-test", "-config", "stdin:"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    super::process::hide_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    stdin.write_all(&serde_json::to_vec(config)?).await?;
    drop(stdin);
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), child.wait_with_output()).await.context("config check timed out")??;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
        bail!("Xray rejected the config: {}", rejection_reason(&msg));
    }
    Ok(())
}
