// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! sing-box configs (an `outbounds` array), as pasted.

use serde_json::Value;

use super::Entry;
use super::spec::{Spec, b, header, list, port, s};

/// Outbound types that route traffic but are not servers. They are left out quietly.
const NOT_SERVERS: &[&str] = &["selector", "urltest", "direct", "block", "dns", "loadbalance", "fallback"];

/// Ok(None) for selectors and other non-server outbounds.
pub fn spec_of(o: &Value) -> std::result::Result<Option<Spec>, String> {
    let kind = s(o, "type").to_ascii_lowercase();
    if NOT_SERVERS.contains(&kind.as_str()) {
        return Ok(None);
    }
    let mut sp = Spec { name: s(o, "tag"), server: s(o, "server"), port: port(o, "server_port"), ..Default::default() };
    match kind.as_str() {
        "vless" => {
            sp.user = s(o, "uuid");
            sp.flow = s(o, "flow");
        }
        "vmess" => {
            sp.user = s(o, "uuid");
            sp.method = s(o, "security");
            sp.alter_id = s(o, "alter_id").parse().unwrap_or(0);
        }
        "trojan" | "hysteria2" => sp.user = s(o, "password"),
        "shadowsocks" => {
            sp.method = s(o, "method");
            sp.user = s(o, "password");
            let plugin = s(o, "plugin");
            let opts = s(o, "plugin_opts");
            sp.plugin = if opts.is_empty() { plugin } else { format!("{plugin};{opts}") };
        }
        "socks" | "http" => {
            if kind == "socks" && !matches!(s(o, "version").as_str(), "" | "5") {
                return Err("only SOCKS5 proxies are supported".into());
            }
            sp.user = s(o, "username");
            sp.pass = s(o, "password");
        }
        "" => return Err("outbound has no type".into()),
        other => return Err(format!("{other} outbounds are not supported yet")),
    }
    sp.kind = if kind == "shadowsocks" { "ss".into() } else { kind.clone() };
    let tls = o.get("tls").filter(|t| b(t, "enabled"));
    if let Some(t) = tls {
        sp.security = "tls".into();
        sp.sni = s(t, "server_name");
        sp.insecure = b(t, "insecure");
        sp.alpn = list(t, "alpn");
        if let Some(u) = t.get("utls").filter(|u| b(u, "enabled")) {
            sp.fp = s(u, "fingerprint");
        }
        if let Some(r) = t.get("reality").filter(|r| b(r, "enabled")) {
            sp.security = "reality".into();
            sp.pbk = s(r, "public_key");
            sp.sid = s(r, "short_id");
        }
    } else {
        sp.security = "none".into();
    }
    if kind == "hysteria2"
        && let Some(ob) = o.get("obfs")
    {
        sp.obfs = s(ob, "type");
        sp.obfs_password = s(ob, "password");
    }
    if let Some(tr) = o.get("transport") {
        sp.net = s(tr, "type");
        sp.path = s(tr, "path");
        sp.service_name = s(tr, "service_name");
        sp.host = tr.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
        if sp.host.is_empty() {
            sp.host = match tr.get("host") {
                Some(Value::Array(a)) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(),
                Some(Value::String(h)) => h.clone(),
                _ => String::new(),
            };
        }
        if sp.net == "http" && tls.is_none() {
            // Plain HTTP transport is the TCP header obfuscation in Xray terms.
            sp.net = "tcp".into();
            sp.header_type = "http".into();
        }
    }
    Ok(Some(sp))
}

pub fn entries(config: &Value, group: &str) -> Vec<Entry> {
    let Some(obs) = config.get("outbounds").and_then(Value::as_array) else { return Vec::new() };
    obs.iter()
        .filter_map(|o| match spec_of(o) {
            Ok(None) => None,
            Ok(Some(sp)) => Some(Entry::from_spec(Ok(sp), group)),
            Err(e) => Some(Entry::new(Err(e), group)),
        })
        .collect()
}
