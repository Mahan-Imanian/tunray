// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Decisions for keeping a connection alive without the user: what to try when the server stops
//! answering, and how to notice that the PC slept or the network changed.

use std::time::Duration;

use vpn_core::netenv::Adapter;

/// The same server first (after sleep or a network change a fresh connection usually fixes it), then servers that passed
/// their last test, fastest first.
pub fn fallback_order(current: &str, candidates: &[(String, Option<u32>)], max: usize) -> Vec<String> {
    let mut rest: Vec<&(String, Option<u32>)> = candidates.iter().filter(|(id, ms)| id != current && ms.is_some()).collect();
    rest.sort_by_key(|(_, ms)| ms.unwrap_or(u32::MAX));
    std::iter::once(current.to_string()).chain(rest.into_iter().map(|(id, _)| id.clone())).take(max).collect()
}

/// Changes when Wi-Fi switches, a cable is pulled, or an address renews. Link-local addresses and
/// adapters that are down are ignored, so an idle virtual adapter can't trigger a reconnect.
/// TunRay's own adapter is left out. VPN mode recreating it isn't a network change, and counting it would make every
/// reconnect trigger another.
pub fn network_signature(adapters: &[Adapter]) -> String {
    let mut parts: Vec<String> = adapters
        .iter()
        .filter(|a| a.up && a.if_type != 24 && a.name != vpn_core::netenv::OWN_ADAPTER)
        .flat_map(|a| a.ipv4.iter().filter(|(ip, _)| !ip.is_link_local()).map(move |(ip, p)| format!("{}={ip}/{p}", a.name)))
        .collect();
    parts.sort();
    parts.join(";")
}

/// A one-second tick that arrives much later than that means the machine was asleep.
pub fn slept(gap: Duration) -> bool {
    gap > Duration::from_secs(10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn adapter(name: &str, up: bool, ip: [u8; 4], if_type: u32) -> Adapter {
        Adapter { luid: 0, name: name.into(), description: String::new(), if_type, up, ipv4: vec![(Ipv4Addr::from(ip), 24)], dialup_vpn: false }
    }

    #[test]
    fn retries_the_same_server_then_the_fastest_working_ones() {
        let c = vec![("a".to_string(), Some(800)), ("b".to_string(), Some(300)), ("c".to_string(), None), ("d".to_string(), Some(500))];
        assert_eq!(fallback_order("a", &c, 4), vec!["a", "b", "d"]);
        assert_eq!(fallback_order("a", &c, 2), vec!["a", "b"]);
        assert_eq!(fallback_order("x", &[], 4), vec!["x"], "with nothing tested, only the reconnect is tried");
    }

    #[test]
    fn network_signature_ignores_noise_but_sees_real_changes() {
        let home = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter("Ethernet", false, [10, 0, 0, 2], 6), adapter("Loopback", true, [127, 0, 0, 1], 24)];
        let same_with_link_local = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter("Spare", true, [169, 254, 3, 4], 53)];
        assert_eq!(network_signature(&home), network_signature(&same_with_link_local));
        let cafe = vec![adapter("Wi-Fi", true, [10, 4, 0, 77], 71)];
        assert_ne!(network_signature(&home), network_signature(&cafe));
    }

    #[test]
    fn network_signature_ignores_tunrays_own_adapter() {
        let home = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71)];
        let with_tunnel = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter(vpn_core::netenv::OWN_ADAPTER, true, [172, 19, 0, 1], 53)];
        assert_eq!(network_signature(&home), network_signature(&with_tunnel));
    }

    #[test]
    fn a_long_gap_between_ticks_means_sleep() {
        assert!(!slept(Duration::from_millis(1200)));
        assert!(slept(Duration::from_secs(45)));
    }
}
