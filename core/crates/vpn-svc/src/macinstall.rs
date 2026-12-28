// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Sets the service up on macOS, where an app is only dragged into place. The app runs this once from inside its own
//! bundle, as root, after the person agreed to the system's password prompt.

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use vpn_svc::unix::INSTALL_DIR;

const LABEL: &str = "app.tunray.svc";
const PLIST: &str = "/Library/LaunchDaemons/app.tunray.svc.plist";
const GROUP: &str = "_tunray";

fn plist() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key><array><string>{INSTALL_DIR}/tunray-svc</string></array>
  <key>GroupName</key><string>{GROUP}</string>
  <key>Umask</key><integer>63</integer>
  <key>KeepAlive</key><dict><key>Crashed</key><true/></dict>
  <key>ExitTimeOut</key><integer>10</integer>
  <key>Sockets</key>
  <dict>
    <key>service</key>
    <dict>
      <key>SockPathName</key><string>{}</string>
      <key>SockPathMode</key><integer>438</integer>
    </dict>
  </dict>
</dict>
</plist>
"#,
        vpn_svc::PIPE_NAME
    )
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(program).args(args).output().with_context(|| format!("running {program}"))?;
    ensure!(out.status.success(), "{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    Ok(())
}

/// Copies a folder's plain files as root's own, which nobody else can change.
fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::DirBuilder::new().mode(0o755).create(to).with_context(|| format!("making {}", to.display()))?;
    for e in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let e = e?;
        let (kind, dest) = (e.file_type()?, to.join(e.file_name()));
        if kind.is_dir() {
            copy(&e.path(), &dest)?;
        } else if kind.is_file() {
            // A copy made of plain bytes drops the quarantine mark a downloaded app carries.
            std::fs::write(&dest, std::fs::read(e.path())?).with_context(|| format!("writing {}", dest.display()))?;
            let program = e.metadata()?.permissions().mode() & 0o100 != 0;
            std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(if program { 0o755 } else { 0o644 }))?;
        } else {
            bail!("{} isn't a plain file", e.path().display());
        }
    }
    Ok(())
}

fn stop() {
    let name = format!("system/{LABEL}");
    // Fails when it isn't loaded, which is fine. It can also return before the old service has ended.
    let _ = Command::new("/bin/launchctl").args(["bootout", &name]).output();
    for _ in 0..60 {
        if !Command::new("/bin/launchctl").args(["print", &name]).output().is_ok_and(|o| o.status.success()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn start() -> Result<()> {
    let mut tries = 0;
    loop {
        match run("/bin/launchctl", &["bootstrap", "system", PLIST]) {
            Err(_) if tries < 10 => tries += 1,
            r => return r,
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub fn install() -> Result<()> {
    ensure!(vpn_core::netenv::is_elevated(), "run this as root");
    let from = std::env::current_exe()?.canonicalize()?.parent().map(PathBuf::from).context("no folder")?;
    let to = Path::new(INSTALL_DIR);
    ensure!(from != to, "run this from the TunRay app, not from the installed service");
    // SAFETY: sets this process's own mask, before any other thread.
    unsafe { libc::umask(0o022) };
    if Command::new("/usr/bin/dscl").args([".", "-read", &format!("/Groups/{GROUP}")]).output().is_ok_and(|o| !o.status.success()) {
        run("/usr/sbin/dseditgroup", &["-o", "create", "-r", "TunRay", GROUP])?;
    }
    stop();
    let _ = crate::unixsvc::clean_up();
    if to.exists() {
        std::fs::remove_dir_all(to).with_context(|| format!("replacing {}", to.display()))?;
    }
    // The app takes a copy that is there for a finished one, so a setup that failed leaves none.
    set_up(&from, to).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(to);
        let _ = std::fs::remove_file(PLIST);
    })
}

fn set_up(from: &Path, to: &Path) -> Result<()> {
    copy(from, to)?;
    // The kill switch lets TunRay's own programs out by this group, so the engine joins it too.
    let engine = to.join("tunrayd");
    run("/usr/bin/chgrp", &[GROUP, &engine.to_string_lossy()])?;
    std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o2755))?;
    std::fs::write(PLIST, plist())?;
    start()
}

pub fn uninstall() -> Result<()> {
    ensure!(vpn_core::netenv::is_elevated(), "run this as root");
    stop();
    let _ = crate::unixsvc::clean_up();
    for p in [INSTALL_DIR, "/var/db/tunray"] {
        match std::fs::remove_dir_all(p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => bail!("removing {p}: {e}"),
            _ => {}
        }
    }
    let _ = std::fs::remove_file(PLIST);
    let _ = std::fs::remove_file(vpn_svc::PIPE_NAME);
    let _ = Command::new("/usr/sbin/dseditgroup").args(["-o", "delete", GROUP]).output();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_daemon_listens_where_the_engine_looks() {
        let p = plist();
        assert!(p.contains("<string>/var/run/tunray.svc.sock</string>") && p.contains("<string>/Library/Application Support/TunRay/tunray-svc</string>"));
    }

    #[test]
    fn links_are_not_followed() {
        let dir = std::env::temp_dir().join(format!("tunray-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("from/cores")).unwrap();
        std::fs::write(dir.join("from/cores/xray"), "x").unwrap();
        copy(&dir.join("from"), &dir.join("a")).unwrap();
        assert_eq!(std::fs::read(dir.join("a/cores/xray")).unwrap(), b"x");
        std::os::unix::fs::symlink("/etc/master.passwd", dir.join("from/tunrayd")).unwrap();
        assert!(copy(&dir.join("from"), &dir.join("b")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
