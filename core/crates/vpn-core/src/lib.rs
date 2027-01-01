// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// Parts for the Windows proxy and app icons have no use on the phone.
#![cfg_attr(target_os = "android", allow(dead_code))]

#[cfg(any(target_os = "android", test))]
pub mod android;
pub mod antifilter;
pub mod apps;
pub mod certpin;
pub mod cfscan;
pub mod chain;
pub mod connect;
pub mod country;
pub mod decoy;
pub mod dns_route;
pub mod dnscheck;
pub mod doh;
#[cfg_attr(target_os = "android", allow(dead_code))]
pub mod full_vpn;
pub mod journal;
pub mod login;
#[cfg(target_os = "macos")]
pub mod macproc;
pub mod model;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod netenv;
pub mod openvpn;
pub mod ovpn_hello;
pub mod parse;
pub mod paths;
pub mod race;
pub mod release;
pub mod routing;
pub mod secret;
pub mod share;
pub mod stun;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod sysproxy;
pub mod tester;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod unixnet;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod unixproxy;
pub mod v2rayn;
pub mod warp;
pub mod warp_scan;
pub mod xray;

pub use model::Profile;

/// The system's name, for messages. A macro, so constants can be built with it.
#[cfg(target_os = "linux")]
#[macro_export]
macro_rules! os_name {
    () => {
        "Linux"
    };
}
#[cfg(target_os = "macos")]
#[macro_export]
macro_rules! os_name {
    () => {
        "macOS"
    };
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[macro_export]
macro_rules! os_name {
    () => {
        "Windows"
    };
}
pub const OS: &str = os_name!();
/// What the proxy setting is called in messages.
pub const SYSTEM_PROXY: &str = if cfg!(windows) { "Windows proxy" } else { "system proxy" };
