// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! A decoy hello for networks that block servers by the name in the TLS hello. The network first sees a hello for a
//! site it allows, sent with a TTL that ends on the way, and lets the connection through. The server never gets that
//! one. It reports the bytes as missing, and the system sends them again, by then with the real hello in them.
//! macOS sends from a copy of its own, so there the service sends the decoy as a packet beside the connection.
//!
//! The method is patterniha's and parsa222's (Decoy222 in PattN). This is TunRay's own implementation of it, beside an
//! unchanged Xray: Xray connects through a loopback relay in the engine or the service, which does the hello.

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
mod relay;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "linux.rs"]
mod sys;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod sys;
#[cfg(windows)]
#[path = "win.rs"]
mod sys;
pub mod tls;
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
mod unix;

use std::sync::{PoisonError, RwLock};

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

/// A relay to dial through: this process's own or, for the engine on macOS, the service's.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Relay {
    pub port: u16,
    pub pass: String,
}

/// Whether a decoy can reach `p` though its own address doesn't answer: Cloudflare takes it at another address, and a
/// made-up private address is looked up again elsewhere.
pub async fn goes_past(p: &Profile) -> bool {
    use crate::antifilter::{Shaping, Step};
    if !Step::ladder(p, &Shaping::default()).contains(&Step::Decoy) {
        return false;
    }
    #[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
    return relay::goes_past(&p.address, p.port).await;
    #[cfg(not(any(windows, target_os = "linux", target_os = "android", target_os = "macos")))]
    false
}

static RELAY: RwLock<Option<Relay>> = RwLock::new(None);

/// Opens the relay. Without it no server is dialled with a decoy. Call it inside the runtime that lives as long as the
/// process. On macOS only root can send a decoy, so nothing opens in the engine.
pub fn start() {
    #[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
    if relay().is_none() && relay::supported() {
        match relay::listen() {
            Ok(r) => drop(RELAY.write().unwrap_or_else(PoisonError::into_inner).get_or_insert(r)),
            Err(e) => tracing::warn!("the decoy relay could not start: {e:#}"),
        }
    }
}

pub fn set_relay(relay: Option<Relay>) {
    *RELAY.write().unwrap_or_else(PoisonError::into_inner) = relay;
}

pub fn relay() -> Option<Relay> {
    RELAY.read().unwrap_or_else(PoisonError::into_inner).clone()
}
