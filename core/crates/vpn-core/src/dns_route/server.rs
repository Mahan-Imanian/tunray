// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Servers reached through name lookups (Xray's XDNS): mKCP inside DNS questions that any resolver passes on. Links
//! carry it as an "xdns" mask in their `fm` field.

use std::net::{IpAddr, SocketAddr};

use serde_json::{Map, Value, json};

use crate::model::{Profile, Security, Transport};

const MAX_DOMAINS: usize = 8;
/// Xray moves on from resolvers that don't answer, so a few more cost little.
const MAX_RESOLVERS: usize = 12;

fn masks_of(p: &Profile) -> Option<Vec<Value>> {
    let fm: Value = serde_json::from_str(p.extra.get("fm")?).ok()?;
    fm.get("udp")?.as_array().cloned()
}

/// Whether the server's link asks for a DNS tunnel, readable or not.
pub fn asked(p: &Profile) -> bool {
    matches!(p.transport, Transport::Kcp { .. }) && masks_of(p).is_some_and(|m| m.iter().any(|x| x["type"] == "xdns"))
}

fn number(v: &Value, ok: impl Fn(u64) -> bool) -> Option<u64> {
    v.as_u64().filter(|n| ok(*n))
}

fn domain(d: &Value) -> Option<Value> {
    let names: Vec<&str> = d.get("names")?.as_array()?.iter().map(Value::as_str).collect::<Option<_>>()?;
    let name = |n: &&str| n.len() <= 200 && n.trim_end_matches('.').split('.').all(|l| (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    if names.is_empty() || names.len() > MAX_DOMAINS || !names.iter().all(name) {
        return None;
    }
    let mut out = Map::from_iter([("names".to_string(), json!(names))]);
    for (k, v) in d.as_object()? {
        let v = match k.as_str() {
            "names" => continue,
            "lenLimit" => json!(number(v, |n| n <= 255)?),
            "labelLimit" => json!(number(v, |n| n <= 63)?),
            "edns0" => json!(number(v, |n| n == 0 || (512..=4096).contains(&n))?),
            // A, CNAME, TXT and AAAA are the ones Xray can hide data in.
            "types" => json!(v.as_array()?.iter().map(|t| number(t, |n| [1, 5, 16, 28].contains(&n))).collect::<Option<Vec<_>>>()?),
            "alphabet" => {
                let a = v.as_str()?.to_ascii_lowercase();
                let fits = a.is_empty() || a.len() == 32 && a.bytes().enumerate().all(|(i, b)| b.is_ascii_alphanumeric() && !a.as_bytes()[..i].contains(&b));
                json!(fits.then_some(a)?)
            }
            _ => return None,
        };
        out.insert(k.clone(), v);
    }
    Some(Value::Object(out))
}

/// A resolver as a link writes it, by address only: when just lookups get out, nothing could look its name up first.
fn resolver(s: &str) -> Option<(&'static str, SocketAddr)> {
    let (kind, at) = match s.split_once("://") {
        None => ("udp", s),
        Some(("udp", at)) => ("udp", at),
        Some(("tcp", at)) => ("tcp", at),
        _ => return None,
    };
    let at = at.trim_end_matches('/');
    let bare = |s: &str| s.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>().ok().map(|ip| SocketAddr::new(ip, 53));
    Some((kind, at.parse().ok().or_else(|| bare(at))?))
}

struct Tunnel {
    domains: Vec<Value>,
    resolvers: Vec<(&'static str, SocketAddr)>,
    extra_poll: u64,
}

fn tunnel(p: &Profile) -> Option<Tunnel> {
    if !matches!(p.transport, Transport::Kcp { .. }) {
        return None;
    }
    let masks = masks_of(p)?;
    // Other masks around it would have to match the server's, and TunRay can't check those.
    let [mask] = masks.as_slice() else { return None };
    let s = mask.get("settings").filter(|_| mask["type"] == "xdns")?;
    let domains: Vec<Value> = s.get("domains")?.as_array()?.iter().map(domain).collect::<Option<_>>()?;
    if domains.is_empty() || domains.len() > MAX_DOMAINS {
        return None;
    }
    let listed = s.get("resolvers").and_then(Value::as_array).into_iter().flatten();
    let resolvers = listed.filter_map(|r| r.get("addrs")?.as_array()).flatten().filter_map(|a| resolver(a.as_str()?)).take(MAX_RESOLVERS).collect();
    Some(Tunnel { domains, resolvers, extra_poll: s.get("extraPoll").and_then(Value::as_u64).unwrap_or(0).min(3) })
}

/// A server behind a DNS tunnel that TunRay can use.
pub fn is(p: &Profile) -> bool {
    tunnel(p).is_some()
}

/// The mask for Xray, with the network's own resolvers first. None without a tunnel, or with no resolver to ask.
pub fn mask(p: &Profile, own: &[IpAddr]) -> Option<Value> {
    let t = tunnel(p)?;
    let resolvers = with_own(&t, own);
    if resolvers.is_empty() {
        return None;
    }
    let addrs: Vec<String> = resolvers.iter().map(|(kind, at)| format!("{kind}://{at}")).collect();
    Some(json!({ "type": "xdns", "settings": { "domains": t.domains, "resolvers": [{ "addrs": addrs }], "extraPoll": t.extra_poll } }))
}

fn with_own(t: &Tunnel, own: &[IpAddr]) -> Vec<(&'static str, SocketAddr)> {
    let mut all: Vec<_> = own.iter().filter(|ip| !ip.is_loopback() && !ip.is_unspecified()).map(|ip| ("udp", SocketAddr::new(*ip, 53))).collect();
    all.extend(&t.resolvers);
    let mut seen = std::collections::HashSet::new();
    all.retain(|r| seen.insert(*r));
    all.truncate(MAX_RESOLVERS);
    all
}

/// The server with the network's resolvers written into its link's mask, as a core or the service gets it. Its own
/// address is never dialled, and a name there couldn't be looked up, so an unused one stands in.
pub fn with_resolvers(p: &Profile, own: &[IpAddr]) -> Profile {
    let mut p = p.clone();
    let Some(m) = mask(&p, own) else { return p };
    p.extra.insert("fm".into(), json!({ "udp": [m] }).to_string());
    if p.address.parse::<IpAddr>().is_err() {
        if let Security::Tls { sni: sni @ None, .. } = &mut p.security {
            *sni = Some(p.address.clone());
        }
        p.address = "192.0.2.1".into();
    }
    p
}

/// The addresses the tunnel talks to, which need a way past VPN mode's adapter. The server's own address isn't one.
pub fn routes(p: &Profile) -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = tunnel(p).map(|t| t.resolvers.iter().map(|(_, at)| at.ip()).collect()).unwrap_or_default();
    ips.sort();
    ips.dedup();
    ips
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(fm: &str) -> Result<Profile, crate::parse::LinkError> {
        let mut u = url::Url::parse("vless://b831381d-6324-4d53-ad4f-8cda48b30811@203.0.113.9:53?type=kcp&security=tls&sni=t.example#dns").unwrap();
        u.query_pairs_mut().append_pair("fm", fm);
        crate::parse::parse_link(u.as_str())
    }

    fn server(fm: &str) -> Profile {
        link(fm).unwrap()
    }

    const LINK: &str = r#"{"udp":[{"type":"xdns","settings":{"domains":[{"names":["t.example"],"types":[16],"edns0":1232}],"resolvers":[{"addrs":["198.51.100.1","tcp://198.51.100.2:5353","https://dns.example/q","dns.example"]}]}}]}"#;

    #[test]
    fn the_networks_resolvers_go_first_and_names_are_left_out() {
        let p = server(LINK);
        assert!(asked(&p) && is(&p));
        let m = mask(&p, &["192.0.2.1".parse().unwrap(), "127.0.0.1".parse().unwrap(), "198.51.100.1".parse().unwrap()]).unwrap();
        assert_eq!(m["settings"]["resolvers"][0]["addrs"], json!(["udp://192.0.2.1:53", "udp://198.51.100.1:53", "tcp://198.51.100.2:5353"]));
        assert_eq!(m["settings"]["domains"][0]["edns0"], 1232);
        let live = with_resolvers(&p, &["192.0.2.1".parse().unwrap()]);
        assert_eq!(routes(&live).len(), 3);
        assert_eq!(mask(&live, &[]).unwrap(), mask(&p, &["192.0.2.1".parse().unwrap()]).unwrap());
    }

    #[test]
    fn a_tunnel_that_cant_be_read_is_not_used() {
        let with = |s: &str| link(&format!(r#"{{"udp":[{{"type":"xdns","settings":{s}}}]}}"#));
        for bad in [
            r#"{}"#,
            r#"{"domains":[]}"#,
            r#"{"domains":[{"names":["a..b"]}]}"#,
            r#"{"domains":[{"names":["t.example"],"types":[2]}]}"#,
            r#"{"domains":[{"names":["t.example"],"edns0":100}]}"#,
            r#"{"domains":[{"names":["t.example"],"alphabet":"abc"}]}"#,
            r#"{"domains":[{"names":["t.example"],"other":1}]}"#,
        ] {
            assert!(with(bad).unwrap_err().to_string().contains("DNS tunnel"), "{bad}");
        }
        let bare = with(r#"{"domains":[{"names":["t.example"]}]}"#).unwrap();
        assert!(is(&bare) && mask(&bare, &[]).is_none(), "no resolver to ask");
        assert!(mask(&bare, &["192.0.2.1".parse().unwrap()]).is_some());
        let open = |sec: &str| {
            format!(
                "vless://b831381d-6324-4d53-ad4f-8cda48b30811@203.0.113.9:53?type=kcp&security={sec}&fm=%7B%22udp%22%3A%5B%7B%22type%22%3A%22xdns%22%2C%22settings%22%3A%7B%22domains%22%3A%5B%7B%22names%22%3A%5B%22t.example%22%5D%7D%5D%7D%7D%5D%7D#x"
            )
        };
        assert!(crate::parse::parse_link(&open("none")).unwrap_err().to_string().contains("encryption"));
        assert!(crate::parse::parse_link(&open("tls")).is_ok());
        assert!(!asked(&crate::parse::parse_link("trojan://pw@203.0.113.9:443?security=tls#x").unwrap()));
    }
}
