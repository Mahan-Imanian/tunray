// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Which open connections a rule change sends another way.
//!
//! Xray picks a route when a connection opens and keeps it, so new rules only reach new connections. To make a change
//! take effect at once, connections whose route differs under the new rules are reset and the apps reconnect. This
//! works out which ones, from what is known about each connection. Anything it can't tell counts as changed.

use std::net::IpAddr;

use serde_json::Value;

/// What is known about one property of a connection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fact<T> {
    Is(T),
    /// Known not to exist, such as a domain for a request Xray only saw as an IP and can't sniff.
    Absent,
    Unknown,
}

/// One open TCP connection as Xray's router sees it.
#[derive(Debug, Clone, Copy)]
pub struct Flow<'a> {
    pub inbound: Option<&'a str>,
    pub domain: Fact<&'a str>,
    pub ip: Fact<IpAddr>,
    pub port: Option<u16>,
    /// Full path of the program that opened it.
    pub process: Fact<&'a str>,
}

/// Where a connection goes when no rule matches: the first outbound, which TunRay always tags "proxy".
const DEFAULT_OUTBOUND: &str = "proxy";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tri {
    Yes,
    No,
    Maybe,
}

/// Any of the values matches.
fn any(items: impl Iterator<Item = Tri>) -> Tri {
    let mut out = Tri::No;
    for t in items {
        match t {
            Tri::Yes => return Tri::Yes,
            Tri::Maybe => out = Tri::Maybe,
            Tri::No => {}
        }
    }
    out
}

/// Every condition of a rule matches.
fn all(items: impl Iterator<Item = Tri>) -> Tri {
    let mut out = Tri::Yes;
    for t in items {
        match t {
            Tri::No => return Tri::No,
            Tri::Maybe => out = Tri::Maybe,
            Tri::Yes => {}
        }
    }
    out
}

fn strings(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn domain_entry(entry: &str, domain: &str) -> Tri {
    let d = domain.trim_end_matches('.').to_ascii_lowercase();
    match entry.split_once(':') {
        Some(("domain", v)) => (d == v || d.ends_with(&format!(".{v}"))).into(),
        Some(("full", v)) => (d == v).into(),
        Some(("keyword", v)) => d.contains(v).into(),
        // regexp:, geosite:, ext: and anything newer.
        Some(_) => Tri::Maybe,
        // A plain value matches anywhere in the name.
        None => d.contains(entry).into(),
    }
}

fn ip_entry(entry: &str, ip: IpAddr) -> Tri {
    let (net, prefix) = match entry.split_once('/') {
        Some((n, p)) => (n, p.parse::<u32>().ok()),
        None => (entry, None),
    };
    let Ok(net) = net.parse::<IpAddr>() else { return Tri::Maybe };
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let p = prefix.unwrap_or(32).min(32);
            let mask = if p == 0 { 0 } else { u32::MAX << (32 - p) };
            (u32::from(a) & mask == u32::from(b) & mask).into()
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let p = prefix.unwrap_or(128).min(128);
            let mask = if p == 0 { 0 } else { u128::MAX << (128 - p) };
            (u128::from(a) & mask == u128::from(b) & mask).into()
        }
        _ => Tri::No,
    }
}

/// A name such as `Telegram.exe` matches the file name, a value with a slash the whole path.
fn process_entry(entry: &str, path: &str) -> Tri {
    let norm = |s: &str| s.replace('/', "\\").to_ascii_lowercase();
    if entry.ends_with('/') {
        // Xray's own groups, such as "self/".
        return Tri::Maybe;
    }
    let (entry, path) = (norm(entry), norm(path));
    if entry.contains('\\') { (entry == path).into() } else { (path.rsplit('\\').next() == Some(entry.as_str())).into() }
}

fn port_spec(spec: &Value, port: u16) -> Tri {
    let text = match spec {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => return Tri::Maybe,
    };
    let mut out = Tri::No;
    for part in text.split(',').map(str::trim) {
        let hit = match part.split_once('-') {
            Some((a, b)) => match (a.trim().parse::<u16>(), b.trim().parse::<u16>()) {
                (Ok(a), Ok(b)) => (a..=b).contains(&port),
                _ => return Tri::Maybe,
            },
            None => match part.parse::<u16>() {
                Ok(p) => p == port,
                Err(_) => return Tri::Maybe,
            },
        };
        if hit {
            out = Tri::Yes;
        }
    }
    out
}

impl From<bool> for Tri {
    fn from(b: bool) -> Self {
        if b { Tri::Yes } else { Tri::No }
    }
}

fn condition(key: &str, v: &Value, f: &Flow) -> Tri {
    let list = strings(v);
    let fact_list = |fact: Fact<Tri>| match fact {
        Fact::Is(t) => t,
        Fact::Absent => Tri::No,
        Fact::Unknown => Tri::Maybe,
    };
    match key {
        "type" | "outboundTag" | "balancerTag" | "ruleTag" => Tri::Yes,
        "domain" => fact_list(match f.domain {
            Fact::Is(d) => Fact::Is(any(list.iter().map(|e| domain_entry(e, d)))),
            Fact::Absent => Fact::Absent,
            Fact::Unknown => Fact::Unknown,
        }),
        "ip" => fact_list(match f.ip {
            Fact::Is(ip) => Fact::Is(any(list.iter().map(|e| ip_entry(e, ip)))),
            Fact::Absent => Fact::Absent,
            Fact::Unknown => Fact::Unknown,
        }),
        "process" => fact_list(match f.process {
            Fact::Is(p) => Fact::Is(any(list.iter().map(|e| process_entry(e, p)))),
            Fact::Absent => Fact::Absent,
            Fact::Unknown => Fact::Unknown,
        }),
        "inboundTag" => match f.inbound {
            Some(tag) => list.contains(&tag).into(),
            None => Tri::Maybe,
        },
        // Only TCP connections can be reset, so that's what is asked about.
        "network" => v.as_str().map(|n| n.split(',').any(|x| x.trim() == "tcp").into()).unwrap_or(Tri::Maybe),
        "port" => f.port.map(|p| port_spec(v, p)).unwrap_or(Tri::Maybe),
        _ => Tri::Maybe,
    }
}

fn rule_matches(rule: &Value, f: &Flow) -> Tri {
    match rule.as_object() {
        Some(m) => all(m.iter().map(|(k, v)| condition(k, v, f))),
        None => Tri::Maybe,
    }
}

fn target(rule: &Value) -> String {
    match (rule["outboundTag"].as_str(), rule["balancerTag"].as_str()) {
        (Some(t), _) => t.to_string(),
        (None, Some(b)) => format!("balancer:{b}"),
        _ => String::new(),
    }
}

/// The outbound these rules pick, or None when it depends on something not known.
fn decide(rules: &[Value], f: &Flow) -> Option<String> {
    for r in rules {
        match rule_matches(r, f) {
            Tri::Yes => return Some(target(r)),
            Tri::Maybe => return None,
            Tri::No => {}
        }
    }
    Some(DEFAULT_OUTBOUND.to_string())
}

/// True when the connection may take a different outbound under `new` than under `old`. Rules the two lists share at
/// the start decide the same way for both, so a fact that isn't known only matters past that point.
pub fn route_changed(old: &[Value], new: &[Value], f: &Flow) -> bool {
    if old == new {
        return false;
    }
    let common = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    for r in &old[..common] {
        if rule_matches(r, f) == Tri::Yes {
            return false;
        }
    }
    match (decide(&old[common..], f), decide(&new[common..], f)) {
        (Some(a), Some(b)) => a != b,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn web<'a>(domain: Fact<&'a str>, ip: &str) -> Flow<'a> {
        Flow { inbound: Some("in-tun"), domain, ip: Fact::Is(ip.parse().unwrap()), port: Some(443), process: Fact::Is(r"C:\Program Files\Google\Chrome\chrome.exe") }
    }

    fn base() -> Vec<Value> {
        vec![
            json!({ "type": "field", "inboundTag": ["in-tun"], "network": "udp", "port": "53", "outboundTag": "dns-out" }),
            json!({ "type": "field", "inboundTag": ["dns-internal"], "outboundTag": "proxy" }),
            json!({ "type": "field", "ip": ["127.0.0.0/8", "10.0.0.0/8"], "outboundTag": "direct" }),
        ]
    }

    fn with(extra: &[Value]) -> Vec<Value> {
        base().into_iter().chain(extra.iter().cloned()).collect()
    }

    #[test]
    fn same_rules_change_nothing() {
        let r = with(&[json!({ "type": "field", "domain": ["domain:example.com"], "outboundTag": "direct" })]);
        assert!(!route_changed(&r, &r, &web(Fact::Unknown, "1.2.3.4")));
    }

    #[test]
    fn a_new_domain_rule_moves_only_that_site() {
        let old = with(&[]);
        let new = with(&[json!({ "type": "field", "domain": ["domain:example.com"], "outboundTag": "direct" })]);
        assert!(route_changed(&old, &new, &web(Fact::Is("www.example.com"), "1.2.3.4")));
        assert!(!route_changed(&old, &new, &web(Fact::Is("other.org"), "1.2.3.4")));
        // Without the name it can't be told apart, so it's reset.
        assert!(route_changed(&old, &new, &web(Fact::Unknown, "1.2.3.4")));
        // A request Xray saw only as an IP, with nothing to sniff, can't match a domain rule.
        assert!(!route_changed(&old, &new, &web(Fact::Absent, "1.2.3.4")));
    }

    #[test]
    fn rules_both_sets_share_decide_first() {
        let shared = json!({ "type": "field", "domain": ["domain:bank.ir"], "outboundTag": "direct" });
        let old = with(std::slice::from_ref(&shared));
        let new = with(&[shared, json!({ "type": "field", "ip": ["9.9.9.0/24"], "outboundTag": "block" })]);
        // The name isn't known, but the shared rule decides the same for both if it matches, and the new IP rule doesn't.
        assert!(!route_changed(&old, &new, &web(Fact::Unknown, "1.2.3.4")));
        assert!(route_changed(&old, &new, &web(Fact::Unknown, "9.9.9.9")));
        // Local traffic is decided by the session's own rules before any of the user's.
        assert!(!route_changed(&with(&[]), &new, &web(Fact::Unknown, "10.1.2.3")));
    }

    #[test]
    fn the_same_outbound_by_another_rule_is_no_change() {
        let old = with(&[json!({ "type": "field", "domain": ["domain:example.com"], "outboundTag": "direct" })]);
        let new = with(&[json!({ "type": "field", "domain": ["full:www.example.com"], "outboundTag": "direct" })]);
        assert!(!route_changed(&old, &new, &web(Fact::Is("www.example.com"), "1.2.3.4")));
        assert!(route_changed(&old, &new, &web(Fact::Is("api.example.com"), "1.2.3.4")));
    }

    #[test]
    fn app_rules_follow_the_program() {
        let old = with(&[]);
        let new = with(&[json!({ "type": "field", "process": ["Telegram.exe"], "outboundTag": "direct" })]);
        let mut f = web(Fact::Unknown, "149.154.167.51");
        assert!(!route_changed(&old, &new, &f));
        f.process = Fact::Is(r"C:\Users\x\AppData\Roaming\Telegram Desktop\telegram.exe");
        assert!(route_changed(&old, &new, &f));
        f.process = Fact::Unknown;
        assert!(route_changed(&old, &new, &f));
        let by_path = with(&[json!({ "type": "field", "process": ["C:/Program Files/Google/Chrome/chrome.exe"], "outboundTag": "block" })]);
        assert!(route_changed(&old, &by_path, &web(Fact::Unknown, "1.2.3.4")));
    }

    #[test]
    fn proxy_mode_requests_by_name_skip_ip_rules() {
        let old = vec![json!({ "type": "field", "ip": ["127.0.0.0/8", "::1/128"], "outboundTag": "direct" })];
        let mut new = old.clone();
        new.push(json!({ "type": "field", "ip": ["1.2.3.0/24"], "outboundTag": "direct" }));
        let f = Flow { inbound: Some("in-socks"), domain: Fact::Is("example.com"), ip: Fact::Absent, port: Some(443), process: Fact::Unknown };
        assert!(!route_changed(&old, &new, &f));
    }

    #[test]
    fn global_mode_and_removed_rules() {
        let rules = with(&[json!({ "type": "field", "domain": ["domain:example.com"], "outboundTag": "direct" })]);
        // Switching to Global drops every user rule.
        assert!(route_changed(&rules, &with(&[]), &web(Fact::Is("example.com"), "1.2.3.4")));
        assert!(!route_changed(&rules, &with(&[]), &web(Fact::Is("other.org"), "1.2.3.4")));
    }

    #[test]
    fn ports_and_unknown_fields() {
        assert_eq!(port_spec(&json!("53,443,1000-2000"), 1500), Tri::Yes);
        assert_eq!(port_spec(&json!(443), 443), Tri::Yes);
        assert_eq!(port_spec(&json!("80"), 443), Tri::No);
        assert_eq!(port_spec(&json!("x"), 443), Tri::Maybe);
        let f = web(Fact::Is("example.com"), "1.2.3.4");
        assert_eq!(rule_matches(&json!({ "user": ["a"], "outboundTag": "direct" }), &f), Tri::Maybe);
        assert_eq!(rule_matches(&json!({ "domain": ["geosite:cn"], "outboundTag": "direct" }), &f), Tri::Maybe);
        assert_eq!(rule_matches(&json!({ "domain": ["geosite:cn", "example.com"], "outboundTag": "direct" }), &f), Tri::Yes);
    }
}
