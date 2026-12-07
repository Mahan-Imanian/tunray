// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Clash and Mihomo YAML (a `proxies:` list), as pasted.

use anyhow::{Context, Result};
use serde_json::Value;

use super::Entry;
use super::spec::{Spec, b, header, list, port, s};

pub fn looks_like(text: &str) -> bool {
    text.lines().any(|l| l.trim_start_matches('\u{feff}').starts_with("proxies:"))
}

fn parse_yaml(text: &str) -> Result<Value> {
    let y: yaml_serde::Value = yaml_serde::from_str(text.trim_start_matches('\u{feff}')).context("not valid YAML")?;
    serde_json::to_value(y).context("YAML has values that can't be read")
}

pub fn spec_of(p: &Value) -> std::result::Result<Spec, String> {
    let kind = s(p, "type").to_ascii_lowercase();
    let mut sp = Spec { name: s(p, "name"), server: s(p, "server"), port: port(p, "port"), ..Default::default() };
    match kind.as_str() {
        "vless" => {
            sp.user = s(p, "uuid");
            sp.flow = s(p, "flow");
        }
        "vmess" => {
            sp.user = s(p, "uuid");
            sp.alter_id = s(p, "alterId").parse().unwrap_or(0);
            sp.method = s(p, "cipher");
        }
        "trojan" => sp.user = s(p, "password"),
        "ss" => {
            sp.kind = "ss".into();
            sp.method = s(p, "cipher");
            sp.user = s(p, "password");
            let plugin = s(p, "plugin");
            if !plugin.is_empty() {
                let opts: Vec<String> = p
                    .get("plugin-opts")
                    .and_then(Value::as_object)
                    .map(|o| o.iter().map(|(k, v)| if v.is_string() { format!("{k}={}", v.as_str().unwrap_or_default()) } else { format!("{k}={v}") }).collect())
                    .unwrap_or_default();
                sp.plugin = std::iter::once(plugin).chain(opts).collect::<Vec<_>>().join(";");
            }
            return Ok(sp);
        }
        "hysteria2" | "hy2" => {
            sp.kind = "hysteria2".into();
            sp.user = s(p, "password");
            sp.sni = s(p, "sni");
            sp.insecure = b(p, "skip-cert-verify");
            sp.obfs = s(p, "obfs");
            sp.obfs_password = s(p, "obfs-password");
            return Ok(sp);
        }
        "socks5" | "http" => {
            sp.kind = if kind == "http" { "http".into() } else { "socks".into() };
            sp.user = s(p, "username");
            sp.pass = s(p, "password");
            if b(p, "tls") {
                sp.security = "tls".into();
                sp.sni = s(p, "sni");
                sp.fp = s(p, "client-fingerprint");
                sp.insecure = b(p, "skip-cert-verify");
            }
            return Ok(sp);
        }
        "" => return Err("proxy has no type".into()),
        other => return Err(format!("{other} proxies are not supported yet")),
    }
    sp.kind = kind.clone();
    let reality = p.get("reality-opts").filter(|r| r.is_object());
    let tls = kind == "trojan" || b(p, "tls") || reality.is_some();
    if tls {
        sp.security = "tls".into();
        sp.sni = s(p, "servername");
        if sp.sni.is_empty() {
            sp.sni = s(p, "sni");
        }
        sp.fp = s(p, "client-fingerprint");
        sp.alpn = list(p, "alpn");
        sp.insecure = b(p, "skip-cert-verify");
        if let Some(r) = reality {
            sp.security = "reality".into();
            sp.pbk = s(r, "public-key");
            sp.sid = s(r, "short-id");
        }
    } else {
        sp.security = "none".into();
    }
    sp.net = s(p, "network");
    match sp.net.as_str() {
        "ws" | "httpupgrade" => {
            if let Some(o) = p.get("ws-opts") {
                sp.path = s(o, "path");
                sp.host = o.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
                if b(o, "v2ray-http-upgrade") {
                    sp.net = "httpupgrade".into();
                }
            }
        }
        "grpc" => {
            if let Some(o) = p.get("grpc-opts") {
                sp.service_name = s(o, "grpc-service-name");
            }
        }
        "xhttp" | "splithttp" => {
            sp.net = "xhttp".into();
            if let Some(o) = p.get("xhttp-opts") {
                sp.path = s(o, "path");
                sp.host = s(o, "host");
                sp.mode = s(o, "mode");
            }
        }
        "http" => {
            sp.net = "tcp".into();
            sp.header_type = "http".into();
            if let Some(o) = p.get("http-opts") {
                sp.path = list(o, "path").into_iter().next().unwrap_or_default();
                sp.host = o.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
            }
        }
        "h2" => {
            if let Some(o) = p.get("h2-opts") {
                sp.path = s(o, "path");
                sp.host = list(o, "host").into_iter().next().unwrap_or_default();
            }
        }
        _ => {}
    }
    Ok(sp)
}

pub fn entries_from_value(v: &Value, group: &str) -> Vec<Entry> {
    let Some(proxies) = v.get("proxies").and_then(Value::as_array) else { return Vec::new() };
    proxies.iter().map(|p| Entry::from_spec(spec_of(p), group)).collect()
}

pub fn entries_from_text(text: &str, group: &str) -> Result<Vec<Entry>> {
    Ok(entries_from_value(&parse_yaml(text)?, group))
}
