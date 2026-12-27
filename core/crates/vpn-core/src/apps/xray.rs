// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Xray JSON configs, as pasted, picked as a file or served by a subscription: one config, an array of configs, or
//! a single outbound. Each server outbound becomes one server. What a server can't keep is reported in the notes.

use serde_json::Value;

use super::spec::{Spec, b, header, list, port, s};
use super::{Entry, report_from};
use crate::parse::ImportReport;

/// Outbound protocols that route traffic but are not servers. They are left out quietly.
const NOT_SERVERS: &[&str] = &["freedom", "blackhole", "dns", "loopback"];

fn protocol(o: &Value) -> Option<&str> {
    o.get("protocol").and_then(Value::as_str)
}

fn is_config(v: &Value) -> bool {
    v.get("outbounds").and_then(Value::as_array).is_some_and(|obs| obs.iter().any(|o| protocol(o).is_some()))
}

fn is_outbound(v: &Value) -> bool {
    protocol(v).is_some() && v.get("settings").is_some_and(Value::is_object)
}

/// A config, an array holding at least one config, or one outbound. sing-box configs name the kind in "type" and
/// don't match.
pub fn looks_like(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.iter().any(is_config),
        Value::Object(_) => is_config(v) || is_outbound(v),
        _ => false,
    }
}

pub fn report(v: &Value, group: &str) -> ImportReport {
    let mut notes = Vec::new();
    let mut r = report_from(entries(v, group, &mut notes), "Xray");
    r.notes = notes;
    r
}

pub fn entries(v: &Value, group: &str, notes: &mut Vec<String>) -> Vec<Entry> {
    let configs: Vec<Value> = match v {
        Value::Array(a) => a.iter().filter(|c| is_config(c)).cloned().collect(),
        _ if is_config(v) => vec![v.clone()],
        _ => vec![serde_json::json!({ "outbounds": [v] })],
    };
    let mut out = Vec::new();
    for c in &configs {
        let remarks = s(c, "remarks");
        let Some(obs) = c.get("outbounds").and_then(Value::as_array) else { continue };
        let servers: Vec<&Value> = obs.iter().filter(|o| !NOT_SERVERS.contains(&protocol(o).unwrap_or_default().to_ascii_lowercase().as_str())).collect();
        for o in &servers {
            // v2rayN and most panels tag every server "proxy", which says nothing, so the address names it instead.
            let tag = Some(s(o, "tag")).filter(|t| !t.eq_ignore_ascii_case("proxy")).unwrap_or_default();
            let name = match (remarks.is_empty(), tag.is_empty()) {
                (false, true) => remarks.clone(),
                (false, false) if servers.len() == 1 => remarks.clone(),
                (false, false) => format!("{remarks} {tag}"),
                _ => tag,
            };
            note_dropped(o, obs, &name, notes);
            out.push(Entry::from_spec(spec_of(o, name), group));
        }
    }
    let mut seen = std::collections::HashSet::new();
    notes.retain(|n| seen.insert(n.clone()));
    out
}

/// Parts of an outbound a server can't keep: a TLS fragment done by a chained `freedom` outbound, which the engine
/// adds by itself when the split is on, and a chain through another outbound. A fragment mask on the outbound itself
/// is kept with the server.
fn note_dropped(o: &Value, obs: &[Value], name: &str, notes: &mut Vec<String>) {
    let label = if name.is_empty() { s(o, "protocol") } else { name.to_string() };
    let fragment_note = format!("the TLS fragment of “{label}”. Turn on Split the TLS hello in Settings, under Censorship, to split its hello");
    let st = o.get("streamSettings");
    let own_fragment = st.and_then(|st| st.pointer("/finalmask/tcp")).and_then(Value::as_array).is_some_and(|m| m.iter().any(|x| s(x, "type") == "fragment"));
    let dialer = st.and_then(|st| st.get("sockopt")).map(|so| s(so, "dialerProxy")).unwrap_or_default();
    if dialer.is_empty() {
        return;
    }
    let target = obs.iter().find(|x| s(x, "tag") == dialer);
    let fragment = target.is_some_and(|t| protocol(t) == Some("freedom") && t.pointer("/settings/fragment").is_some_and(|f| !f.is_null()));
    if fragment {
        if !own_fragment {
            notes.push(fragment_note);
        }
    } else {
        notes.push(format!("the chain of “{label}” through “{dialer}”. TunRay connects to that server directly"));
    }
}

/// The server block of an outbound: the first of `vnext` or `servers`, or the settings themselves in Xray's newer flat
/// form.
fn server_of(settings: &Value) -> &Value {
    settings.get("vnext").or_else(|| settings.get("servers")).and_then(Value::as_array).and_then(|a| a.first()).unwrap_or(settings)
}

/// The first user of a server block, or the block itself in the flat form.
fn user_of(server: &Value) -> &Value {
    server.get("users").and_then(Value::as_array).and_then(|a| a.first()).unwrap_or(server)
}

/// "host:port" or "[v6]:port".
fn endpoint(e: &str) -> Option<(String, u16)> {
    let (host, port) = match e.strip_prefix('[') {
        Some(rest) => rest.split_once("]:")?,
        None => e.rsplit_once(':')?,
    };
    Some((host.to_string(), port.parse().ok()?))
}

pub fn spec_of(o: &Value, name: String) -> Result<Spec, String> {
    let kind = s(o, "protocol").to_ascii_lowercase();
    let empty = Value::Object(Default::default());
    let settings = o.get("settings").unwrap_or(&empty);
    let srv = server_of(settings);
    let mut sp = Spec { name, server: s(srv, "address"), port: port(srv, "port"), ..Default::default() };
    match kind.as_str() {
        "vless" => {
            let u = user_of(srv);
            sp.user = s(u, "id");
            sp.flow = s(u, "flow");
            sp.encryption = s(u, "encryption");
        }
        "vmess" => {
            let u = user_of(srv);
            sp.user = s(u, "id");
            sp.alter_id = s(u, "alterId").parse().unwrap_or(0);
            sp.method = s(u, "security");
        }
        "trojan" => sp.user = s(srv, "password"),
        "shadowsocks" => {
            sp.method = s(srv, "method");
            sp.user = s(srv, "password");
        }
        "socks" | "http" => {
            let u = user_of(srv);
            sp.user = s(u, "user");
            sp.pass = s(u, "pass");
        }
        "hysteria" => {
            if !matches!(s(settings, "version").as_str(), "" | "2") {
                return Err("only Hysteria version 2 is supported".into());
            }
            sp.server = s(settings, "address");
            sp.port = port(settings, "port");
        }
        "wireguard" => {
            let peer = settings.get("peers").and_then(Value::as_array).and_then(|a| a.first()).ok_or("WireGuard outbound has no peer")?;
            let (host, p) = endpoint(&s(peer, "endpoint")).ok_or("WireGuard peer has no endpoint")?;
            sp.server = host;
            sp.port = p;
            sp.user = s(settings, "secretKey");
            sp.extra.push(("publickey".into(), s(peer, "publicKey")));
            sp.extra.push(("address".into(), list(settings, "address").join(",")));
            if let Some(r) = settings.get("reserved").and_then(Value::as_array).filter(|r| !r.is_empty()) {
                sp.extra.push(("reserved".into(), r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")));
            }
            sp.extra.push(("mtu".into(), s(settings, "mtu")));
        }
        "" => return Err("outbound has no protocol".into()),
        other => return Err(format!("{other} outbounds are not supported yet")),
    }
    sp.kind = match kind.as_str() {
        "shadowsocks" => "ss".into(),
        "hysteria" => "hysteria2".into(),
        _ => kind.clone(),
    };
    if let Some(st) = o.get("streamSettings") {
        stream(&mut sp, st);
    } else if kind == "trojan" {
        sp.security = "none".into();
    }
    Ok(sp)
}

fn first_header(v: Option<&Value>, name: &str) -> String {
    v.map(|h| header(h, name)).unwrap_or_default()
}

fn stream(sp: &mut Spec, st: &Value) {
    let net = s(st, "network").to_ascii_lowercase();
    sp.net = match net.as_str() {
        "" | "raw" | "tcp" => "tcp".into(),
        "splithttp" => "xhttp".into(),
        "mkcp" => "kcp".into(),
        other => other.to_string(),
    };
    match sp.net.as_str() {
        "tcp" => {
            let hdr = st.get("rawSettings").or_else(|| st.get("tcpSettings")).and_then(|r| r.get("header"));
            if let Some(h) = hdr.filter(|h| s(h, "type") == "http") {
                sp.header_type = "http".into();
                let req = h.get("request");
                sp.path = req.map(|r| list(r, "path")).and_then(|p| p.into_iter().next()).unwrap_or_default();
                sp.host = first_header(req.and_then(|r| r.get("headers")), "Host");
            }
        }
        "ws" | "httpupgrade" => {
            if let Some(w) = st.get("wsSettings").or_else(|| st.get("httpupgradeSettings")) {
                sp.path = s(w, "path");
                sp.host = s(w, "host");
                if sp.host.is_empty() {
                    sp.host = first_header(w.get("headers"), "Host");
                }
            }
        }
        "grpc" => {
            if let Some(g) = st.get("grpcSettings") {
                sp.service_name = s(g, "serviceName");
                sp.authority = s(g, "authority");
                if b(g, "multiMode") {
                    sp.mode = "multi".into();
                }
            }
        }
        "xhttp" => {
            if let Some(x) = st.get("xhttpSettings").or_else(|| st.get("splithttpSettings")) {
                sp.path = s(x, "path");
                sp.host = s(x, "host");
                sp.mode = s(x, "mode");
                if let Some(e) = x.get("extra").filter(|e| e.as_object().is_some_and(|m| !m.is_empty())) {
                    sp.xhttp_extra = e.to_string();
                }
            }
        }
        "kcp" => {
            if let Some(k) = st.get("kcpSettings") {
                sp.seed = s(k, "seed");
                sp.header_type = k.get("header").map(|h| s(h, "type")).filter(|t| t != "none").unwrap_or_default();
            }
            // Current Xray keeps both as masks.
            for set in st.pointer("/finalmask/udp").and_then(Value::as_array).into_iter().flatten().filter(|m| s(m, "type") == "mkcp-legacy").filter_map(|m| m.get("settings")) {
                match s(set, "header").as_str() {
                    "" => sp.seed = s(set, "value"),
                    "wechat" => sp.header_type = "wechat-video".into(),
                    h => sp.header_type = h.into(),
                }
            }
        }
        "hysteria" => {
            if let Some(h) = st.get("hysteriaSettings") {
                sp.user = s(h, "auth");
            }
            for m in st.pointer("/finalmask/udp").and_then(Value::as_array).into_iter().flatten() {
                let set = m.get("settings");
                match s(m, "type").as_str() {
                    "salamander" => {
                        sp.obfs = "salamander".into();
                        sp.obfs_password = set.map(|x| s(x, "password")).unwrap_or_default();
                        // A packet size range turns it into gecko.
                        if let Some((min, max)) = set.map(|x| s(x, "packetSize")).as_deref().and_then(|v| v.split_once('-')) {
                            sp.obfs = "gecko".into();
                            sp.extra.push(("minPacketSize".into(), min.into()));
                            sp.extra.push(("maxPacketSize".into(), max.into()));
                        }
                    }
                    "udphop" => {
                        let ports = set.map(|x| s(x, "remotePorts")).unwrap_or_default();
                        if !ports.is_empty() {
                            sp.extra.push(("mport".into(), ports));
                            sp.extra.push(("hop-interval".into(), set.map(|x| s(x, "interval")).unwrap_or_default()));
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    sp.security = match s(st, "security").to_ascii_lowercase().as_str() {
        "" | "none" => "none".into(),
        other => other.to_string(),
    };
    if let Some(t) = st.get("tlsSettings").filter(|_| sp.security == "tls") {
        sp.sni = s(t, "serverName");
        sp.alpn = list(t, "alpn");
        sp.fp = s(t, "fingerprint");
        sp.insecure = b(t, "allowInsecure");
        for (field, key) in [("pinnedPeerCertSha256", "pcs"), ("verifyPeerCertByName", "vcn"), ("echConfigList", "ech"), ("cipherSuites", "cs"), ("curvePreferences", "cp")] {
            let v = list(t, field).join(",");
            if !v.is_empty() {
                sp.extra.push((key.into(), v));
            }
        }
    }
    // TCP splits travel as PattN's "fm" field. Which of them Xray may get is decided when the config is built.
    if let Some(tcp) = st.pointer("/finalmask/tcp").filter(|t| t.as_array().is_some_and(|a| !a.is_empty())) {
        sp.extra.push(("fm".into(), serde_json::json!({ "tcp": tcp }).to_string()));
    }
    if let Some(r) = st.get("realitySettings").filter(|_| sp.security == "reality") {
        sp.sni = s(r, "serverName");
        sp.fp = s(r, "fingerprint");
        sp.pbk = s(r, "publicKey");
        if sp.pbk.is_empty() {
            sp.pbk = s(r, "password");
        }
        sp.sid = s(r, "shortId");
        sp.spx = s(r, "spiderX");
        sp.pqv = s(r, "mldsa65Verify");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_split_host_and_port() {
        assert_eq!(endpoint("203.0.113.1:51820"), Some(("203.0.113.1".into(), 51820)));
        assert_eq!(endpoint("[2001:db8::1]:443"), Some(("2001:db8::1".into(), 443)));
        assert_eq!(endpoint("wg.example.com:2408"), Some(("wg.example.com".into(), 2408)));
        assert_eq!(endpoint("no-port"), None);
    }

    #[test]
    fn sing_box_configs_are_not_xray() {
        let v = serde_json::json!({ "outbounds": [{ "type": "vless", "server": "a", "server_port": 1 }] });
        assert!(!looks_like(&v));
        assert!(looks_like(&serde_json::json!([{ "outbounds": [{ "protocol": "freedom" }] }])));
        assert!(looks_like(&serde_json::json!({ "protocol": "trojan", "settings": {} })));
        assert!(!looks_like(&serde_json::json!([1, 2])));
    }
}
