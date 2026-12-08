// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
mod devnode;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod killswitch;
mod lookup;
mod netreset;
mod ovpn;
mod readiness;
#[cfg(windows)]
mod server;
#[cfg(windows)]
mod service;
#[cfg(windows)]
mod vpn;
// The real firewall. Test builds leave it out, so no test can ever block this PC's traffic.
#[cfg(all(windows, not(test)))]
mod wfp;

const USAGE: &str = "tunray-svc: the TunRay VPN-mode service

  vpn-svc install       install and start the service (administrator, from Program Files)
  vpn-svc uninstall     stop and remove the service and its data folder (administrator)
  vpn-svc run-console   serve the pipe in this window, for debugging (Ctrl+C to stop)

Run with no arguments, it expects to be started by the service manager.";

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    // Xray reads XRAY_* variables (asset and config locations), so none may reach it from outside.
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("XRAY") {
            // Safety: no other threads exist yet.
            unsafe { std::env::remove_var(&k) };
        }
    }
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

#[cfg(not(windows))]
fn main() {
    eprintln!("{USAGE}\n\nvpn-svc runs on Windows only.");
}
