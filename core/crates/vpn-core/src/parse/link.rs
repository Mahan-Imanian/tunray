// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use percent_encoding::percent_decode_str;
use url::Url;

use crate::dns_route::server as dns_route;
use crate::model::{Profile, Protocol, Security, Transport};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum LinkError {
    #[error("unsupported scheme `{0}`")]
    Scheme(String),
    #[error("malformed link: {0}")]
    Malformed(String),
    #[error("missing {0}")]
    Missing(&'static str),
}

pub fn decode_b64(s: &str) -> Option<Vec<u8>> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    for eng in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(v) = eng.decode(&t) {
            return Some(v);
        }
    }
    None
}

fn pct(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}

fn nonempty(v: Option<&String>) -> Option<String> {
    v.filter(|s| !s.is_empty()).cloned()
}

const KNOWN_KEYS: &[&str] = &[
    "type",
    "security",
    "sni",
    "fp",
    "pbk",
    "sid",
    "spx",
    "pqv",
    "flow",
    "encryption",
    "path",
    "host",
    "serviceName",
    "authority",
    "mode",
    "headerType",
    "alpn",
    "allowInsecure",
    "insecure",
    "extra",
    "seed",
    "obfs",
    "obfs-password",
    "publickey",
    "address",
    "reserved",
    "mtu",
    "peer",
];

fn query_map(u: &Url) -> BTreeMap<String, String> {
    u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect()
}

fn extras(q: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    q.iter().filter(|(k, _)| !KNOWN_KEYS.contains(&k.as_str()) && !crate::chain::is_ours(k)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn truthy(v: Option<&String>) -> bool {
    matches!(v.map(|s| s.as_str()), Some("1" | "true" | "True"))
}

fn transport_from(q: &BTreeMap<String, String>) -> Result<Transport, LinkError> {
    let path = nonempty(q.get("path"));
    let host = nonempty(q.get("host"));
    Ok(match q.get("type").map(|s| s.as_str()).unwrap_or("tcp") {
        "tcp" | "raw" | "" => Transport::Tcp { header: nonempty(q.get("headerType")).filter(|h| h != "none"), host, path },
        "ws" => Transport::Ws { path: path.unwrap_or_else(|| "/".into()), host },
        "grpc" => Transport::Grpc {
            service_name: nonempty(q.get("serviceName")).or(path).unwrap_or_default(),
            multi: q.get("mode").map(|m| m == "multi").unwrap_or(false),
            authority: nonempty(q.get("authority")),
        },
        "xhttp" | "splithttp" => Transport::Xhttp { path: path.unwrap_or_else(|| "/".into()), host, mode: nonempty(q.get("mode")), extra: q.get("extra").and_then(|e| serde_json::from_str(e).ok()) },
        "httpupgrade" => Transport::HttpUpgrade { path: path.unwrap_or_else(|| "/".into()), host },
        "kcp" | "mkcp" => Transport::Kcp { seed: nonempty(q.get("seed")), header: nonempty(q.get("headerType")) },
        other => return Err(LinkError::Malformed(format!("unknown transport `{other}`"))),
    })
}

fn security_from(q: &BTreeMap<String, String>, default_sni: &str) -> Result<Security, LinkError> {
    let sni = nonempty(q.get("sni")).or_else(|| nonempty(q.get("peer")));
    Ok(match q.get("security").map(|s| s.as_str()).unwrap_or("none") {
        "reality" => Security::Reality {
            sni: sni.unwrap_or_else(|| default_sni.to_string()),
            // Xray refuses Go's own TLS ("unsafe") for REALITY, so a link that asks for it gets the usual Chrome.
            fingerprint: nonempty(q.get("fp")).filter(|f| f != "unsafe").unwrap_or_else(|| "chrome".into()),
            public_key: nonempty(q.get("pbk")).ok_or(LinkError::Missing("REALITY public key (pbk)"))?,
            short_id: q.get("sid").cloned().unwrap_or_default(),
            spider_x: nonempty(q.get("spx")),
            mldsa65_verify: nonempty(q.get("pqv")),
        },
        "tls" | "xtls" => Security::Tls {
            sni,
            alpn: q.get("alpn").map(|a| a.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default(),
            fingerprint: nonempty(q.get("fp")),
            allow_insecure: truthy(q.get("allowInsecure")) || truthy(q.get("insecure")),
        },
        "" | "none" => Security::None,
        other => return Err(LinkError::Malformed(format!("unknown security `{other}`"))),
    })
}

fn host_port(u: &Url) -> Result<(String, u16), LinkError> {
    let raw = u.host_str().ok_or(LinkError::Missing("server address"))?.trim_matches(|c| c == '[' || c == ']');
    // For vless:// and friends the url crate percent-encodes a non-ASCII host instead of converting it to
    // punycode, which Xray can't resolve. Parsing it again as an http host does the conversion.
    let host = if raw.contains('%') && !raw.contains(':') {
        let decoded = pct(raw);
        Url::parse(&format!("http://{decoded}/")).ok().and_then(|h| h.host_str().map(String::from)).unwrap_or(decoded)
    } else {
        raw.to_string()
    };
    // Only http:// has a known default port (80), which the URL parser hides.
    let port = u.port_or_known_default().ok_or(LinkError::Missing("port"))?;
    Ok((host, port))
}

fn name_of(u: &Url, fallback: &str) -> String {
    u.fragment().map(|f| clean_name(&pct(f))).filter(|s| !s.is_empty()).unwrap_or_else(|| fallback.to_string())
}

/// Strips control and direction-override characters (they can reverse or hide text), collapses spaces and caps at 120
/// characters. The zero-width joiner stays, because emoji sequences need it.
pub fn clean_name(s: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200B}' | '\u{200C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{2060}' | '\u{FEFF}');
    let kept: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !hidden(*c)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()
}

fn finish(mut p: Profile) -> Profile {
    p.id = p.compute_id();
    p
}

/// Some generators leave "/" raw in the password or UUID, and a URL parser then cuts the host and port off.
fn escape_userinfo(s: &str) -> std::borrow::Cow<'_, str> {
    let Some(start) = s.find("://").map(|i| i + 3) else { return s.into() };
    let end = s[start..].find(['?', '#']).map_or(s.len(), |i| start + i);
    let Some(at) = s[start..end].rfind('@').map(|i| start + i) else { return s.into() };
    if !s[start..at].contains('/') {
        return s.into();
    }
    format!("{}{}{}", &s[..start], s[start..at].replace('/', "%2F"), &s[at..]).into()
}

pub fn parse_link(raw: &str) -> Result<Profile, LinkError> {
    let p = parse_any(raw)?;
    if dns_route::asked(&p) {
        if !dns_route::is(&p) {
            return Err(LinkError::Malformed("its DNS tunnel settings can't be read".into()));
        }
        // Xray refuses these outright, since everyone on the way could read the traffic.
        if matches!(&p.protocol, Protocol::Vless { encryption, .. } if encryption == "none") && p.security == Security::None {
            return Err(LinkError::Malformed("a DNS tunnel needs TLS or VLESS encryption".into()));
        }
    }
    Ok(p)
}

fn parse_any(raw: &str) -> Result<Profile, LinkError> {
    let s = raw.trim();
    // The parsers below slice past "scheme://", so a bare word like "vmess" must stop here.
    let Some((scheme, _)) = s.split_once("://") else { return Err(LinkError::Malformed("no scheme".into())) };
    let scheme = scheme.to_ascii_lowercase();
    let escaped = if matches!(scheme.as_str(), "vless" | "trojan" | "hysteria2" | "hy2" | "socks" | "socks5") { escape_userinfo(s) } else { s.into() };
    let s = escaped.as_ref();
    match scheme.as_str() {
        "vless" => parse_vless(s),
        "vmess" => parse_vmess(s),
        "trojan" => parse_trojan(s),
        "ss" => parse_ss(s),
        "hysteria2" | "hy2" => parse_hy2(s),
        "wireguard" | "wg" => parse_wg(s),
        "socks" | "socks5" => parse_proxy(s, false),
        "" => Err(LinkError::Malformed("no scheme".into())),
        other => Err(LinkError::Scheme(other.to_string())),
    }
}

fn parse_vless(s: &str) -> Result<Profile, LinkError> {
    let u = Url::parse(s).map_err(|e| LinkError::Malformed(e.to_string()))?;
    let id = pct(u.username());
    if id.is_empty() {
        return Err(LinkError::Missing("user ID"));
    }
    let (address, port) = host_port(&u)?;
    let q = query_map(&u);
    Ok(finish(Profile {
        id: String::new(),
        name: name_of(&u, &address),
        transport: transport_from(&q)?,
        security: security_from(&q, &address)?,
        protocol: Protocol::Vless { id, flow: nonempty(q.get("flow")), encryption: nonempty(q.get("encryption")).unwrap_or_else(|| "none".into()) },
        extra: extras(&q),
        group: String::new(),
        address,
        port,
    }))
}

fn parse_trojan(s: &str) -> Result<Profile, LinkError> {
    let u = Url::parse(s).map_err(|e| LinkError::Malformed(e.to_string()))?;
    let password = pct(u.username());
    if password.is_empty() {
        return Err(LinkError::Missing("password"));
    }
    let (address, port) = host_port(&u)?;
    let mut q = query_map(&u);
    q.entry("security".into()).or_insert_with(|| "tls".into());
    Ok(finish(Profile {
        id: String::new(),
        name: name_of(&u, &address),
        transport: transport_from(&q)?,
        security: security_from(&q, &address)?,
        protocol: Protocol::Trojan { password },
        extra: extras(&q),
        group: String::new(),
        address,
        port,
    }))
}

fn parse_vmess(s: &str) -> Result<Profile, LinkError> {
    let body = &s["vmess://".len()..];
    let bytes = decode_b64(body).ok_or_else(|| LinkError::Malformed("vmess body is not base64".into()))?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| LinkError::Malformed(format!("vmess JSON: {e}")))?;
    let get = |k: &str| -> Option<String> {
        match v.get(k) {
            Some(serde_json::Value::String(s)) if !s.is_empty() => Some(s.clone()),
            Some(serde_json::Value::Number(n)) => Some(n.to_string()),
            Some(serde_json::Value::Bool(b)) => Some(b.to_string()),
            _ => None,
        }
    };
    let address = get("add").ok_or(LinkError::Missing("server address"))?;
    let port: u16 = get("port").and_then(|p| p.parse().ok()).ok_or(LinkError::Missing("port"))?;
    let id = get("id").ok_or(LinkError::Missing("user ID"))?;
    let mut q = BTreeMap::new();
    for (from, to) in [
        ("net", "type"),
        ("type", "headerType"),
        ("host", "host"),
        ("path", "path"),
        ("tls", "security"),
        ("sni", "sni"),
        ("alpn", "alpn"),
        ("fp", "fp"),
        ("authority", "authority"),
        ("allowInsecure", "allowInsecure"),
    ] {
        if let Some(val) = get(from) {
            q.insert(to.to_string(), val);
        }
    }
    // v2rayN keeps the gRPC and XHTTP mode in "type" and the mKCP seed in "path".
    match q.get("type").map(String::as_str) {
        Some("grpc") => {
            if let Some(p) = q.get("path").cloned() {
                q.insert("serviceName".into(), p);
            }
            if let Some(m) = q.remove("headerType") {
                q.insert("mode".into(), m);
            }
        }
        Some("xhttp" | "splithttp") => {
            if let Some(m) = q.remove("headerType").filter(|m| m != "none") {
                q.insert("mode".into(), m);
            }
            if let Some(e) = v.get("extra") {
                q.insert("extra".into(), if let serde_json::Value::String(s) = e { s.clone() } else { e.to_string() });
            }
        }
        Some("kcp" | "mkcp") if get("seed").is_none() => {
            if let Some(p) = q.remove("path") {
                q.insert("seed".into(), p);
            }
        }
        Some("kcp" | "mkcp") => {
            if let Some(s) = get("seed") {
                q.insert("seed".into(), s);
            }
        }
        _ => {}
    }
    let known = ["v", "ps", "add", "port", "id", "aid", "scy", "net", "type", "host", "path", "tls", "sni", "alpn", "fp", "authority", "allowInsecure"];
    // Text fields are kept as they are, so pcs and the like work. Other values keep their JSON form.
    let mut extra: BTreeMap<String, String> = v
        .as_object()
        .map(|o| o.iter().filter(|(k, _)| !known.contains(&k.as_str())).map(|(k, val)| (k.clone(), if let serde_json::Value::String(s) = val { s.clone() } else { val.to_string() })).collect())
        .unwrap_or_default();
    if q.contains_key("extra") {
        extra.remove("extra");
    }
    if q.contains_key("seed") {
        extra.remove("seed");
    }
    Ok(finish(Profile {
        id: String::new(),
        name: get("ps").map(|n| clean_name(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| address.clone()),
        transport: transport_from(&q)?,
        security: security_from(&q, &address)?,
        protocol: Protocol::Vmess { id, alter_id: get("aid").and_then(|a| a.parse().ok()).unwrap_or(0), security: get("scy").unwrap_or_else(|| "auto".into()) },
        extra,
        group: String::new(),
        address,
        port,
    }))
}

fn parse_ss(s: &str) -> Result<Profile, LinkError> {
    let rest = &s["ss://".len()..];
    let (main, frag) = rest.split_once('#').map(|(a, b)| (a, Some(b))).unwrap_or((rest, None));
    let (main, query) = main.split_once('?').map(|(a, b)| (a, Some(b))).unwrap_or((main, None));
    let main = main.trim_end_matches('/');
    let (userinfo, hostport) = if let Some((ui, hp)) = main.rsplit_once('@') {
        let ui = pct(ui);
        let decoded = decode_b64(&ui).and_then(|b| String::from_utf8(b).ok()).filter(|d| d.contains(':')).unwrap_or(ui);
        (decoded, hp.to_string())
    } else {
        let decoded = decode_b64(main).and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| LinkError::Malformed("ss body is not base64".into()))?;
        let (ui, hp) = decoded.rsplit_once('@').ok_or_else(|| LinkError::Malformed("ss body has no @".into()))?;
        (ui.to_string(), hp.to_string())
    };
    let (method, password) = userinfo.split_once(':').ok_or(LinkError::Missing("method:password"))?;
    let (host, port) = hostport.rsplit_once(':').ok_or(LinkError::Missing("port"))?;
    let port: u16 = port.parse().map_err(|_| LinkError::Malformed("bad port".into()))?;
    let address = host.trim_matches(|c| c == '[' || c == ']').to_string();
    let mut extra = BTreeMap::new();
    if let Some(q) = query {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                extra.insert(k.to_string(), pct(v));
            }
        }
    }
    Ok(finish(Profile {
        id: String::new(),
        name: frag.map(|f| clean_name(&pct(f))).filter(|s| !s.is_empty()).unwrap_or_else(|| address.clone()),
        transport: Transport::Tcp { header: None, host: None, path: None },
        security: Security::None,
        protocol: Protocol::Shadowsocks { method: method.to_string(), password: password.to_string() },
        extra,
        group: String::new(),
        address,
        port,
    }))
}

/// Splits a port list like "443,20000-30000" out of a link's authority, which a URL parser refuses, and puts the first
/// port in its place. Returns the link unchanged when the port is a single number.
fn split_port_list(s: &str) -> Result<(std::borrow::Cow<'_, str>, Option<String>), LinkError> {
    let Some(start) = s.find("://").map(|i| i + 3) else { return Ok((s.into(), None)) };
    let end = s[start..].find(['/', '?', '#']).map_or(s.len(), |i| start + i);
    let host_start = s[start..end].rfind('@').map_or(start, |i| start + i + 1);
    // An IPv6 address keeps its colons inside brackets, so the port comes after the closing one.
    let after = s[host_start..end].rfind(']').map_or(host_start, |i| host_start + i);
    let Some(colon) = s[after..end].rfind(':').map(|i| after + i) else { return Ok((s.into(), None)) };
    let spec = &s[colon + 1..end];
    if !spec.contains([',', '-']) {
        return Ok((s.into(), None));
    }
    let (list, first) = crate::antifilter::parse_ports(spec).map_err(LinkError::Malformed)?;
    Ok((format!("{}{}{}", &s[..colon + 1], first, &s[end..]).into(), Some(list)))
}

fn parse_hy2(s: &str) -> Result<Profile, LinkError> {
    let normalized = s.replacen("hy2://", "hysteria2://", 1);
    let (normalized, ports) = split_port_list(&normalized)?;
    let mut u = Url::parse(&normalized).map_err(|e| LinkError::Malformed(e.to_string()))?;
    // The one link format with a default port.
    if u.port().is_none() {
        let _ = u.set_port(Some(443));
    }
    let password = if u.password().is_some() { format!("{}:{}", pct(u.username()), pct(u.password().unwrap_or(""))) } else { pct(u.username()) };
    let (address, port) = host_port(&u)?;
    let q = query_map(&u);
    let mut extra = extras(&q);
    // Port hopping: the list from the address wins over an mport= field. Kept tidy, since the id depends on it.
    for k in ["mport", "hop-interval", "mportHopInt"] {
        extra.remove(k);
    }
    let mport = match (ports, nonempty(q.get("mport"))) {
        (Some(list), _) => Some(list),
        (None, Some(m)) => Some(crate::antifilter::parse_ports(&m).map_err(LinkError::Malformed)?.0),
        (None, None) => None,
    };
    if let Some(m) = mport {
        extra.insert("mport".into(), m);
        if let Some((a, b)) = nonempty(q.get("hop-interval")).or_else(|| nonempty(q.get("mportHopInt"))).and_then(|v| crate::antifilter::parse_hop_interval(&v)) {
            extra.insert("hop-interval".into(), if a == b { a.to_string() } else { format!("{a}-{b}") });
        }
    }
    let mut p = Profile {
        id: String::new(),
        name: name_of(&u, &address),
        transport: Transport::Udp,
        security: Security::Tls { sni: nonempty(q.get("sni")), alpn: vec!["h3".into()], fingerprint: None, allow_insecure: truthy(q.get("insecure")) },
        protocol: Protocol::Hysteria2 { password, obfs: nonempty(q.get("obfs")), obfs_password: nonempty(q.get("obfs-password")) },
        extra,
        group: String::new(),
        address,
        port,
    };
    crate::certpin::adopt_hysteria_pin(&mut p);
    Ok(finish(p))
}

fn parse_wg(s: &str) -> Result<Profile, LinkError> {
    let u = Url::parse(&s.replacen("wg://", "wireguard://", 1)).map_err(|e| LinkError::Malformed(e.to_string()))?;
    let secret_key = pct(u.username());
    if secret_key.is_empty() {
        return Err(LinkError::Missing("private key"));
    }
    let (address, port) = host_port(&u)?;
    let q = query_map(&u);
    Ok(finish(Profile {
        id: String::new(),
        name: name_of(&u, &address),
        transport: Transport::Udp,
        security: Security::None,
        protocol: Protocol::Wireguard {
            secret_key,
            peer_public_key: nonempty(q.get("publickey")).ok_or(LinkError::Missing("peer public key"))?,
            address: q.get("address").map(|a| a.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default(),
            reserved: q.get("reserved").and_then(|r| r.split(',').map(|x| x.trim().parse::<u8>().ok()).collect()),
            mtu: q.get("mtu").and_then(|m| m.parse().ok()),
        },
        extra: extras(&q),
        group: String::new(),
        address,
        port,
    }))
}

/// An HTTP proxy written as http://user:pass@host:port#name. Only importers call this: a pasted http:// address is a
/// subscription, never a server.
pub(crate) fn parse_http_proxy(raw: &str) -> Result<Profile, LinkError> {
    parse_proxy(&escape_userinfo(raw.trim()), true)
}

/// SOCKS and HTTP proxies. The sign-in is either user:pass, or base64 of it the way v2rayN writes socks:// links.
fn parse_proxy(s: &str, http: bool) -> Result<Profile, LinkError> {
    let u = Url::parse(s).map_err(|e| LinkError::Malformed(e.to_string()))?;
    let (user, pass) = match (pct(u.username()), u.password().map(pct)) {
        (name, Some(pass)) => (name, Some(pass)),
        (name, None) => match decode_b64(&name).and_then(|b| String::from_utf8(b).ok()).and_then(|d| d.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))) {
            Some((a, b)) => (a, Some(b)),
            None => (name, None),
        },
    };
    let user = Some(user).filter(|x| !x.is_empty());
    let pass = if user.is_some() { pass.filter(|x| !x.is_empty()) } else { None };
    let (address, port) = host_port(&u)?;
    let q = query_map(&u);
    if !matches!(q.get("type").map(String::as_str), None | Some("" | "tcp" | "raw")) {
        return Err(LinkError::Malformed("SOCKS and HTTP proxies run over plain TCP only".into()));
    }
    let security = security_from(&q, &address)?;
    if matches!(security, Security::Reality { .. }) {
        return Err(LinkError::Malformed("SOCKS and HTTP proxies can't use REALITY".into()));
    }
    Ok(finish(Profile {
        id: String::new(),
        name: name_of(&u, &address),
        transport: Transport::Tcp { header: None, host: None, path: None },
        security,
        protocol: if http { Protocol::Http { user, pass } } else { Protocol::Socks { user, pass } },
        extra: extras(&q),
        group: String::new(),
        address,
        port,
    }))
}
