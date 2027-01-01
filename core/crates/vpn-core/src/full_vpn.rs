// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Which connected VPNs want all traffic, read from the routes they added. Asking the system where traffic goes can't
//! tell while TunRay's VPN mode is on, because its own routes win.

use std::net::Ipv4Addr;

use crate::netenv::{Adapter, is_own, is_tunnel, vpn_connected, vpn_label};

/// An IPv4 route.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// The adapter's LUID, or its index outside Windows.
    pub adapter: u64,
    pub to: Ipv4Addr,
    pub len: u8,
    pub metric: u32,
    /// From a table Linux asks before the main one.
    pub first: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FullVpn {
    /// The adapter's name.
    pub adapter: String,
    /// The name the user knows it by, when there is one.
    pub label: Option<String>,
}

/// The connected VPNs that want all traffic. None when the adapters or the routes can't be read.
pub fn now(adapters: &[Adapter]) -> Option<Vec<FullVpn>> {
    if !adapters.iter().any(vpn_connected) {
        return Some(Vec::new());
    }
    Some(among(adapters, &routes(adapters)?))
}

fn among(adapters: &[Adapter], routes: &[Route]) -> Vec<FullVpn> {
    let real = |luid: u64| adapters.iter().any(|a| a.luid == luid && a.up && !is_tunnel(a) && !is_own(&a.name));
    let usual = routes.iter().filter(|r| r.len == 0 && !r.first && real(r.adapter)).map(|r| r.metric).min();
    adapters
        .iter()
        .filter(|a| vpn_connected(a))
        .filter(|a| {
            let own: Vec<&Route> = routes.iter().filter(|r| r.adapter == a.luid).collect();
            // ZeroTier and others keep a default route that never wins.
            own.iter().any(|r| r.len == 0 && (r.first || usual.is_none_or(|u| r.metric < u))) || covers_most(&own)
        })
        .map(|a| FullVpn { adapter: a.name.clone(), label: name_of(a) })
        .collect()
}

/// Whether the routes to parts of the internet add up to nearly all of it. Most VPNs use two halves, and one that
/// leaves the local network out uses many small ones.
fn covers_most(routes: &[&Route]) -> bool {
    let mut parts: Vec<(u64, u64)> = routes
        .iter()
        .filter(|r| (1..=32).contains(&r.len))
        .map(|r| {
            let size = 1u64 << (32 - r.len);
            let from = u64::from(u32::from(r.to)) / size * size;
            (from, from + size)
        })
        .collect();
    parts.sort_unstable();
    let (mut sum, mut end) = (0, 0);
    for (from, to) in parts {
        sum += to.saturating_sub(from.max(end));
        end = end.max(to);
    }
    sum >= 3 << 30
}

/// A name such as `tun0` or `utun4` means nothing to the user.
fn name_of(a: &Adapter) -> Option<String> {
    let label = vpn_label(a);
    let word = label.trim_end_matches(|c: char| c.is_ascii_digit());
    (word == label || !["utun", "tun", "tap", "ppp", "ipsec"].contains(&word)).then_some(label)
}

#[cfg(windows)]
fn routes(_: &[Adapter]) -> Option<Vec<Route>> {
    crate::netenv::routes()
}

#[cfg(target_os = "linux")]
fn routes(adapters: &[Adapter]) -> Option<Vec<Route>> {
    use crate::unixnet::output;
    let rules = output("ip", &["-4", "rule", "show"])?;
    Some(linux_routes(&output("ip", &["-4", "route", "show", "table", "all"])?, &tables_for_all(&rules), adapters))
}

#[cfg(target_os = "macos")]
fn routes(adapters: &[Adapter]) -> Option<Vec<Route>> {
    Some(mac_routes(&crate::unixnet::output("/usr/sbin/netstat", &["-rn", "-f", "inet"])?, adapters))
}

/// Android ends TunRay's VPN itself.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn routes(_: &[Adapter]) -> Option<Vec<Route>> {
    None
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn index(adapters: &[Adapter], name: &str) -> Option<u64> {
    adapters.iter().find(|a| a.name == name).map(|a| a.luid)
}

/// The tables Linux asks for everything a program sends. A rule for one user, one sender or marked traffic says nothing
/// about the rest, but "not marked" is how a VPN takes all but its own.
#[cfg(any(target_os = "linux", test))]
fn tables_for_all(rules: &str) -> Vec<String> {
    rules
        .lines()
        .filter_map(|l| {
            let words: Vec<&str> = l.split_once(':')?.1.split_whitespace().collect();
            let at = |w: &str| words.iter().position(|x| *x == w);
            let table = words.get(at("lookup")? + 1)?;
            let narrow = ["to", "iif", "oif", "uidrange", "ipproto", "sport", "dport", "tos", "dsfield"].iter().any(|w| at(w).is_some());
            let all = words.get(at("from")? + 1) == Some(&"all") && !narrow && at("fwmark").is_some() == (words[0] == "not");
            all.then(|| table.to_string())
        })
        .collect()
}

/// Reads `ip -4 route show table all`.
#[cfg(any(target_os = "linux", test))]
fn linux_routes(text: &str, tables: &[String], adapters: &[Adapter]) -> Vec<Route> {
    text.lines()
        .filter_map(|l| {
            let words: Vec<&str> = l.split_whitespace().collect();
            let after = |w: &str| words.iter().position(|x| *x == w).and_then(|i| words.get(i + 1)).copied();
            // A line that starts with a word such as `local` or `unreachable` leads to no adapter's network.
            let (to, len) = prefix(words.first()?)?;
            let table = after("table");
            if table.is_some_and(|t| !tables.iter().any(|x| x == t)) {
                return None;
            }
            Some(Route { adapter: index(adapters, after("dev")?)?, to, len, metric: after("metric").and_then(|m| m.parse().ok()).unwrap_or(0), first: table.is_some_and(|t| t != "default") })
        })
        .collect()
}

/// Reads `netstat -rn -f inet`. A default route with the flag I is only for programs that ask for that adapter.
#[cfg(any(target_os = "macos", test))]
fn mac_routes(text: &str, adapters: &[Adapter]) -> Vec<Route> {
    text.lines()
        .filter_map(|l| {
            let words: Vec<&str> = l.split_whitespace().collect();
            let (to, len) = prefix(words.first()?)?;
            let adapter = index(adapters, words.get(3)?)?;
            (!words[2].contains('I')).then_some(Route { adapter, to, len, metric: 0, first: false })
        })
        .enumerate()
        // The first of two default routes is the one in use.
        .map(|(i, r)| Route { metric: i as u32, ..r })
        .collect()
}

/// `default`, `10.0.0.0/8`, one address, or netstat's short forms such as `128.0/1` and `10`.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn prefix(text: &str) -> Option<(Ipv4Addr, u8)> {
    if text == "default" {
        return Some((Ipv4Addr::UNSPECIFIED, 0));
    }
    let (ip, len) = text.split_once('/').map_or((text, None), |(ip, len)| (ip, Some(len)));
    let parts: Vec<u8> = ip.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let mut octets = [0; 4];
    octets.get_mut(..parts.len())?.copy_from_slice(&parts);
    let len = len.map_or(Some(8 * parts.len() as u8), |l| l.parse().ok()).filter(|l| *l <= 32)?;
    Some((octets.into(), len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(luid: u64, name: &str, description: &str, if_type: u32) -> Adapter {
        Adapter { luid, name: name.into(), description: description.into(), if_type, up: true, ipv4: vec![([10, 9, luid as u8, 2].into(), 24)], ipv6: Vec::new(), dialup_vpn: false }
    }

    fn pc() -> Vec<Adapter> {
        vec![
            adapter(1, "Wi-Fi", "Intel Wi-Fi 6", 71),
            adapter(2, crate::netenv::OWN_ADAPTER, "Wintun Userspace Tunnel", 53),
            adapter(3, crate::netenv::OVPN_ADAPTER, "Wintun Userspace Tunnel", 53),
            adapter(4, "office", "WireGuard Tunnel", 53),
            adapter(5, "Tailscale", "Tailscale Tunnel", 53),
            adapter(6, "vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter", 6),
            adapter(7, "Ethernet 3", "VirtualBox Host-Only Ethernet Adapter", 6),
            adapter(8, "ZeroTier One", "ZeroTier Virtual Port", 6),
        ]
    }

    fn route(adapter: u64, to: &str, metric: u32) -> Route {
        let (to, len) = prefix(to).unwrap();
        Route { adapter, to, len, metric, first: false }
    }

    fn found(routes: &[Route]) -> Vec<String> {
        among(&pc(), routes).into_iter().map(|v| v.label.unwrap_or_default()).collect()
    }

    /// The internet on Wi-Fi, and TunRay's VPN mode on with its own four quarters.
    fn usual() -> Vec<Route> {
        let mut l = vec![route(1, "default", 35)];
        l.extend(["0.0.0.0/2", "64.0.0.0/2", "128.0.0.0/2", "192.0.0.0/2"].map(|to| route(2, to, 0)));
        l.extend([route(3, "0.0.0.0/1", 0), route(3, "128.0.0.0/1", 0)]);
        l
    }

    fn with(more: &[Route]) -> Vec<String> {
        found(&[usual(), more.to_vec()].concat())
    }

    #[test]
    fn a_vpn_with_a_default_route_or_both_halves_wants_all_traffic() {
        assert_eq!(with(&[route(4, "default", 5)]), ["WireGuard"]);
        assert_eq!(with(&[route(4, "0.0.0.0/1", 300), route(4, "128.0.0.0/1", 300)]), ["WireGuard"]);
        // All but 10.0.0.0/8, which is at home.
        let rest = ["0.0.0.0/5", "8.0.0.0/7", "11.0.0.0/8", "12.0.0.0/6", "16.0.0.0/4", "32.0.0.0/3", "64.0.0.0/2", "128.0.0.0/1"].map(|to| route(4, to, 5));
        assert_eq!(with(&rest), ["WireGuard"]);
        // Tailscale with an exit node.
        assert_eq!(with(&[route(5, "default", 5)]), ["Tailscale"]);
    }

    #[test]
    fn a_vpn_for_some_networks_doesnt() {
        assert!(with(&[]).is_empty(), "TunRay's own never count");
        assert!(with(&[route(5, "100.64.0.0/10", 5), route(5, "100.100.100.100/32", 5), route(5, "192.168.7.0/24", 5)]).is_empty());
        assert!(with(&[route(4, "10.0.0.0/8", 5), route(4, "172.16.0.0/12", 5), route(4, "0.0.0.0/1", 5)]).is_empty(), "one half");
        // The same part twice isn't two parts.
        assert!(with(&[route(4, "0.0.0.0/1", 5), route(4, "0.0.0.0/1", 6), route(4, "0.0.0.0/2", 6)]).is_empty());
        // ZeroTier's default route only marks its network.
        assert!(with(&[route(8, "default", 10034)]).is_empty());
        assert!(with(&[route(6, "default", 1), route(7, "default", 1)]).is_empty(), "virtual machines");
    }

    #[test]
    fn a_vpn_that_is_off_doesnt() {
        let mut l = pc();
        l[3].up = false;
        assert!(among(&l, &[usual(), vec![route(4, "default", 5)]].concat()).is_empty());
        l[3].up = true;
        l[3].ipv4.clear();
        assert!(among(&l, &[usual(), vec![route(4, "default", 5)]].concat()).is_empty());
    }

    #[test]
    fn a_name_that_says_nothing_is_left_out() {
        for (name, label) in [("tun0", None), ("utun4", None), ("ppp0", None), ("wg0", Some("WireGuard")), ("nordlynx", Some("NordVPN")), ("work", Some("work"))] {
            let description = if name == "wg0" { "wireguard" } else { "tun device" };
            assert_eq!(name_of(&adapter(1, name, description, 131)).as_deref(), label, "{name}");
        }
    }

    fn linux() -> Vec<Adapter> {
        vec![
            adapter(2, "eth0", "Ethernet", 6),
            adapter(3, "wg0", "wireguard", 131),
            adapter(4, "tun0", "tun device", 131),
            adapter(5, "tailscale0", "tun device", 131),
            adapter(6, "docker0", "bridge", 1),
        ]
    }

    const MAIN: &str = "default via 10.0.2.2 dev eth0 proto dhcp metric 100\n10.0.2.0/24 dev eth0 proto kernel scope link src 10.0.2.15 metric 100\n172.17.0.0/16 dev docker0 proto kernel scope link src 172.17.0.1 linkdown\nlocal 10.0.2.15 dev eth0 table local proto kernel scope host src 10.0.2.15\nbroadcast 10.0.2.255 dev eth0 table local proto kernel scope link src 10.0.2.15\n";
    const RULES: &str = "0:\tfrom all lookup local\n32766:\tfrom all lookup main\n32767:\tfrom all lookup default\n";

    fn on_linux(rules: &str, routes: &str) -> Vec<String> {
        let tables = tables_for_all(&format!("{RULES}{rules}"));
        among(&linux(), &linux_routes(&format!("{MAIN}{routes}"), &tables, &linux())).into_iter().map(|v| v.adapter).collect()
    }

    #[test]
    fn linux_tables_are_read() {
        assert!(on_linux("", "").is_empty());
        // wg-quick and NetworkManager.
        let marked = "32765:\tnot from all fwmark 0xca6c lookup 51820\n32764:\tfrom all lookup main suppress_prefixlength 0\n";
        assert_eq!(on_linux(marked, "default dev wg0 table 51820 scope link\n"), ["wg0"]);
        // OpenVPN's two halves, and NetworkManager's default route for it.
        assert_eq!(on_linux("", "0.0.0.0/1 via 10.8.0.1 dev tun0\n128.0.0.0/1 via 10.8.0.1 dev tun0\n"), ["tun0"]);
        assert_eq!(on_linux("", "default via 10.8.0.1 dev tun0 proto static metric 50\n"), ["tun0"]);
        assert!(on_linux("", "default via 10.8.0.1 dev tun0 proto static metric 500\n").is_empty());
        // Tailscale without and with an exit node.
        let tailscale = "5270:\tfrom all lookup 52\n5210:\tfrom all fwmark 0x80000/0xff0000 lookup main\n";
        assert!(on_linux(tailscale, "100.100.100.100 dev tailscale0 table 52\n100.64.0.7 dev tailscale0 table 52\nthrow 127.0.0.0/8 table 52\n").is_empty());
        assert_eq!(on_linux(tailscale, "default dev tailscale0 table 52\n"), ["tailscale0"]);
    }

    #[test]
    fn a_linux_table_for_some_traffic_doesnt_count() {
        let own = "default dev wg0 table 200 scope link\n";
        for rules in
            ["", "100:\tfrom 192.168.5.0/24 lookup 200\n", "100:\tfrom all fwmark 0x1 lookup 200\n", "100:\tfrom all uidrange 1001-1001 lookup 200\n", "100:\tfrom all iif docker0 lookup 200\n"]
        {
            assert!(on_linux(rules, own).is_empty(), "{rules}");
        }
        assert_eq!(on_linux("100:\tfrom all lookup 200\n", own), ["wg0"]);
    }

    #[test]
    fn a_macs_table_is_read() {
        let mac = vec![adapter(4, "en0", "Ethernet or Wi-Fi", 6), adapter(20, "utun4", "tun device", 131), adapter(21, "utun5", "tun device", 131)];
        let on = |routes: &str| -> Vec<String> {
            let text = format!(
                "Routing tables\n\nInternet:\nDestination        Gateway            Flags               Netif Expire\n{routes}127                127.0.0.1          UCS                   lo0\n192.168.1          link#4             UCS                   en0      !\n192.168.1.1/32     link#4             UCS                   en0      !\n"
            );
            among(&mac, &mac_routes(&text, &mac)).into_iter().map(|v| v.adapter).collect()
        };
        let wifi = "default            192.168.1.1        UGScg                 en0\n";
        assert!(on(wifi).is_empty());
        assert_eq!(on("default            link#20            UCSg                utun4\ndefault            192.168.1.1        UGScIg                en0\n"), ["utun4"]);
        assert_eq!(on(&format!("0/1                10.8.0.1           UGSc                utun5\n{wifi}128.0/1            10.8.0.1           UGSc                utun5\n")), ["utun5"]);
        // Tailscale without an exit node: its default route is only for programs that ask for its adapter.
        assert!(on(&format!("{wifi}default            link#20            UCSIg               utun4\n100.64/10          link#20            UCS                 utun4\n")).is_empty());
    }

    #[test]
    fn short_prefixes_are_read() {
        let p = |t: &str| prefix(t).map(|(ip, len)| format!("{ip}/{len}"));
        assert_eq!(p("128.0/1").as_deref(), Some("128.0.0.0/1"));
        assert_eq!(p("10").as_deref(), Some("10.0.0.0/8"));
        assert_eq!(p("192.168.1.1").as_deref(), Some("192.168.1.1/32"));
        for bad in ["local", "Destination", "", "1.2.3.4.5", "10/33", "fe80::1"] {
            assert_eq!(p(bad), None, "{bad}");
        }
    }
}
