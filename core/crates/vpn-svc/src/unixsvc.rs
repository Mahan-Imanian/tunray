// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Runs the service under systemd or launchd. Both hold its socket open and start it when the engine connects.

use std::os::fd::FromRawFd;

use anyhow::{Context, Result, bail};
use tokio_util::sync::CancellationToken;

use crate::vpn::Controller;

fn log() {
    tracing_subscriber::fmt().with_env_filter("info").with_ansi(false).with_target(false).with_writer(std::io::stderr).init();
}

pub fn run(idle_exit: bool) -> Result<()> {
    log();
    anyhow::ensure!(vpn_core::netenv::is_elevated(), "the TunRay service runs as root");
    vpn_core::netenv::allow_many_files();
    let listener = inherited()?;
    let data = vpn_svc::secure::prepare_data_dir();
    // Whatever an earlier run that crashed left.
    clean_up()?;
    if let Err(e) = &data {
        tracing::error!("{e:#}");
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    rt.block_on(async {
        vpn_core::decoy::start();
        let listener = match listener {
            Some(l) => tokio::net::UnixListener::from_std(l)?,
            None => bind()?,
        };
        let cancel = CancellationToken::new();
        let c = cancel.clone();
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::spawn(async move {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            c.cancel();
        });
        let ctrl = Controller::new(data);
        let r = crate::server::run(ctrl.clone(), cancel, idle_exit, listener).await;
        ctrl.shutdown().await;
        crate::firewall::clean_up();
        r
    })
}

/// Puts back what a service that was killed left: its firewall rules and, on macOS, its Xray and its resolver.
pub fn clean_up() -> Result<()> {
    #[cfg(target_os = "macos")]
    vpn_core::macproc::end_orphans(std::path::Path::new("/var/db/tunray"));
    crate::firewall::clean_up();
    crate::hostnet::unset_dns(vpn_core::netenv::OWN_ADAPTER);
    Ok(())
}

/// A socket of its own, for running without systemd or launchd.
fn bind() -> Result<tokio::net::UnixListener> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::path::Path::new(vpn_svc::PIPE_NAME);
    if std::os::unix::net::UnixStream::connect(path).is_ok() {
        bail!("{} is already in use; is the service already running?", path.display());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_file(path);
    let l = tokio::net::UnixListener::bind(path).with_context(|| format!("opening {}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o666))?;
    Ok(l)
}

/// The socket systemd opened, as descriptor 3.
#[cfg(target_os = "linux")]
fn inherited() -> Result<Option<std::os::unix::net::UnixListener>> {
    let var = |n: &str| std::env::var(n).ok().and_then(|v| v.parse::<u32>().ok());
    if var("LISTEN_PID") != Some(std::process::id()) || var("LISTEN_FDS") != Some(1) {
        return Ok(None);
    }
    // SAFETY: systemd gave this process descriptor 3 as a listening socket, and nothing else here uses it.
    let l = unsafe {
        libc::fcntl(3, libc::F_SETFD, libc::FD_CLOEXEC);
        std::os::unix::net::UnixListener::from_raw_fd(3)
    };
    l.set_nonblocking(true)?;
    Ok(Some(l))
}

/// The socket named in the launch daemon's property list.
#[cfg(target_os = "macos")]
fn inherited() -> Result<Option<std::os::unix::net::UnixListener>> {
    unsafe extern "C" {
        fn launch_activate_socket(name: *const libc::c_char, fds: *mut *mut libc::c_int, count: *mut usize) -> libc::c_int;
    }
    let (mut fds, mut count) = (std::ptr::null_mut(), 0usize);
    // SAFETY: launchd fills the array, which is read and freed once. Each descriptor is this process's own.
    unsafe {
        if launch_activate_socket(c"service".as_ptr(), &mut fds, &mut count) != 0 || count == 0 {
            return Ok(None);
        }
        let fd = *fds;
        libc::free(fds.cast());
        let l = std::os::unix::net::UnixListener::from_raw_fd(fd);
        l.set_nonblocking(true)?;
        Ok(Some(l))
    }
}

/// The program file this process started from. A package update puts another one in its place.
pub struct OwnFile(Option<(std::path::PathBuf, u64)>);

impl OwnFile {
    pub fn now() -> Self {
        Self(std::env::current_exe().ok().and_then(|p| inode(&p).map(|i| (p, i))))
    }

    pub fn replaced(&self) -> bool {
        // Halfway through an update there may be no file at all.
        self.0.as_ref().is_some_and(|(path, was)| inode(path).is_some_and(|i| i != *was))
    }
}

fn inode(path: &std::path::Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| m.ino())
}

/// Root, or the person using the computer now. Other accounts can't turn its VPN on or off.
pub fn may_connect(uid: u32) -> bool {
    uid == 0 || present(uid)
}

/// systemd-logind's own records of who is signed in. Someone signed in from afar counts only while nobody is at the
/// computer itself.
#[cfg(target_os = "linux")]
fn present(uid: u32) -> bool {
    let record = |uid: &str| std::fs::read_to_string(format!("/run/systemd/users/{uid}")).unwrap_or_default();
    let mine = record(&uid.to_string());
    is_active(&mine) && (at_seat(&mine) || !others(uid).iter().any(|u| at_seat(&record(u))))
}

/// Everyone else's accounts, also from a domain. The sign-in screen sits at the seat too and is no person: its account
/// is a system one, or one of those systemd makes up from 60578 on.
#[cfg(target_os = "linux")]
fn others(uid: u32) -> Vec<String> {
    let names = std::fs::read_dir("/run/systemd/users").into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
    names.filter(|n| n.parse::<u32>().is_ok_and(|u| u != uid && ((1000..60578).contains(&u) || u > 65535))).collect()
}

#[cfg(target_os = "linux")]
fn is_active(record: &str) -> bool {
    record.lines().any(|l| l == "STATE=active")
}

#[cfg(target_os = "linux")]
fn at_seat(record: &str) -> bool {
    record.lines().any(|l| l.strip_prefix("ACTIVE_SEATS=").is_some_and(|s| !s.trim().is_empty()))
}

#[cfg(target_os = "macos")]
fn present(uid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/dev/console").is_ok_and(|m| m.uid() == uid)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_noticed() {
        let file = std::env::temp_dir().join(format!("tunray-own-{}", std::process::id()));
        std::fs::write(&file, "old").unwrap();
        let own = OwnFile(inode(&file).map(|i| (file.clone(), i)));
        assert!(!own.replaced());
        let new = file.with_extension("new");
        std::fs::write(&new, "new").unwrap();
        std::fs::rename(&new, &file).unwrap();
        assert!(own.replaced());
        std::fs::remove_file(&file).unwrap();
        assert!(!own.replaced());
    }

    #[test]
    fn only_a_user_at_the_computer_counts_as_present() {
        assert!(is_active("NAME=a\nSTATE=active\n"));
        assert!(!is_active("NAME=a\nSTATE=lingering\n") && !is_active("NAME=a\nSTATE=online\n"));
        assert!(at_seat("STATE=active\nACTIVE_SEATS=seat0\n") && !at_seat("STATE=active\nSEATS=seat0\nACTIVE_SEATS=\n"));
        assert!(may_connect(0) && !may_connect(4_000_000));
    }
}
