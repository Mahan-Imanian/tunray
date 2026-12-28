// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! macOS' firewall for VPN mode: the kill switch and the leak guard as two pf anchors. They sit under `com.apple/*`,
//! which macOS' own rules already read, so /etc/pf.conf stays untouched. TunRay's programs are known by their group.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use vpn_core::netenv::{OVPN_ADAPTER, OWN_ADAPTER};

use crate::killswitch::{Cond, Family, FilterSpec, Firewall, Layer};

const KILL: &str = "com.apple/100.TunRayKill";
const GUARD: &str = "com.apple/110.TunRayGuard";
const GROUP: &str = "_tunray";
const DIRECT_TEST: &str = "direct test";
const NO_LOOKUPS: &str = "block return out quick proto { tcp, udp } from any to any port { 53, 853 }\n";

/// pf counts who needs it on. This is TunRay's claim, given back when neither anchor is in use.
static CLAIM: Mutex<(Option<String>, [bool; 2])> = Mutex::new((None, [false; 2]));

fn pfctl(args: &[&str], input: &str) -> Result<String> {
    let mut child = Command::new("/sbin/pfctl").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("running pfctl")?;
    child.stdin.take().context("no stdin")?.write_all(input.as_bytes())?;
    let out = child.wait_with_output()?;
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() {
        bail!("pf refused the rules: {}", said.trim());
    }
    Ok(said)
}

fn token(said: &str) -> Option<String> {
    said.lines().find_map(|l| l.split_once("Token :")).map(|(_, t)| t.trim().to_string())
}

fn load(anchor: &str, slot: usize, rules: &str) -> Result<()> {
    pfctl(&["-a", anchor, "-f", "-"], rules)?;
    let mut c = CLAIM.lock().unwrap_or_else(|e| e.into_inner());
    if c.0.is_none() {
        c.0 = token(&pfctl(&["-E"], "")?);
    }
    c.1[slot] = true;
    Ok(())
}

fn unload(anchor: &str, slot: usize) {
    if let Err(e) = pfctl(&["-a", anchor, "-F", "rules"], "") {
        tracing::warn!("the {anchor} rules couldn't be removed: {e:#}");
    }
    let mut c = CLAIM.lock().unwrap_or_else(|e| e.into_inner());
    c.1[slot] = false;
    if c.1 == [false; 2]
        && let Some(t) = c.0.take()
    {
        let _ = pfctl(&["-X", &t], "");
    }
}

/// A pass with state only takes new TCP connections, so the last two let the open ones go on when the kill switch turns on.
fn own_passes() -> String {
    format!(
        "pass quick on lo0 all no state\npass quick on {{ {OWN_ADAPTER}, {OVPN_ADAPTER} }} all no state\n\
         pass out quick proto {{ tcp, udp }} all group {GROUP} keep state\n\
         pass out quick proto tcp all group {GROUP} flags A/A no state\npass in quick proto tcp all group {GROUP} flags A/A no state\n"
    )
}

fn kill_rules(filters: &[FilterSpec]) -> String {
    let mut text = own_passes();
    let (tested, rest): (Vec<_>, Vec<_>) = filters.iter().filter(|f| f.permit).partition(|f| f.name.ends_with(DIRECT_TEST));
    pass(&mut text, &tested);
    // pf stops at the first `quick` match, so the local network's pass would let lookups to the router by the guard.
    text.push_str(NO_LOOKUPS);
    pass(&mut text, &rest);
    text.push_str("block return out quick all\nblock drop in quick all\n");
    text
}

fn pass(text: &mut String, filters: &[&FilterSpec]) {
    for f in filters {
        let (dir, family) = (if f.layer == Layer::Connect { "out" } else { "in" }, if f.family == Family::V4 { "inet" } else { "inet6" });
        let remote = |net: String| if f.layer == Layer::Connect { format!("from any to {net}") } else { format!("from {net} to any") };
        let rule = match f.conds.as_slice() {
            [Cond::RemoteV4(a, len)] => remote(format!("{a}/{len}")),
            [Cond::RemoteV6(a, len)] => remote(format!("{a}/{len}")),
            [Cond::Protocol(_), Cond::LocalPort(l), Cond::RemotePort(r)] if f.layer == Layer::Connect => format!("proto udp from any port {l} to any port {r}"),
            [Cond::Protocol(_), Cond::LocalPort(l), Cond::RemotePort(r)] => format!("proto udp from any port {r} to any port {l}"),
            [Cond::Protocol(_), Cond::IcmpType(t)] => format!("proto icmp6 all icmp6-type {t}"),
            _ => continue,
        };
        text.push_str(&format!("pass {dir} quick {family} {rule}\n"));
        // Without this, turning the switch on cuts the connections already open on the local network.
        if matches!(f.conds.as_slice(), [Cond::RemoteV4(..) | Cond::RemoteV6(..)]) {
            text.push_str(&format!("pass {dir} quick {family} proto tcp {rule} flags A/A no state\n"));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guard {
    pub dns: bool,
    pub ipv6: bool,
    /// macOS has a resolver setting for this, set beside the guard.
    pub redirect_dns: Option<Ipv4Addr>,
}

fn guard_rules(g: &Guard) -> String {
    let mut text = own_passes();
    if g.dns {
        text.push_str(NO_LOOKUPS);
    }
    if g.ipv6 {
        text.push_str("block return out quick inet6 from any to 2000::/3\n");
    }
    text
}

impl Guard {
    pub fn apply(&self) -> Result<()> {
        load(GUARD, 1, &guard_rules(self))?;
        if let Some(ip) = self.redirect_dns {
            crate::hostnet::set_dns(OWN_ADAPTER, &[ip.to_string()])?;
        }
        Ok(())
    }

    pub fn clear() {
        unload(GUARD, 1);
    }
}

#[derive(Default)]
#[cfg_attr(test, allow(dead_code))]
pub struct Pf {
    /// Addresses a direct test may reach.
    open: Vec<IpAddr>,
}

fn direct(filters: &[FilterSpec]) -> Vec<IpAddr> {
    let one = |c: &Cond| match c {
        Cond::RemoteV4(a, 32) => Some(IpAddr::V4(*a)),
        Cond::RemoteV6(a, 128) => Some(IpAddr::V6(*a)),
        _ => None,
    };
    filters.iter().filter(|f| f.name.ends_with(DIRECT_TEST)).flat_map(|f| f.conds.iter().filter_map(one)).collect()
}

impl Firewall for Pf {
    fn apply(&mut self, filters: &[FilterSpec]) -> Result<()> {
        load(KILL, 0, &kill_rules(filters))?;
        let now = direct(filters);
        // pf lets a connection it knows go on after its rule is gone.
        for ip in std::mem::replace(&mut self.open, now).iter().filter(|ip| !self.open.contains(ip)) {
            if let Err(e) = pfctl(&["-k", if ip.is_ipv4() { "0.0.0.0/0" } else { "::/0" }, "-k", &ip.to_string()], "") {
                tracing::warn!("connections of a direct test may still be open: {e:#}");
            }
        }
        Ok(())
    }

    fn clear(&mut self) {
        unload(KILL, 0);
    }
}

pub fn clean_up() {
    unload(KILL, 0);
    unload(GUARD, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::killswitch::{KillPlan, filters};

    #[test]
    fn the_block_comes_last_and_lan_only_when_allowed() {
        let rules = |allow_lan| kill_rules(&filters(&KillPlan { allow_lan, tunnels: vec![7], apps: Vec::new(), direct: vec!["203.0.113.7".parse().unwrap()] }));
        assert!(rules(false).ends_with("block return out quick all\nblock drop in quick all\n"));
        let (tested, lookups, lan) = (rules(true).find("203.0.113.7"), rules(true).find("port { 53, 853 }"), rules(true).find("192.168.0.0/16"));
        assert!(tested < lookups && lookups < lan && tested.is_some());
        assert!(!rules(false).contains("192.168.0.0/16") && rules(true).contains("pass out quick inet from any to 192.168.0.0/16"));
    }

    /// pf reads the rules without keeping them. Needs root, and stands in a group every Mac has for TunRay's own.
    #[test]
    #[ignore]
    fn pf_accepts_the_rules() {
        let kill = |allow_lan| kill_rules(&filters(&KillPlan { allow_lan, tunnels: vec![7], apps: Vec::new(), direct: vec!["203.0.113.7".parse().unwrap()] }));
        let guard = guard_rules(&Guard { dns: true, ipv6: true, redirect_dns: None });
        for text in [kill(false), kill(true), guard] {
            let text = text.replace(GROUP, "wheel");
            if let Err(e) = pfctl(&["-n", "-f", "-"], &text) {
                panic!("{e:#}\n{text}");
            }
        }
    }

    #[test]
    fn a_direct_test_opens_one_address() {
        let plan = |direct| filters(&KillPlan { allow_lan: true, tunnels: vec![7], apps: Vec::new(), direct });
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        assert!(kill_rules(&plan(vec![ip])).contains("pass out quick inet from any to 203.0.113.7/32\n"));
        assert_eq!(direct(&plan(vec![ip])), [ip]);
        assert!(direct(&plan(Vec::new())).is_empty());
    }

    #[test]
    fn the_token_is_read() {
        assert_eq!(token("pf enabled\nToken : 1234567890\n"), Some("1234567890".into()));
    }
}
