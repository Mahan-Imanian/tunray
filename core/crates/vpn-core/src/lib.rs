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
pub mod dnscheck;
pub mod doh;
pub mod journal;
pub mod model;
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
pub mod sysproxy;
pub mod tester;
pub mod v2rayn;
pub mod warp;
pub mod warp_scan;
pub mod xray;

pub use model::Profile;
