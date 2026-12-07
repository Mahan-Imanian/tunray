// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Settings for getting past filtering: splitting the TLS hello, a default TLS fingerprint, and Hysteria2 port
//! ranges. They change how Xray dials a server, never which server it dials.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::{Profile, Protocol, Security, Transport};

/// Splits the start of each connection into small pieces with short pauses between them, so a filter that reads the
/// server name from the TLS hello can't put it together. Built as Xray's "fragment" mask on the connection itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    /// "tlshello" splits the TLS hello only. "1-3" splits the first three writes of any kind.
    pub packets: String,
    /// Bytes per piece, from and to.
    pub length: (u16, u16),
    /// Milliseconds between pieces, from and to.
    pub delay: (u16, u16),
}

/// v2rayN's defaults, the ones most often reported working in Iran.
pub const FRAGMENT_PRESET: (&str, (u16, u16), (u16, u16)) = ("tlshello", (100, 200), (10, 20));
/// A TLS record holds at most this many bytes, so a longer piece can't exist.
pub const MAX_LENGTH: u16 = 16384;
pub const MAX_DELAY: u16 = 1000;
const MAX_PACKETS: u32 = 1000;

impl Default for Fragment {
    fn default() -> Self {
        let (packets, length, delay) = FRAGMENT_PRESET;
        Self { packets: packets.into(), length, delay }
    }
}

impl Fragment {
    pub fn validate(&self) -> Result<(), String> {
        if self.packets != "tlshello" {
            let (a, b) = range(&self.packets).ok_or("Which packets to split must be tlshello or a range like 1-3")?;
            if a == 0 || b > MAX_PACKETS {
                return Err(format!("The packets to split must be between 1 and {MAX_PACKETS}"));
            }
        }
        let (lo, hi) = self.length;
        if lo == 0 || lo > hi || hi > MAX_LENGTH {
            return Err(format!("The piece length must be a range between 1 and {MAX_LENGTH} bytes"));
        }
        let (lo, hi) = self.delay;
        if lo > hi || hi > MAX_DELAY {
            return Err(format!("The delay must be a range between 0 and {MAX_DELAY} ms"));
        }
        Ok(())
    }

    /// The mask as Xray reads it under `streamSettings.finalmask.tcp`.
    pub fn mask(&self) -> Value {
        let r = |(a, b): (u16, u16)| format!("{a}-{b}");
        json!({ "type": "fragment", "settings": { "packets": self.packets, "length": r(self.length), "delay": r(self.delay) } })
    }
}

/// "a-b" or "a", digits only, a <= b.
fn range(s: &str) -> Option<(u32, u32)> {
    let num = |x: &str| (!x.is_empty() && x.len() <= 5 && x.bytes().all(|c| c.is_ascii_digit())).then(|| x.parse::<u32>().ok()).flatten();
    let (a, b) = match s.split_once('-') {
        Some((a, b)) => (num(a)?, num(b)?),
        None => (num(s)?, num(s)?),
    };
    (a <= b).then_some((a, b))
}

/// TLS fingerprints Xray knows, as the settings store them. Empty leaves Xray's own choice.
pub const FINGERPRINTS: &[&str] = &["", "chrome", "firefox", "safari", "edge", "ios", "android", "random", "randomized"];

pub fn valid_fingerprint(fp: &str) -> bool {
    FINGERPRINTS.contains(&fp)
}

/// How the engine shapes every server's connection. Applied only when a config is built, never saved to a server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shaping {
    pub fragment: Option<Fragment>,
    /// Used for TLS servers whose link names no fingerprint. Empty keeps Xray's own.
    pub fingerprint: String,
}

/// A TCP connection carrying TLS or REALITY, where the hello can be split. Hysteria2 and WireGuard run over UDP, mKCP
/// too, and a plain connection has no hello to hide.
pub fn fragment_applies(p: &Profile) -> bool {
    let tcp = matches!(p.transport, Transport::Tcp { .. } | Transport::Ws { .. } | Transport::Grpc { .. } | Transport::HttpUpgrade { .. } | Transport::Xhttp { .. });
    let udp_protocol = matches!(p.protocol, Protocol::Hysteria2 { .. } | Protocol::Wireguard { .. } | Protocol::OpenVpn { .. });
    // XHTTP with only h3 runs over QUIC, where there's no TCP hello to split.
    let quic = matches!((&p.transport, &p.security), (Transport::Xhttp { .. }, Security::Tls { alpn, .. }) if alpn.len() == 1 && alpn[0] == "h3");
    tcp && !udp_protocol && !quic && matches!(p.security, Security::Tls { .. } | Security::Reality { .. })
}

/// The server with the default fingerprint filled in, when its link has none. The copy goes to Xray or the service,
/// never back to the saved list, so server ids stay as they are.
pub fn with_fingerprint(p: &Profile, fp: &str) -> Profile {
    let mut p = p.clone();
    if !fp.is_empty()
        && !matches!(p.protocol, Protocol::Hysteria2 { .. })
        && let Security::Tls { fingerprint: f @ None, .. } = &mut p.security
    {
        *f = Some(fp.to_string());
    }
    p
}

/// Adds the shaping to an outbound built for `p`. Outbounds of other kinds are left alone.
pub fn shape(o: &mut Value, p: &Profile, s: &Shaping) {
    if let Some(f) = &s.fragment
        && fragment_applies(p)
    {
        if !o["streamSettings"].is_object() {
            o["streamSettings"] = json!({});
        }
        let tcp = &mut o["streamSettings"]["finalmask"]["tcp"];
        match tcp.as_array_mut() {
            Some(list) => list.push(f.mask()),
            None => *tcp = json!([f.mask()]),
        }
    }
    if !s.fingerprint.is_empty()
        && !matches!(p.protocol, Protocol::Hysteria2 { .. })
        && matches!(p.security, Security::Tls { fingerprint: None, .. })
        && let Some(t) = o["streamSettings"]["tlsSettings"].as_object_mut()
    {
        t.insert("fingerprint".into(), json!(s.fingerprint));
    }
}

/// Most ranges a port list may hold.
pub const MAX_PORT_RANGES: usize = 32;

/// Checks a Hysteria2 port list like "443,20000-30000" and returns it tidied, with its first port. Digits, commas and
/// dashes only, every port 1 to 65535.
pub fn parse_ports(spec: &str) -> Result<(String, u16), String> {
    let bad = || format!("“{}” isn't a list of ports", spec.chars().take(64).collect::<String>());
    if spec.is_empty() || !spec.bytes().all(|c| c.is_ascii_digit() || c == b',' || c == b'-') {
        return Err(bad());
    }
    let parts: Vec<&str> = spec.split(',').collect();
    if parts.len() > MAX_PORT_RANGES {
        return Err(format!("A server can list at most {MAX_PORT_RANGES} port ranges"));
    }
    let mut out = Vec::new();
    let mut first = None;
    for part in parts {
        let (a, b) = range(part).ok_or_else(bad)?;
        if a == 0 || b > 65535 {
            return Err(bad());
        }
        first.get_or_insert(a as u16);
        out.push(if a == b { a.to_string() } else { format!("{a}-{b}") });
    }
    Ok((out.join(","), first.ok_or_else(bad)?))
}

/// Seconds between hops, from a link's "30", "30s" or "10-30". Xray hops no faster than every 5 s.
pub fn parse_hop_interval(v: &str) -> Option<(u16, u16)> {
    let v = v.trim().trim_end_matches('s');
    let (a, b) = range(v)?;
    let clamp = |x: u32| x.clamp(5, 3600) as u16;
    Some((clamp(a), clamp(b)))
}

/// The hop interval Hysteria2 uses when a link gives none.
pub const DEFAULT_HOP_INTERVAL: (u16, u16) = (30, 30);

/// The port hopping mask of a Hysteria2 server with a port list, or None. Xray needs it first among the UDP masks,
/// since it opens the sockets itself. A list that doesn't pass the check (saved by a version that didn't read it)
/// is left out, and the server keeps its single port as before.
pub fn udphop_mask(p: &Profile) -> Option<Value> {
    let (ports, _) = parse_ports(p.extra.get("mport")?).ok()?;
    let (a, b) = p.extra.get("hop-interval").and_then(|v| parse_hop_interval(v)).unwrap_or(DEFAULT_HOP_INTERVAL);
    Some(json!({ "type": "udphop", "settings": { "mode": "intervalLocal,intervalRemote", "interval": format!("{a}-{b}"), "remotePorts": ports } }))
}

/// A Hysteria2 server that hops between ports.
pub fn hops_ports(p: &Profile) -> bool {
    matches!(p.protocol, Protocol::Hysteria2 { .. }) && udphop_mask(p).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_ranges_are_checked() {
        assert!(Fragment::default().validate().is_ok());
        let f = |packets: &str, length: (u16, u16), delay: (u16, u16)| Fragment { packets: packets.into(), length, delay }.validate();
        assert!(f("1-3", (1, 3), (0, 0)).is_ok());
        assert!(f("2", (1, 1), (1000, 1000)).is_ok());
        for bad in ["", "0-3", "3-1", "x", "1-", "-1", "1-2-3", "tlsHello", "env:X", "1-99999"] {
            assert!(f(bad, (1, 3), (0, 0)).is_err(), "{bad}");
        }
        assert!(f("tlshello", (0, 10), (0, 0)).is_err());
        assert!(f("tlshello", (20, 10), (0, 0)).is_err());
        assert!(f("tlshello", (1, MAX_LENGTH + 1), (0, 0)).is_err());
        assert!(f("tlshello", (1, 10), (20, 10)).is_err());
        assert!(f("tlshello", (1, 10), (0, MAX_DELAY + 1)).is_err());
    }

    #[test]
    fn the_mask_uses_xray_names() {
        assert_eq!(Fragment::default().mask(), json!({ "type": "fragment", "settings": { "packets": "tlshello", "length": "100-200", "delay": "10-20" } }));
    }

    #[test]
    fn port_lists_are_tidied_and_checked() {
        assert_eq!(parse_ports("443,20000-30000").unwrap(), ("443,20000-30000".into(), 443));
        assert_eq!(parse_ports("20000-30000").unwrap(), ("20000-30000".into(), 20000));
        assert_eq!(parse_ports("5000-5000,6000").unwrap(), ("5000,6000".into(), 5000));
        for bad in ["", ",", "443,", "0-10", "10-0", "1-70000", "443;444", "a-b", "443 ,444", "env:P", "1--2"] {
            assert!(parse_ports(bad).is_err(), "{bad}");
        }
        let many = (1..=MAX_PORT_RANGES + 1).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        assert!(parse_ports(&many).is_err());
    }

    #[test]
    fn hop_intervals_read_the_common_forms() {
        assert_eq!(parse_hop_interval("30"), Some((30, 30)));
        assert_eq!(parse_hop_interval("30s"), Some((30, 30)));
        assert_eq!(parse_hop_interval("10-60"), Some((10, 60)));
        assert_eq!(parse_hop_interval("1"), Some((5, 5)));
        assert_eq!(parse_hop_interval("soon"), None);
    }

    #[test]
    fn known_fingerprints_only() {
        assert!(valid_fingerprint("") && valid_fingerprint("chrome") && valid_fingerprint("random"));
        assert!(!valid_fingerprint("Chrome") && !valid_fingerprint("curl"));
    }
}
