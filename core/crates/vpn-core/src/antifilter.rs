// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Settings for getting past filtering: splitting the TLS hello, the F&F preset, a default TLS fingerprint, and
//! Hysteria2 port ranges. They change how Xray dials a server, never which server it dials.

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
/// "unsafe" builds the hello with Go's own TLS, so the cipher suites can be chosen. Xray takes it for TLS only.
pub const FINGERPRINTS: &[&str] = &["", "chrome", "firefox", "safari", "edge", "ios", "android", "random", "randomized", "unsafe"];

pub fn valid_fingerprint(fp: &str) -> bool {
    FINGERPRINTS.contains(&fp)
}

/// How the engine shapes every server's connection. Applied only when a config is built, never saved to a server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shaping {
    pub fragment: Option<Fragment>,
    /// Used for TLS servers whose link names no fingerprint. Empty keeps Xray's own.
    pub fingerprint: String,
    /// The F&F preset for TLS servers whose link brings no fragment rules of its own.
    pub ff: bool,
}

/// The cipher suites of the F&F preset, in Go's names: the TLS 1.3 three, then ECDHE with GCM, ChaCha20 and CBC.
pub const FF_CIPHERS: &str = "TLS_AES_256_GCM_SHA384:TLS_CHACHA20_POLY1305_SHA256:TLS_AES_128_GCM_SHA256:\
TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384:TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384:\
TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256:TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256:\
TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256:TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256:\
TLS_ECDHE_ECDSA_WITH_AES_256_CBC_SHA:TLS_ECDHE_RSA_WITH_AES_256_CBC_SHA:\
TLS_ECDHE_ECDSA_WITH_AES_128_CBC_SHA256:TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA256";

/// F&F's two chained splits: the TLS hello into pieces of 0, 104 and 1 bytes with no pause, then the next write into
/// 114 and 1 byte pieces 1 ms apart, at most 11 times. The values Free-Configs and PattN publish.
pub fn ff_masks() -> Vec<Value> {
    vec![
        json!({ "type": "fragment", "settings": { "packets": "tlshello", "lengths": ["0", "104", "1"], "delays": ["0"], "maxSplit": "0" } }),
        json!({ "type": "fragment", "settings": { "packets": "1-1", "lengths": ["114", "1"], "delays": ["1"], "maxSplit": "11" } }),
    ]
}

/// A TLS server over TCP. F&F's fingerprint is Go's own TLS, which Xray refuses for REALITY.
pub fn ff_applies(p: &Profile) -> bool {
    fragment_applies(p) && matches!(p.security, Security::Tls { .. })
}

const MASK_KEYS: &[&str] = &["packets", "length", "delay", "lengths", "delays", "maxSplit"];
const MAX_LINK_MASKS: usize = 8;

/// A range as a link may write it: "5", "5-10" or a number.
fn range_value(v: &Value) -> bool {
    match v {
        Value::String(s) => s.len() <= 16 && range(s).is_some(),
        Value::Number(n) => n.as_u64().is_some_and(|n| n <= u32::MAX as u64),
        _ => false,
    }
}

fn clean_mask(m: &Value) -> Option<Value> {
    let settings = m.get("settings")?.as_object()?;
    if m.get("type")?.as_str()? != "fragment" || settings.is_empty() {
        return None;
    }
    let ok = settings.iter().all(|(k, v)| match k.as_str() {
        "packets" => v.as_str().is_some_and(|s| s == "tlshello" || (s.len() <= 16 && range(s).is_some())),
        "lengths" | "delays" => v.as_array().is_some_and(|a| !a.is_empty() && a.len() <= 16 && a.iter().all(range_value)),
        _ => MASK_KEYS.contains(&k.as_str()) && range_value(v),
    });
    ok.then(|| json!({ "type": "fragment", "settings": settings }))
}

/// The fragment rules a server's own link brings in its `fm` field (PattN and Free-Configs write it), or None. Only
/// fragment masks with known settings are kept, since the field is free JSON and other masks need other cores.
pub fn link_masks(p: &Profile) -> Option<Vec<Value>> {
    if !fragment_applies(p) {
        return None;
    }
    let fm: Value = serde_json::from_str(p.extra.get("fm")?).ok()?;
    let masks: Vec<Value> = fm.get("tcp")?.as_array()?.iter().take(MAX_LINK_MASKS).filter_map(clean_mask).collect();
    (!masks.is_empty()).then_some(masks)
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

/// The copy sent to the service: the default fingerprint, and with F&F on, its splits, fingerprint and cipher suites
/// written into the server the way a PattN link carries them. A link with its own splits keeps all of its own.
pub fn with_shaping(p: &Profile, s: &Shaping) -> Profile {
    let mut p = with_fingerprint(p, &s.fingerprint);
    if s.ff && ff_applies(&p) && link_masks(&p).is_none() && !crate::decoy::marked(&p) {
        p.extra.insert("fm".into(), json!({ "tcp": ff_masks() }).to_string());
        p.extra.entry("cs".into()).or_insert_with(|| FF_CIPHERS.into());
        if let Security::Tls { fingerprint, .. } = &mut p.security {
            *fingerprint = Some("unsafe".into());
        }
    }
    p
}

/// Adds the shaping to an outbound built for `p`. Outbounds of other kinds are left alone. Splits the server's own
/// link brings win over F&F, and either wins over the plain split, since two sets of splits would undo each other.
pub fn shape(o: &mut Value, p: &Profile, s: &Shaping) {
    // The decoy relay cuts the hello itself and needs it whole.
    let has_split = |o: &Value| crate::decoy::marked(p) || o["streamSettings"]["finalmask"]["tcp"].as_array().is_some_and(|a| !a.is_empty());
    if s.ff && ff_applies(p) && !has_split(o) {
        o["streamSettings"]["finalmask"]["tcp"] = json!(ff_masks());
        if let Some(t) = o["streamSettings"]["tlsSettings"].as_object_mut() {
            t.insert("fingerprint".into(), json!("unsafe"));
            t.entry("cipherSuites").or_insert_with(|| json!(FF_CIPHERS));
        }
    }
    if let Some(f) = &s.fragment
        && fragment_applies(p)
        && !has_split(o)
    {
        if !o["streamSettings"].is_object() {
            o["streamSettings"] = json!({});
        }
        o["streamSettings"]["finalmask"]["tcp"] = json!([f.mask()]);
    }
    if !s.fingerprint.is_empty()
        && !matches!(p.protocol, Protocol::Hysteria2 { .. })
        && let Some(t) = o["streamSettings"]["tlsSettings"].as_object_mut()
        && !t.contains_key("fingerprint")
    {
        t.insert("fingerprint".into(), json!(s.fingerprint));
    }
}

/// Another way past the filter, tried on a server that fails as it is and kept for it on that network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// The plain split of the TLS hello, with the usual ranges.
    Split,
    /// The F&F preset.
    Ff,
    /// A decoy hello for an allowed site first, through the loopback relay.
    Decoy,
    /// Through the entry server the user gave it. Last, and never part of the ladder: only the engine knows the entry.
    Entry,
}

impl Step {
    /// The steps that would change how `p` is dialled under `s`, mildest first. None for a server with no TLS hello
    /// over TCP, one whose link brings its own splits, and one behind an entry server, where only the entry is seen.
    pub fn ladder(p: &Profile, s: &Shaping) -> Vec<Step> {
        if !fragment_applies(p) || link_masks(p).is_some() || crate::chain::entry_of(p).is_some() || crate::decoy::marked(p) {
            return Vec::new();
        }
        let ff_on = s.ff && ff_applies(p);
        let mut steps = Vec::new();
        if s.fragment.is_none() || ff_on {
            steps.push(Step::Split);
        }
        if ff_applies(p) && !ff_on {
            steps.push(Step::Ff);
        }
        if ff_applies(p) && crate::decoy::relay().is_some() {
            steps.push(Step::Decoy);
        }
        steps
    }

    pub fn code(self) -> &'static str {
        match self {
            Step::Split => "split",
            Step::Ff => "ff",
            Step::Decoy => "decoy",
            Step::Entry => "entry",
        }
    }

    /// The server dialled this way, written into the copy the way a link carries splits, so it wins over the settings.
    pub fn apply(self, p: &Profile) -> Profile {
        match self {
            Step::Split => {
                let mut p = p.clone();
                p.extra.insert("fm".into(), json!({ "tcp": [Fragment::default().mask()] }).to_string());
                p
            }
            Step::Ff => with_shaping(p, &Shaping { ff: true, ..Default::default() }),
            Step::Decoy => crate::decoy::mark(p),
            Step::Entry => p.clone(),
        }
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

/// The port hopping mask of a Hysteria2 server with a port list, or None. Xray needs it last among the UDP masks,
/// since it opens the sockets itself. A list that doesn't pass the check (saved by a version that didn't read it)
/// is left out, and the server keeps its single port as before.
pub fn udphop_mask(p: &Profile) -> Option<Value> {
    let (ports, _) = parse_ports(p.extra.get("mport")?).ok()?;
    let (a, b) = p.extra.get("hop-interval").and_then(|v| parse_hop_interval(v)).unwrap_or(DEFAULT_HOP_INTERVAL);
    Some(json!({ "type": "udphop", "settings": { "mode": "intervalLocal,intervalRemote", "interval": format!("{a}-{b}"), "remotePorts": ports } }))
}

/// Packet sizes for Hysteria2's gecko obfuscation, from the link or Hysteria's own defaults, in the range Xray takes.
pub fn gecko_sizes(p: &Profile) -> (u16, u16) {
    let read = |k: &str| p.extra.get(k).and_then(|v| v.trim().parse::<u16>().ok()).filter(|n| (1..=2048).contains(n));
    let (min, max) = (read("minPacketSize").unwrap_or(512), read("maxPacketSize").unwrap_or(1200));
    if min <= max { (min, max) } else { (512, 1200) }
}

/// Xray keeps mKCP's old wire format as masks: the seed's encryption (or the plain format without one), then the header
/// that makes a packet look like another protocol. None for a header Xray doesn't have.
pub fn kcp_masks(seed: Option<&str>, header: Option<&str>) -> Option<Vec<Value>> {
    let mut masks = vec![match seed.filter(|s| !s.is_empty()) {
        Some(s) => json!({ "type": "mkcp-legacy", "settings": { "value": s } }),
        None => json!({ "type": "mkcp-legacy" }),
    }];
    let header = match header.map(str::trim).unwrap_or_default() {
        "" | "none" => return Some(masks),
        "wechat-video" => "wechat",
        h @ ("srtp" | "utp" | "dtls" | "wireguard" | "dns" | "wechat") => h,
        _ => return None,
    };
    masks.push(json!({ "type": "mkcp-legacy", "settings": { "header": header } }));
    Some(masks)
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

    fn tls_ws(extra: &[(&str, &str)]) -> Profile {
        let mut p = crate::parse::parse_link("trojan://pw@cdn.example.com:443?security=tls&type=ws&sni=cdn.example.com&path=%2F#ws").unwrap();
        for (k, v) in extra {
            p.extra.insert((*k).into(), (*v).into());
        }
        p
    }

    #[test]
    fn link_splits_keep_fragment_masks_only() {
        let fm = json!({ "tcp": [
            { "type": "fragment", "settings": { "packets": "tlshello", "lengths": ["0", "104", "1"], "delays": ["0"], "maxSplit": "0" } },
            { "type": "merge", "settings": {} },
            { "type": "fragment", "settings": { "packets": "1-1", "lengths": [114, 1], "delays": ["1"], "maxSplit": 11 } },
            { "type": "fragment", "settings": { "packets": "tlshello", "script": "x" } },
            { "type": "fragment", "settings": { "packets": "env:X" } },
        ] });
        let masks = link_masks(&tls_ws(&[("fm", &fm.to_string())])).unwrap();
        assert_eq!(masks.len(), 2);
        assert_eq!(masks[1]["settings"]["maxSplit"], 11);
        assert!(link_masks(&tls_ws(&[("fm", "not json")])).is_none());
        assert!(link_masks(&tls_ws(&[("fm", r#"{"udp":[]}"#)])).is_none());
        assert!(link_masks(&tls_ws(&[])).is_none());
    }

    #[test]
    fn ff_fills_a_tls_server_but_not_reality() {
        let s = Shaping { ff: true, ..Default::default() };
        let p = with_shaping(&tls_ws(&[]), &s);
        assert!(matches!(&p.security, Security::Tls { fingerprint: Some(f), .. } if f == "unsafe"));
        assert_eq!(p.extra.get("cs").map(String::as_str), Some(FF_CIPHERS));
        assert_eq!(link_masks(&p).unwrap(), ff_masks());
        // A link with its own splits keeps everything of its own.
        let own = json!({ "tcp": [{ "type": "fragment", "settings": { "packets": "tlshello", "length": "10-20", "delay": "1-2" } }] }).to_string();
        let kept = with_shaping(&tls_ws(&[("fm", &own)]), &s);
        assert_eq!(kept.extra.get("fm"), Some(&own));
        assert!(!kept.extra.contains_key("cs"));
        let reality = crate::parse::parse_link("vless://11111111-1111-1111-1111-111111111111@r.example.com:443?security=reality&pbk=k&sni=a.example.com&fp=unsafe#r").unwrap();
        assert!(matches!(&reality.security, Security::Reality { fingerprint, .. } if fingerprint == "chrome"));
        assert_eq!(with_shaping(&reality, &s), reality);
    }

    #[test]
    fn shape_lets_one_set_of_splits_win() {
        let p = tls_ws(&[]);
        let built = || crate::xray::config::outbound(&p, "proxy").unwrap();
        let both = Shaping { ff: true, fragment: Some(Fragment::default()), fingerprint: "chrome".into() };
        let mut o = built();
        shape(&mut o, &p, &both);
        assert_eq!(o["streamSettings"]["finalmask"]["tcp"], json!(ff_masks()));
        assert_eq!(o["streamSettings"]["tlsSettings"]["fingerprint"], "unsafe");
        assert_eq!(o["streamSettings"]["tlsSettings"]["cipherSuites"], FF_CIPHERS);
        let mut plain = built();
        shape(&mut plain, &p, &Shaping { fragment: Some(Fragment::default()), ..Default::default() });
        assert_eq!(plain["streamSettings"]["finalmask"]["tcp"], json!([Fragment::default().mask()]));
        // The same result whether F&F was applied to the config or to the copy sent to the service.
        let wire = with_shaping(&p, &both);
        let mut svc = crate::xray::config::outbound(&wire, "proxy").unwrap();
        shape(&mut svc, &wire, &Shaping { fragment: Some(Fragment::default()), ..Default::default() });
        assert_eq!(svc["streamSettings"], o["streamSettings"]);
    }

    #[test]
    fn the_ladder_offers_only_what_changes_the_dial() {
        let tls = tls_ws(&[]);
        assert_eq!(Step::ladder(&tls, &Shaping::default()), [Step::Split, Step::Ff]);
        // The split is on already, so only F&F is new. With F&F on, the plain split is the other way.
        assert_eq!(Step::ladder(&tls, &Shaping { fragment: Some(Fragment::default()), ..Default::default() }), [Step::Ff]);
        assert_eq!(Step::ladder(&tls, &Shaping { ff: true, ..Default::default() }), [Step::Split]);
        let reality = crate::parse::parse_link("vless://11111111-1111-1111-1111-111111111111@r.example.com:443?security=reality&pbk=k&sni=a.example.com#r").unwrap();
        assert_eq!(Step::ladder(&reality, &Shaping::default()), [Step::Split]);
        let own = json!({ "tcp": [{ "type": "fragment", "settings": { "packets": "tlshello", "length": "10-20", "delay": "1-2" } }] }).to_string();
        assert!(Step::ladder(&tls_ws(&[("fm", &own)]), &Shaping::default()).is_empty());
        let plain = crate::parse::parse_link("vless://11111111-1111-1111-1111-111111111111@p.example.com:80?type=ws#p").unwrap();
        assert!(Step::ladder(&plain, &Shaping::default()).is_empty());
    }

    #[test]
    fn a_step_wins_over_the_settings_in_the_config() {
        let p = tls_ws(&[]);
        let split = Step::Split.apply(&p);
        assert_eq!(link_masks(&split).unwrap(), [Fragment::default().mask()]);
        // F&F from the settings leaves a server with its own split alone.
        let mut o = crate::xray::config::outbound(&split, "proxy").unwrap();
        shape(&mut o, &split, &Shaping { ff: true, ..Default::default() });
        assert_eq!(o["streamSettings"]["finalmask"]["tcp"], json!([Fragment::default().mask()]));
        let ff = Step::Ff.apply(&p);
        assert_eq!(link_masks(&ff).unwrap(), ff_masks());
        assert_eq!(ff.extra.get("cs").map(String::as_str), Some(FF_CIPHERS));
        // Applied to the copy only.
        assert!(link_masks(&p).is_none());
    }

    #[test]
    fn known_fingerprints_only() {
        assert!(valid_fingerprint("") && valid_fingerprint("chrome") && valid_fingerprint("random"));
        assert!(valid_fingerprint("unsafe"));
        assert!(!valid_fingerprint("Chrome") && !valid_fingerprint("curl"));
    }
}
