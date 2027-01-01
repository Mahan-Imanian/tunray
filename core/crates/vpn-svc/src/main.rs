// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
mod devnode;
#[cfg(target_os = "macos")]
#[path = "pf.rs"]
mod firewall;
#[cfg(target_os = "linux")]
#[path = "nft.rs"]
mod firewall;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod hostnet;
#[cfg(windows)]
mod install;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod killswitch;
mod lookup;
#[cfg(target_os = "macos")]
mod macinstall;
mod netreset;
mod ovpn;
mod readiness;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod server;
#[cfg(windows)]
mod service;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod takeover;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unixsvc;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod vpn;
// The real firewall. Test builds leave it out, so no test can ever block this PC's traffic.
#[cfg(all(windows, not(test)))]
mod wfp;

#[cfg(any(target_os = "linux", target_os = "macos"))]
const USAGE: &str = "tunray-svc: the TunRay VPN-mode service

  tunray-svc            serve the engine (as root, started by the system)
  tunray-svc stay       the same, without stopping when the app is gone
  tunray-svc clean-up   remove the firewall rules a killed service left (as root)
  tunray-svc install    macOS: copy the service out of the app and start it (as root)
  tunray-svc uninstall  macOS: remove it again (as root)";

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
const USAGE: &str = "tunray-svc: the TunRay VPN-mode service

  vpn-svc install       install and start the service (administrator, from Program Files)
  vpn-svc uninstall     stop and remove the service and its data folder (administrator)
  vpn-svc run-console   serve the pipe in this window, for debugging (Ctrl+C to stop)

Run with no arguments, it expects to be started by the service manager.";

/// Xray reads XRAY_* variables (asset and config locations), so none may reach it from outside.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn drop_xray_variables() {
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("XRAY") {
            // Safety: no other threads exist yet.
            unsafe { std::env::remove_var(&k) };
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn main() -> anyhow::Result<()> {
    drop_xray_variables();
    match std::env::args().nth(1).as_deref() {
        None => unixsvc::run(true),
        Some("stay") => unixsvc::run(false),
        Some("clean-up") => unixsvc::clean_up(),
        #[cfg(target_os = "macos")]
        Some("install") => macinstall::install(),
        #[cfg(target_os = "macos")]
        Some("uninstall") => macinstall::uninstall(),
        Some(_) => {
            println!("{USAGE}");
            Ok(())
        }
    }
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    drop_xray_variables();
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("install") => install::install(),
        Some("uninstall") => install::uninstall(),
        Some("run-console") => service::run_console(),
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => anyhow::bail!("unknown command `{other}`\n\n{USAGE}"),
        None => service::run_dispatcher(USAGE),
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn main() {
    eprintln!("{USAGE}\n\nThis system has no TunRay service.");
}
