// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The TunRay VPN-mode service: a small LocalSystem service that runs Xray's TUN for the
//! unelevated engine. This library holds the pipe protocol, input checks and a client.

pub mod proto;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod elsewhere;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use elsewhere::{client, scm, secure};

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod unix;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use unix::{scm, secure};

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub mod client;
#[cfg(windows)]
pub mod scm;
#[cfg(windows)]
pub mod secure;

pub const SERVICE_NAME: &str = "TunRaySvc";
pub const DISPLAY_NAME: &str = "TunRay VPN mode";
/// The service's pipe, or its socket on Linux and macOS.
pub const PIPE_NAME: &str = if cfg!(windows) {
    r"\\.\pipe\tunray.svc"
} else if cfg!(target_os = "macos") {
    "/var/run/tunray.svc.sock"
} else {
    "/run/tunray/svc.sock"
};
