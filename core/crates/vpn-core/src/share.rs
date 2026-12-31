// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Share links written from a saved server, in the forms other clients read: vless, vmess (v2rayN JSON), trojan, ss
//! (SIP002), hysteria2, wireguard and socks (v2rayN). `parse::parse_link` reads every one of them back to the same server.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value, json};

use crate::model::{Profile, Protocol, Security, Transport};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ShareError {
    #[error("{0} servers can't be shared as a link")]
    Unsupported(&'static str),
}

/// Everything but the unreserved characters is escaped, so any client's decoder gets the value back.
const ESCAPE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

fn enc(s: &str) -> String {
    utf8_percent_encode(s, ESCAPE).to_string()
}

fn host(address: &str) -> String {
    if address.contains(':') { format!("[{address}]") } else { address.to_string() }
}

/// Query fields in a fixed order, with the server's unknown fields after them.
struct Query(Vec<(String, String)>);

impl Query {
    fn new() -> Self {
        Query(Vec::new())
    }
    fn set(&mut self, k: &str, v: impl Into<String>) {
        self.0.push((k.to_string(), v.into()));
    }
    fn opt(&mut self, k: &str, v: &Option<String>) {
        if let Some(v) = v.as_ref().filter(|v| !v.is_empty()) {
            self.set(k, v.clone());
        }
    }
    fn extra(&mut self, extra: &BTreeMap<String, String>) {
        for (k, v) in extra {
            // An entry server is this PC's own setting, never part of the server.
            if !crate::chain::is_ours(k) && k != crate::certpin::USER_PIN && !self.0.iter().any(|(have, _)| have == k) {
                self.set(k, v.clone());
            }
        }
    }
    fn render(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let pairs: Vec<String> = self.0.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect();
        format!("?{}", pairs.join("&"))
    }
}

fn transport_query(q: &mut Query, t: &Transport) -> Result<(), ShareError> {
    match t {
        Transport::Tcp { header, host, path } => {
            q.set("type", "tcp");
            q.opt("headerType", header);
            q.opt("host", host);
            q.opt("path", path);
        }
        Transport::Ws { path, host } => {
            q.set("type", "ws");
            q.set("path", path.clone());
            q.opt("host", host);
        }
        Transport::Grpc { service_name, multi, authority } => {
            q.set("type", "grpc");
            q.set("serviceName", service_name.clone());
            if *multi {
                q.set("mode", "multi");
            }
            q.opt("authority", authority);
        }
        Transport::Xhttp { path, host, mode, extra } => {
            q.set("type", "xhttp");
            q.set("path", path.clone());
            q.opt("host", host);
            q.opt("mode", mode);
            if let Some(e) = extra {
                q.set("extra", e.to_string());
            }
        }
        Transport::HttpUpgrade { path, host } => {
            q.set("type", "httpupgrade");
            q.set("path", path.clone());
            q.opt("host", host);
        }
        Transport::Kcp { seed, header } => {
            q.set("type", "kcp");
            q.opt("seed", seed);
            q.opt("headerType", header);
        }
        Transport::Udp => return Err(ShareError::Unsupported("UDP-transport")),
    }
    Ok(())
}

fn security_query(q: &mut Query, s: &Security) {
    match s {
        Security::None => q.set("security", "none"),
        Security::Tls { sni, alpn, fingerprint, allow_insecure } => {
            q.set("security", "tls");
            q.opt("sni", sni);
            if !alpn.is_empty() {
                q.set("alpn", alpn.join(","));
            }
            q.opt("fp", fingerprint);
            if *allow_insecure {
                q.set("allowInsecure", "1");
            }
        }
        Security::Reality { sni, fingerprint, public_key, short_id, spider_x, mldsa65_verify } => {
            q.set("security", "reality");
            q.set("sni", sni.clone());
            q.set("fp", fingerprint.clone());
            q.set("pbk", public_key.clone());
            if !short_id.is_empty() {
                q.set("sid", short_id.clone());
            }
            q.opt("spx", spider_x);
            q.opt("pqv", mldsa65_verify);
        }
    }
}

fn url_link(scheme: &str, user: &str, p: &Profile, q: &Query) -> String {
    format!("{scheme}://{}@{}:{}{}#{}", enc(user), host(&p.address), p.port, q.render(), enc(&p.name))
}

/// The server as one share link, with its name as the link's name.
pub fn to_link(p: &Profile) -> Result<String, ShareError> {
    match &p.protocol {
        Protocol::Vless { id, flow, encryption } => {
            let mut q = Query::new();
            q.set("encryption", encryption.clone());
            q.opt("flow", flow);
            transport_query(&mut q, &p.transport)?;
            security_query(&mut q, &p.security);
            q.extra(&p.extra);
            Ok(url_link("vless", id, p, &q))
        }
        Protocol::Trojan { password } => {
            let mut q = Query::new();
            transport_query(&mut q, &p.transport)?;
            // Without a security field, trojan:// means TLS, so "none" is always written out.
            security_query(&mut q, &p.security);
            q.extra(&p.extra);
            Ok(url_link("trojan", password, p, &q))
        }
        Protocol::Vmess { id, alter_id, security } => vmess(p, id, *alter_id, security),
        Protocol::Shadowsocks { method, password } => {
            let user = URL_SAFE_NO_PAD.encode(format!("{method}:{password}"));
            let mut q = Query::new();
            q.extra(&p.extra);
            let query = q.render();
            let slash = if query.is_empty() { "" } else { "/" };
            Ok(format!("ss://{user}@{}:{}{slash}{query}#{}", host(&p.address), p.port, enc(&p.name)))
        }
        Protocol::Hysteria2 { password, obfs, obfs_password } => {
            let mut q = Query::new();
            if let Security::Tls { sni, allow_insecure, .. } = &p.security {
                q.opt("sni", sni);
                if *allow_insecure {
                    q.set("insecure", "1");
                }
            }
            q.opt("obfs", obfs);
            q.opt("obfs-password", obfs_password);
            // The port list goes in a field, not the address, so the server's own port is kept as it is.
            if let Some(m) = p.extra.get("mport").filter(|m| !m.is_empty()) {
                q.set("mport", m.clone());
                if let Some(h) = p.extra.get("hop-interval").filter(|h| !h.is_empty()) {
                    q.set("hop-interval", h.clone());
                }
            }
            let rest: BTreeMap<String, String> = p.extra.iter().filter(|(k, _)| k.as_str() != "mport" && k.as_str() != "hop-interval").map(|(k, v)| (k.clone(), v.clone())).collect();
            q.extra(&rest);
            Ok(url_link("hysteria2", password, p, &q))
        }
        Protocol::Wireguard { secret_key, peer_public_key, address, reserved, mtu } => {
            let mut q = Query::new();
            q.set("publickey", peer_public_key.clone());
            if !address.is_empty() {
                q.set("address", address.join(","));
            }
            if let Some(r) = reserved {
                q.set("reserved", r.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
            }
            if let Some(m) = mtu {
                q.set("mtu", m.to_string());
            }
            q.extra(&p.extra);
            Ok(url_link("wireguard", secret_key, p, &q))
        }
        Protocol::Socks { user, pass } => {
            let mut q = Query::new();
            // The v2rayN form has no security field, so only TLS is written out.
            if matches!(p.security, Security::Tls { .. }) {
                security_query(&mut q, &p.security);
            }
            q.extra(&p.extra);
            let pass = pass.as_deref().unwrap_or_default();
            let auth = match user {
                // A colon in the user name would split the base64 form in the wrong place, so that one is written plain.
                Some(u) if u.contains(':') => format!("{}:{}@", enc(u), enc(pass)),
                Some(u) => format!("{}@", URL_SAFE_NO_PAD.encode(format!("{u}:{pass}"))),
                None => String::new(),
            };
            Ok(format!("socks://{auth}{}:{}{}#{}", host(&p.address), p.port, q.render(), enc(&p.name)))
        }
        // An http:// address is a subscription everywhere, so an HTTP proxy has no link that reads back as one.
        Protocol::Http { .. } => Err(ShareError::Unsupported("HTTP proxy")),
        Protocol::OpenVpn { .. } => Err(ShareError::Unsupported("OpenVPN")),
        // No client reads WARP MASQUE from a link, and its key is this device's own.
        Protocol::Masque { .. } => Err(ShareError::Unsupported("WARP MASQUE")),
    }
}

/// The v2rayN form: base64 of a JSON object. gRPC and XHTTP keep their mode in "type", and mKCP its seed in "path",
/// the way v2rayN writes them.
fn vmess(p: &Profile, id: &str, alter_id: u32, cipher: &str) -> Result<String, ShareError> {
    let mut o = Map::new();
    o.insert("v".into(), json!("2"));
    o.insert("ps".into(), json!(p.name));
    o.insert("add".into(), json!(p.address));
    o.insert("port".into(), json!(p.port.to_string()));
    o.insert("id".into(), json!(id));
    o.insert("aid".into(), json!(alter_id.to_string()));
    o.insert("scy".into(), json!(cipher));
    fn put(o: &mut Map<String, Value>, k: &str, v: &Option<String>) {
        if let Some(v) = v.as_ref().filter(|v| !v.is_empty()) {
            o.insert(k.into(), json!(v));
        }
    }
    let (net, kind) = match &p.transport {
        Transport::Tcp { header, host, path } => {
            put(&mut o, "host", host);
            put(&mut o, "path", path);
            ("tcp", header.clone().unwrap_or_else(|| "none".into()))
        }
        Transport::Ws { path, host } => {
            put(&mut o, "host", host);
            put(&mut o, "path", &Some(path.clone()));
            ("ws", "none".into())
        }
        Transport::Grpc { service_name, multi, authority } => {
            put(&mut o, "path", &Some(service_name.clone()));
            put(&mut o, "authority", authority);
            ("grpc", if *multi { "multi" } else { "gun" }.into())
        }
        Transport::Xhttp { path, host, mode, extra } => {
            put(&mut o, "host", host);
            put(&mut o, "path", &Some(path.clone()));
            if let Some(e) = extra {
                o.insert("extra".into(), e.clone());
            }
            ("xhttp", mode.clone().unwrap_or_default())
        }
        Transport::HttpUpgrade { path, host } => {
            put(&mut o, "host", host);
            put(&mut o, "path", &Some(path.clone()));
            ("httpupgrade", "none".into())
        }
        Transport::Kcp { seed, header } => {
            put(&mut o, "path", seed);
            // An mKCP "none" header reads back as one, so a server without a header leaves the field empty.
            ("kcp", header.clone().unwrap_or_default())
        }
        Transport::Udp => return Err(ShareError::Unsupported("UDP-transport VMess")),
    };
    o.insert("net".into(), json!(net));
    o.insert("type".into(), json!(kind));
    match &p.security {
        Security::None => {
            o.insert("tls".into(), json!(""));
        }
        Security::Tls { sni, alpn, fingerprint, allow_insecure } => {
            o.insert("tls".into(), json!("tls"));
            if let Some(s) = sni.as_ref().filter(|s| !s.is_empty()) {
                o.insert("sni".into(), json!(s));
            }
            if !alpn.is_empty() {
                o.insert("alpn".into(), json!(alpn.join(",")));
            }
            if let Some(f) = fingerprint.as_ref().filter(|f| !f.is_empty()) {
                o.insert("fp".into(), json!(f));
            }
            if *allow_insecure {
                o.insert("allowInsecure".into(), json!("1"));
            }
        }
        Security::Reality { .. } => return Err(ShareError::Unsupported("VMess with REALITY")),
    }
    for (k, v) in &p.extra {
        if !o.contains_key(k) && !crate::chain::is_ours(k) && k != crate::certpin::USER_PIN {
            // Fields saved as JSON text (numbers, objects) go back as JSON, anything else as a string.
            let val = match serde_json::from_str::<Value>(v) {
                Ok(Value::String(s)) => Value::String(s),
                Ok(other) => other,
                Err(_) => Value::String(v.clone()),
            };
            o.insert(k.clone(), val);
        }
    }
    let body = serde_json::to_string(&Value::Object(o)).unwrap_or_default();
    Ok(format!("vmess://{}", STANDARD.encode(body)))
}

/// Links for many servers, in order, as (name, link), with the names of those that can't be shared.
pub fn to_links<'a>(profiles: impl IntoIterator<Item = &'a Profile>) -> (Vec<(String, String)>, Vec<String>) {
    let mut links = Vec::new();
    let mut skipped = Vec::new();
    for p in profiles {
        match to_link(p) {
            Ok(l) => links.push((p.name.clone(), l)),
            Err(_) => skipped.push(p.name.clone()),
        }
    }
    (links, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_keeps_unreserved_characters_only() {
        assert_eq!(enc("a-b.c_d~e"), "a-b.c_d~e");
        assert_eq!(enc("p@ss:w/rd+=?#&"), "p%40ss%3Aw%2Frd%2B%3D%3F%23%26");
        assert_eq!(enc("Tehran سرور"), "Tehran%20%D8%B3%D8%B1%D9%88%D8%B1");
    }

    #[test]
    fn ipv6_addresses_get_brackets() {
        assert_eq!(host("2001:db8::1"), "[2001:db8::1]");
        assert_eq!(host("example.com"), "example.com");
    }
}
