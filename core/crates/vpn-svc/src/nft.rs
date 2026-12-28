// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Linux's firewall for VPN mode, in two nftables tables of TunRay's own: the kill switch, and the guard that keeps
//! lookups and IPv6 from leaving outside the tunnel while a session is up. Each change replaces a whole table in one
//! transaction. TunRay's programs are known by their group, since nftables can't match a program's path.

use std::io::Write;
use std::net::Ipv4Addr;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use vpn_core::netenv::{OVPN_ADAPTER, OWN_ADAPTER};

use crate::killswitch::{Cond, Family, FilterSpec, Firewall, Layer};

const KILL: &str = "tunray_kill";
const GUARD: &str = "tunray_guard";
/// The group the installer makes. The service runs in it, and the engine joins it, so their connections carry it.
pub const GROUP: &str = "tunray";

const LOCAL_NETWORK: &str = "local network";
/// The router would pass a lookup on to the internet.
const NO_LOOKUPS: &str = "    meta l4proto { tcp, udp } th dport { 53, 853 } reject\n";

fn group_id() -> Result<u32> {
    let text = std::fs::read_to_string("/etc/group").context("reading /etc/group")?;
    text.lines()
        .find_map(|l| {
            let mut f = l.split(':');
            (f.next() == Some(GROUP)).then(|| f.nth(1)?.parse().ok()).flatten()
        })
        .filter(|g| *g != 0)
        .with_context(|| format!("the {GROUP} group is missing, so TunRay's own traffic can't be told apart. Install TunRay again"))
}

fn nft(script: &str) -> Result<()> {
    let mut child = Command::new("nft").args(["-f", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().context("running nft (the nftables package)")?;
    child.stdin.take().context("no stdin")?.write_all(script.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("nftables refused the rules: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Replaces the table whether or not it's there already.
fn replace(name: &str, body: &str) -> String {
    format!("table inet {name} {{ }}\ndelete table inet {name}\ntable inet {name} {{\n{body}}}\n")
}

fn remove(name: &str) {
    if let Err(e) = nft(&format!("table inet {name} {{ }}\ndelete table inet {name}\n")) {
        tracing::warn!("the {name} rules couldn't be removed: {e:#}");
    }
}

/// Whether a table is still there. Other tools can empty the whole firewall.
fn present(name: &str) -> bool {
    Command::new("nft").args(["list", "table", "inet", name]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_or(true, |s| s.success())
}

fn quoted(names: &[String]) -> String {
    format!("{{ {} }}", names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "))
}

fn own_interfaces() -> String {
    format!("{{ \"{OWN_ADAPTER}\", \"{OVPN_ADAPTER}\" }}")
}

/// One rule's match, or None for a filter nftables doesn't need. Interfaces are matched by TunRay's names, which hold
/// before the adapter exists.
fn matches(f: &FilterSpec, group: u32) -> Option<String> {
    let out = f.layer == Layer::Connect;
    let (iface, ip, v6, near, far) = if out { ("oifname", "ip daddr", "ip6 daddr", "sport", "dport") } else { ("iifname", "ip saddr", "ip6 saddr", "dport", "sport") };
    let udp = f.conds.contains(&Cond::Protocol(17));
    let mut parts = Vec::new();
    for c in &f.conds {
        parts.push(match c {
            Cond::Loopback => format!("{iface} \"lo\""),
            Cond::LocalInterface(_) => return None,
            // Answers to a program's own connections come in as established.
            Cond::App(_) if out => format!("meta skgid {group}"),
            Cond::App(_) => return None,
            Cond::RemoteV4(a, len) => format!("{ip} {a}/{len}"),
            Cond::RemoteV6(a, len) => format!("{v6} {a}/{len}"),
            Cond::Protocol(17) => continue,
            Cond::Protocol(p) => format!("meta l4proto {p}"),
            Cond::LocalPort(p) if udp => format!("udp {near} {p}"),
            Cond::RemotePort(p) if udp => format!("udp {far} {p}"),
            Cond::LocalPort(_) | Cond::RemotePort(_) => return None,
            Cond::IcmpType(t) => format!("icmpv6 type {t}"),
        });
    }
    let family = match f.family {
        Family::V4 => "meta nfproto ipv4",
        Family::V6 => "meta nfproto ipv6",
    };
    Some(format!("{family} {}", parts.join(" ")))
}

fn kill_rules(filters: &[FilterSpec], group: u32) -> String {
    let own = own_interfaces();
    let mut body = String::new();
    for (layer, name, iface) in [(Layer::Connect, "output", "oifname"), (Layer::Accept, "input", "iifname")] {
        body.push_str(&format!("  chain {name} {{\n    type filter hook {name} priority -10; policy accept;\n    {iface} {own} accept\n"));
        if layer == Layer::Accept {
            body.push_str("    ct state established,related accept\n");
        } else {
            // Lookups the guard turned towards the tunnel still name the real adapter here. `sent` checks them.
            body.push_str("    ct status dnat udp dport 53 accept\n");
        }
        let mut seen = Vec::new();
        let (lan, rest): (Vec<_>, Vec<_>) = filters.iter().filter(|f| f.permit && f.layer == layer).partition(|f| f.name.ends_with(LOCAL_NETWORK));
        for (i, f) in rest.iter().chain(&lan).enumerate() {
            if i == rest.len() && layer == Layer::Connect {
                body.push_str(NO_LOOKUPS);
            }
            if let Some(m) = matches(f, group)
                && !seen.contains(&m)
            {
                body.push_str(&format!("    {m} accept\n"));
                seen.push(m);
            }
        }
        // An app whose connection is refused says so at once instead of waiting.
        body.push_str(if layer == Layer::Connect { "    reject with icmpx type admin-prohibited\n  }\n" } else { "    drop\n  }\n" });
    }
    // Containers and virtual machines send through this PC without a socket of their own on it.
    body.push_str(&format!("  chain forward {{\n    type filter hook forward priority -10; policy accept;\n    oifname {own} accept\n    iifname {own} accept\n"));
    let (lan, rest): (Vec<_>, Vec<_>) = filters.iter().filter(|f| f.permit && f.layer == Layer::Connect).partition(|f| f.name.ends_with(LOCAL_NETWORK));
    for (i, f) in rest.iter().chain(&lan).enumerate() {
        if i == rest.len() {
            body.push_str(NO_LOOKUPS);
        }
        if matches!(f.conds.as_slice(), [Cond::RemoteV4(..) | Cond::RemoteV6(..)])
            && let Some(m) = matches(f, group)
        {
            body.push_str(&format!("    {m} accept\n"));
        }
    }
    body.push_str("    drop\n  }\n");
    body.push_str(&format!(
        "  chain sent {{\n    type filter hook postrouting priority 300; policy accept;\n    fib saddr type local ct status dnat udp dport 53 oifname != {} drop\n  }}\n",
        own.replacen("{ ", "{ \"lo\", ", 1)
    ));
    replace(KILL, &body)
}

/// What the guard holds back while a session is up.
#[derive(Debug, Clone, PartialEq)]
pub struct Guard {
    /// Lookups outside the tunnel.
    pub dns: bool,
    /// IPv6 for the internet, when the adapter has none.
    pub ipv6: bool,
    /// Where lookups go when the system has no resolver TunRay can point at the tunnel.
    pub redirect_dns: Option<Ipv4Addr>,
    /// The tunnel's resolver, and the adapters that lead around the tunnel. Containers and virtual machines often ask
    /// the router, which they reach directly.
    pub forwarded_dns: Option<(Ipv4Addr, Vec<String>)>,
}

fn guard_rules(g: &Guard, group: u32) -> String {
    let own = own_interfaces();
    let mut body = format!("  chain output {{\n    type filter hook output priority 0; policy accept;\n    oifname \"lo\" accept\n    oifname {own} accept\n    meta skgid {group} accept\n");
    if let Some(ip) = g.redirect_dns {
        body.push_str(&format!("    ip daddr {ip} accept\n"));
    }
    if g.dns {
        body.push_str("    meta l4proto { tcp, udp } th dport { 53, 853 } reject\n");
    }
    if g.ipv6 {
        body.push_str("    ip6 daddr 2000::/3 reject with icmpv6 type no-route\n");
    }
    body.push_str("  }\n");
    let forwarded = g.forwarded_dns.as_ref().filter(|(_, around)| !around.is_empty());
    if g.ipv6 || forwarded.is_some() {
        body.push_str("  chain forward {\n    type filter hook forward priority 0; policy accept;\n");
        if let Some((ip, around)) = forwarded {
            let around = quoted(around);
            body.push_str(&format!("    ct status dnat ip daddr {ip} udp dport 53 oifname != {own} drop\n    oifname {around} meta l4proto {{ tcp, udp }} th dport {{ 53, 853 }} reject\n"));
        }
        if g.ipv6 {
            body.push_str("    ip6 daddr 2000::/3 reject with icmpv6 type no-route\n");
        }
        body.push_str("  }\n");
    }
    if let Some((ip, around)) = forwarded {
        body.push_str(&format!(
            "  chain forwarded {{\n    type nat hook prerouting priority -100; policy accept;\n    meta nfproto ipv4 udp dport 53 fib daddr oifname {} dnat ip to {ip}\n  }}\n",
            quoted(around)
        ));
    }
    if let Some(ip) = g.redirect_dns {
        body.push_str(&format!(
            "  chain lookups {{\n    type nat hook output priority -100; policy accept;\n    oifname \"lo\" accept\n    meta skgid {group} accept\n    meta nfproto ipv4 udp dport 53 dnat ip to {ip}\n  }}\n"
        ));
    }
    if let Some(ip) = g.redirect_dns.or(forwarded.map(|(ip, _)| *ip)) {
        body.push_str(&format!("  chain source {{\n    type nat hook postrouting priority 100; policy accept;\n    oifname \"{OWN_ADAPTER}\" ip daddr {ip} masquerade\n  }}\n"));
    }
    replace(GUARD, &body)
}

impl Guard {
    pub fn apply(&self) -> Result<()> {
        nft(&guard_rules(self, group_id()?))
    }

    pub fn present() -> bool {
        present(GUARD)
    }

    pub fn clear() {
        remove(GUARD);
    }
}

#[derive(Default)]
#[cfg_attr(test, allow(dead_code))]
pub struct Nft;

impl Firewall for Nft {
    fn apply(&mut self, filters: &[FilterSpec]) -> Result<()> {
        nft(&kill_rules(filters, group_id()?))
    }

    fn present(&self) -> bool {
        present(KILL)
    }

    fn clear(&mut self) {
        remove(KILL);
    }
}

/// Removes both tables, after a service that ended without doing so.
pub fn clean_up() {
    remove(KILL);
    remove(GUARD);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::killswitch::{KillPlan, filters};

    fn kill(allow_lan: bool) -> String {
        kill_rules(&filters(&KillPlan { allow_lan, tunnels: vec![7], apps: vec!["/usr/libexec/tunray/tunray-svc".into()], direct: vec!["203.0.113.7".parse().unwrap()] }), 990)
    }

    fn whole() -> Guard {
        let ip = Ipv4Addr::new(172, 19, 0, 2);
        Guard { dns: true, ipv6: true, redirect_dns: Some(ip), forwarded_dns: Some((ip, vec!["eth0".into(), "wlan0".into()])) }
    }

    #[test]
    fn every_kill_chain_ends_in_a_block() {
        let text = kill(false);
        for (chain, last) in [("output", "reject with icmpx type admin-prohibited"), ("input", "drop"), ("forward", "drop")] {
            let body = text.split(&format!("chain {chain} {{")).nth(1).unwrap().split("\n  }").next().unwrap();
            assert_eq!(body.lines().last().unwrap().trim(), last, "{chain}");
        }
    }

    #[test]
    fn programs_pass_by_group_and_the_local_network_only_when_allowed() {
        assert!(kill(false).contains("meta skgid 990 accept"));
        assert!(!kill(false).contains("192.168.0.0/16"));
        assert!(kill(true).contains("ip daddr 192.168.0.0/16 accept") && kill(true).contains("ip saddr 192.168.0.0/16 accept"));
        assert!(kill(false).contains("udp sport 68 udp dport 67 accept"));
    }

    #[test]
    fn the_local_network_gets_no_lookups() {
        for chain in ["output", "forward"] {
            let text = kill(true);
            let body = text.split(&format!("chain {chain} {{")).nth(1).unwrap().split("\n  }").next().unwrap();
            let at = |s: &str| body.find(s).unwrap();
            assert!(at("203.0.113.7") < at("{ 53, 853 } reject") && at("{ 53, 853 } reject") < at("192.168.0.0/16"), "{body}");
        }
        assert!(!kill(false).contains("853"));
    }

    #[test]
    fn an_open_connection_is_not_let_out_by_its_state() {
        let text = kill(true);
        let output = text.split("chain output {").nth(1).unwrap().split("\n  }").next().unwrap();
        assert!(!output.contains("established"));
    }

    #[test]
    fn the_guard_blocks_only_what_it_is_asked_to() {
        let all = guard_rules(&whole(), 990);
        assert!(all.contains("th dport { 53, 853 } reject") && all.contains("2000::/3") && all.contains("dnat ip to 172.19.0.2"));
        assert!(all.contains("fib daddr oifname { \"eth0\", \"wlan0\" } dnat ip to 172.19.0.2") && all.contains("oifname { \"eth0\", \"wlan0\" } meta l4proto"));
        let none = guard_rules(&Guard { dns: false, ipv6: false, redirect_dns: None, forwarded_dns: Some((Ipv4Addr::new(172, 19, 0, 2), Vec::new())) }, 990);
        assert!(!none.contains("reject") && !none.contains("dnat"));
    }

    /// Checks the rules with the real nft, without loading them. Needs root, so it's run by hand or in CI.
    #[test]
    #[ignore]
    fn nft_accepts_the_rules() {
        for text in [kill(false), kill(true), guard_rules(&whole(), 990)] {
            let mut c = Command::new("nft").args(["-c", "-f", "-"]).stdin(Stdio::piped()).spawn().unwrap();
            c.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
            assert!(c.wait().unwrap().success(), "{text}");
        }
    }
}
