// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The service on Linux and macOS, as the engine sees it: its socket, whether it's installed, and its folders.

/// Where the installer puts the service. Only root can change what's in it.
pub const INSTALL_DIR: &str = if cfg!(target_os = "macos") { "/Library/Application Support/TunRay" } else { "/usr/libexec/tunray" };
#[cfg(target_os = "linux")]
const UNIT: &str = "tunray-svc.socket";

pub mod scm {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SvcState {
        NotInstalled,
        Stopped { exit_code: u32 },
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

    /// The system holds the socket open and starts the service when the engine connects, so "running" means ready.
    pub fn query() -> SvcState {
        if !std::path::Path::new(super::INSTALL_DIR).join("tunray-svc").exists() {
            return SvcState::NotInstalled;
        }
        #[cfg(target_os = "linux")]
        if std::process::Command::new("systemctl").args(["is-failed", "--quiet", super::UNIT]).status().is_ok_and(|s| s.success()) {
            return SvcState::Stopped { exit_code: 1 };
        }
        if std::path::Path::new(crate::PIPE_NAME).exists() { SvcState::Running } else { SvcState::Stopped { exit_code: 0 } }
    }

    /// Nothing the service changes outlives a restart here, so it has nothing to put back at boot.
    pub fn set_boot_start(_on: bool) -> anyhow::Result<()> {
        Ok(())
    }

    /// Only root may start the socket, and it's there from boot. Nothing to do for the engine.
    pub fn start() -> anyhow::Result<()> {
        match query() {
            SvcState::Running => Ok(()),
            s => anyhow::bail!("the TunRay service is {s}"),
        }
    }
}

pub mod secure {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use anyhow::{Context, Result, ensure};

    /// Whether this copy came from a package, next to the service, not a portable one.
    pub fn in_program_files(path: &Path) -> bool {
        path.starts_with(super::INSTALL_DIR) || path.starts_with("/usr/bin")
    }

    /// Root's, and nobody else can write to it.
    pub fn root_only(path: &Path) -> Result<()> {
        let m = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
        ensure!(m.uid() == 0 && m.mode() & 0o022 == 0, "{} can be changed by other users, so it wasn't trusted", path.display());
        Ok(())
    }

    /// The service's folder, which only root can read: it holds the running config, with the server's keys.
    pub fn prepare_data_dir() -> Result<PathBuf> {
        let dir = PathBuf::from(if cfg!(target_os = "macos") { "/var/db/tunray" } else { "/var/lib/tunray" });
        if !dir.exists() {
            std::fs::DirBuilder::new().mode(0o700).create(&dir).with_context(|| format!("making {}", dir.display()))?;
        }
        ensure!(std::fs::symlink_metadata(&dir)?.is_dir(), "{} isn't a folder", dir.display());
        root_only(&dir)?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        Ok(dir)
    }
}
