// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What the Android app tells the engine: the VPN interface it opened and the network the phone is on. Android keeps
//! both from native code, so the app passes them in.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde::Deserialize;

use crate::netenv::{Adapter, NetworkId, key_of};

/// The interface VpnService opened. The app owns the descriptor and keeps it open for as long as the VPN is on, so
/// traffic has nowhere else to go while Xray restarts or moves to another server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TunFd {
    pub fd: i32,
    pub mtu: u16,
    pub ipv6: bool,
}

static TUN: Mutex<Option<TunFd>> = Mutex::new(None);

pub fn set_tun(tun: Option<TunFd>) {
    *TUN.lock().unwrap_or_else(|e| e.into_inner()) = tun;
}

pub fn tun() -> Option<TunFd> {
    *TUN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The default network, from ConnectivityManager. The VPN itself is never reported here.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Network {
    /// Android's number for this network. Joining the same Wi-Fi again gives a new one.
    pub handle: i64,
    /// Such as "wlan0". Empty without a network.
    pub interface: String,
    /// "wifi", "cellular", "ethernet" or "other".
    pub transport: String,
    pub ipv4: Vec<(Ipv4Addr, u8)>,
    /// Empty as well when the app didn't say.
    pub ipv6: Vec<(Ipv6Addr, u8)>,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Vec<String>,
    /// The mobile operator's numeric code on a cellular network.
    pub operator: String,
    pub metered: bool,
}

static NETWORK: Mutex<Option<Network>> = Mutex::new(None);

/// False when nothing changed.
pub fn set_network(next: Option<Network>) -> bool {
    let next = next.filter(|n| !n.interface.is_empty());
    let mut now = NETWORK.lock().unwrap_or_else(|e| e.into_inner());
    let changed = *now != next;
    *now = next;
    changed
}

fn network() -> Option<Network> {
    NETWORK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Changes with every network the phone moves to, also between two that hand out the same address, or only IPv6.
pub fn signature() -> String {
    network().map(|n| signature_of(&n)).unwrap_or_default()
}

/// The network parts of its IPv6 addresses. A phone gives itself new addresses in the same one all day.
fn prefixes(n: &Network) -> Vec<String> {
    let mut all: Vec<String> = n
        .ipv6
        .iter()
        .filter(|(ip, _)| !ip.is_unicast_link_local())
        .map(|(ip, bits)| {
            let bits = (*bits).min(64);
            let mask = u128::MAX.checked_shl(128 - u32::from(bits)).unwrap_or(0);
            format!("{}/{bits}", Ipv6Addr::from(u128::from(*ip) & mask))
        })
        .collect();
    all.sort();
    all.dedup();
    all
}

fn signature_of(n: &Network) -> String {
    let mut ips: Vec<String> = n.ipv4.iter().filter(|(ip, _)| !ip.is_link_local()).map(|(ip, bits)| format!("{ip}/{bits}")).collect();
    ips.sort();
    ips.extend(prefixes(n));
    format!("{} {} {}", n.handle, n.interface, ips.join(","))
}

pub fn adapters() -> Vec<Adapter> {
    network()
        .map(|n| Adapter {
            luid: 0,
            name: n.interface,
            description: n.transport.clone(),
            if_type: if n.transport == "wifi" { 71 } else { 6 },
            up: true,
            ipv4: n.ipv4,
            ipv6: n.ipv6.into_iter().map(|a| a.0).collect(),
            dialup_vpn: false,
        })
        .into_iter()
        .collect()
}

pub fn metered() -> bool {
    network().is_some_and(|n| n.metered)
}

/// Android hides the router's hardware address and, without the location permission, the Wi-Fi name. A Wi-Fi network
/// is known by its router's address, subnet and DNS servers instead, and a mobile one by its operator.
pub fn network_id(salt: &[u8]) -> Option<NetworkId> {
    id_of(&network()?, salt)
}

fn id_of(n: &Network, salt: &[u8]) -> Option<NetworkId> {
    let raw = if n.transport == "cellular" {
        if n.operator.is_empty() {
            return None;
        }
        format!("cellular {}", n.operator)
    } else {
        // With IPv6 alone there is no such address for the router, so the network's own prefix stands for it.
        let place = match n.gateway {
            Some(gateway) => format!("{gateway}/{}", n.ipv4.first().map(|a| a.1).unwrap_or_default()),
            None => prefixes(n).first()?.clone(),
        };
        let mut dns = n.dns.clone();
        dns.sort();
        format!("{} {place} {}", n.transport, dns.join(","))
    };
    Some(NetworkId { network: Some(key_of(salt, "network", raw.as_bytes())), router: None })
}

static EXPORTS: OnceLock<PathBuf> = OnceLock::new();

/// Where reports and backups are written, for the app to share from.
pub fn set_exports(dir: PathBuf) {
    let _ = EXPORTS.set(dir);
}

pub fn exports() -> PathBuf {
    EXPORTS.get().cloned().unwrap_or_else(std::env::temp_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wifi() -> Network {
        Network {
            interface: "wlan0".into(),
            transport: "wifi".into(),
            ipv4: vec![(Ipv4Addr::new(192, 168, 1, 23), 24)],
            gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
            dns: vec!["192.168.1.1".into(), "8.8.8.8".into()],
            ..Default::default()
        }
    }

    #[test]
    fn a_network_keeps_its_key_when_only_the_phones_address_changes() {
        let a = id_of(&wifi(), b"salt").unwrap();
        let b = id_of(&Network { ipv4: vec![(Ipv4Addr::new(192, 168, 1, 99), 24)], dns: vec!["8.8.8.8".into(), "192.168.1.1".into()], ..wifi() }, b"salt").unwrap();
        assert_eq!(a, b);
        assert_ne!(a, id_of(&Network { gateway: Some(Ipv4Addr::new(10, 0, 0, 1)), ..wifi() }, b"salt").unwrap());
        assert_ne!(a, id_of(&wifi(), b"other").unwrap());
    }

    #[test]
    fn a_move_to_another_network_shows_even_with_the_same_address_or_none() {
        let home = Network { handle: 100, ..wifi() };
        assert_ne!(signature_of(&home), signature_of(&Network { handle: 101, ..wifi() }));
        let v6_only = Network { handle: 102, interface: "rmnet0".into(), transport: "cellular".into(), ..Default::default() };
        assert!(!signature_of(&v6_only).is_empty());
        let renewed = Network { dns: vec!["9.9.9.9".into()], ..home.clone() };
        assert_eq!(signature_of(&home), signature_of(&renewed));
    }

    #[test]
    fn ipv6_counts_by_its_prefix() {
        let v6 = |ip: &str| Network { interface: "wlan0".into(), transport: "wifi".into(), ipv6: vec![("fe80::1".parse().unwrap(), 64), (ip.parse().unwrap(), 64)], ..Default::default() };
        let (a, same, other) = (v6("2001:db8:1:2::a"), v6("2001:db8:1:2::b"), v6("2001:db8:1:3::a"));
        assert_eq!(signature_of(&a), signature_of(&same));
        assert_ne!(signature_of(&a), signature_of(&other));
        assert_eq!(id_of(&a, b"s"), id_of(&same, b"s"));
        assert_ne!(id_of(&a, b"s"), id_of(&other, b"s"));
        assert_eq!(id_of(&Network { ipv6: Vec::new(), ..a.clone() }, b"s"), None);
        // On a network with IPv4 the key stays what it was before IPv6 was told.
        assert_eq!(id_of(&wifi(), b"s"), id_of(&Network { ipv6: a.ipv6.clone(), ..wifi() }, b"s"));
        let old: Network = serde_json::from_str(r#"{"interface":"wlan0","ipv4":[["192.168.1.23",24]]}"#).unwrap();
        assert!(old.ipv6.is_empty());
        let new: Network = serde_json::from_str(r#"{"interface":"wlan0","ipv6":[["2001:db8::1",64]]}"#).unwrap();
        assert_eq!(new.ipv6.len(), 1);
    }

    #[test]
    fn mobile_networks_are_told_apart_by_operator() {
        let cell = |op: &str| Network { interface: "rmnet0".into(), transport: "cellular".into(), operator: op.into(), metered: true, ..Default::default() };
        assert_ne!(id_of(&cell("43211"), b"s"), id_of(&cell("43235"), b"s"));
        assert_eq!(id_of(&cell(""), b"s"), None);
    }
}
