// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The TunRay VPN-mode service: a small LocalSystem service that runs Xray's TUN for the
//! unelevated engine. This library holds the pipe protocol, input checks and a client.

pub mod proto;

#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(windows))]
pub use elsewhere::{client, scm, secure};

#[cfg(windows)]
pub mod client;
#[cfg(windows)]
pub mod scm;
#[cfg(windows)]
pub mod secure;

pub const SERVICE_NAME: &str = "TunRaySvc";
pub const DISPLAY_NAME: &str = "TunRay VPN mode";
pub const PIPE_NAME: &str = r"\\.\pipe\tunray.svc";
