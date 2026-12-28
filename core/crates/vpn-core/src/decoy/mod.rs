// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! A decoy hello for networks that block servers by the name in the TLS hello. The network first sees a hello for a
//! site it allows, sent with a TTL that ends on the way, and lets the connection through. The server never gets that
//! one. It reports the bytes as missing, and the system sends them again, by then with the real hello in them.
//! macOS keeps a copy of its own to send again, so it has no decoys.
//!
//! The method is patterniha's and parsa222's (Decoy222 in PattN). This is TunRay's own implementation of it, beside an
//! unchanged Xray: Xray connects through a loopback relay in the engine or the service, which does the hello.

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
mod relay;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "linux.rs"]
mod sys;
#[cfg(windows)]
#[path = "win.rs"]
mod sys;
pub mod tls;

use std::sync::OnceLock;

use crate::Profile;

/// The site a decoy names. Networks in Iran let it through on Cloudflare's addresses (December 2026).
pub const NAME: &str = "chatgpt.com";

/// The mark on a server that is dialled with a decoy: a copy the engine made, or a saved WARP server set to it.
const KEY: &str = "tunray.decoy";

pub fn mark(p: &Profile) -> Profile {
    let mut p = p.clone();
    p.extra.insert(KEY.into(), "1".into());
    p
}

pub fn unmark(p: &mut Profile) {
    p.extra.remove(KEY);
}

pub fn marked(p: &Profile) -> bool {
    p.extra.contains_key(KEY)
}

/// Whether this PC dials a decoy to reach `p`, itself or its entry server.
pub fn needed(p: &Profile) -> bool {
    marked(&crate::chain::dialled(p))
}

/// The marked copy dialled by address, for VPN mode, where the relay can't look a name up.
pub fn pin(p: &Profile, ip: std::net::IpAddr) -> Profile {
    let mut plain = p.clone();
    unmark(&mut plain);
    mark(&crate::xray::config::pin_address(&plain, ip))
}

/// Tells the relay to pick the real adapter itself, for VPN mode, where the default way out is the tunnel.
pub const REAL_ADAPTER: &str = "*real";

/// The relay of this process.
#[derive(Debug, Clone, PartialEq)]
pub struct Relay {
    pub port: u16,
    pub pass: String,
}

static RELAY: OnceLock<Relay> = OnceLock::new();

/// Opens the relay. Without it no server is dialled with a decoy. Call it inside the runtime that lives as long as the
/// process.
pub fn start() {
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    if RELAY.get().is_none() && relay::supported() {
        match relay::listen() {
            Ok(r) => drop(RELAY.set(r)),
            Err(e) => tracing::warn!("the decoy relay could not start: {e:#}"),
        }
    }
}

pub fn relay() -> Option<&'static Relay> {
    RELAY.get()
}
