// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::Value;
use url::form_urlencoded;

/// Normalised outbound from another app, so the link parser stays the only place that understands protocols.
#[derive(Debug, Default, Clone)]
pub struct Spec {
    /// vless, vmess, trojan, ss, hysteria2, wireguard, socks or http.
    pub kind: String,
    pub name: String,
    pub server: String,
    pub port: u16,
    /// UUID or password.
    pub user: String,
    /// Shadowsocks method or VMess cipher.
    pub method: String,
    pub alter_id: u32,
    pub flow: String,
    pub net: String,
    pub host: String,
    pub path: String,
    pub service_name: String,
    pub mode: String,
    pub header_type: String,
    pub xhttp_extra: String,
    /// none, tls or reality.
    pub security: String,
    pub sni: String,
    pub fp: String,
    pub alpn: Vec<String>,
    pub pbk: String,
    pub sid: String,
    pub spx: String,
    pub insecure: bool,
    pub obfs: String,
    pub obfs_password: String,
    pub plugin: String,
    /// SOCKS and HTTP proxy password. `user` holds the user name.
    pub pass: String,
    /// VLESS encryption. Empty means "none".
    pub encryption: String,
    /// mKCP seed.
    pub seed: String,
    /// gRPC authority.
    pub authority: String,
    /// REALITY post-quantum verify key.
    pub pqv: String,
    /// More link fields, written after the known ones: certificate pins, and WireGuard's keys and addresses.
    pub extra: Vec<(String, String)>,
}

fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn host_part(addr: &str) -> String {
    if addr.contains(':') && !addr.starts_with('[') { format!("[{addr}]") } else { addr.to_string() }
}

fn put(q: &mut form_urlencoded::Serializer<String>, k: &str, v: &str) {
    if !v.is_empty() {
        q.append_pair(k, v);
    }
}

impl Spec {
    fn net(&self) -> &str {
        match self.net.as_str() {
            "" | "raw" => "tcp",
            n => n,
        }
    }

    fn stream_query(&self, q: &mut form_urlencoded::Serializer<String>) {
        let net = self.net();
        q.append_pair("type", net);
        q.append_pair("security", if self.security.is_empty() { "none" } else { &self.security });
        put(q, "sni", &self.sni);
        put(q, "fp", &self.fp);
        put(q, "alpn", &self.alpn.join(","));
        put(q, "pbk", &self.pbk);
        put(q, "sid", &self.sid);
        put(q, "spx", &self.spx);
        if self.insecure {
            q.append_pair("allowInsecure", "1");
        }
        put(q, "host", &self.host);
        if net == "grpc" {
            put(q, "serviceName", if self.service_name.is_empty() { &self.path } else { &self.service_name });
        } else {
            put(q, "path", &self.path);
        }
        put(q, "mode", &self.mode);
        if self.header_type != "none" {
            put(q, "headerType", &self.header_type);
        }
        put(q, "extra", &self.xhttp_extra);
        put(q, "seed", &self.seed);
        put(q, "authority", &self.authority);
        put(q, "pqv", &self.pqv);
    }

    fn extra_query(&self, q: &mut form_urlencoded::Serializer<String>) {
        for (k, v) in &self.extra {
            put(q, k, v);
        }
    }

    /// The server as an import entry. HTTP proxies have no share link (http:// is a subscription), so they're
    /// read straight from the link form only importers accept.
    pub fn item(&self) -> Result<super::Item, String> {
        if self.kind != "http" {
            return self.to_link().map(super::Item::Link);
        }
        let link = self.proxy_link("http")?;
        crate::parse::parse_http_proxy(&link).map(|p| super::Item::Profile(Box::new(p))).map_err(|e| e.to_string())
    }

    fn proxy_link(&self, scheme: &str) -> Result<String, String> {
        self.check()?;
        // The proxy link has no transport field, so a proxy over another transport would quietly lose it.
        if self.net() != "tcp" || !matches!(self.header_type.as_str(), "" | "none") {
            return Err(format!("{scheme} proxies over {} aren't supported", if self.net() == "tcp" { "an HTTP header" } else { self.net() }));
        }
        let mut q = form_urlencoded::Serializer::new(String::new());
        match self.security.as_str() {
            "" | "none" => {}
            "tls" => {
                q.append_pair("security", "tls");
                put(&mut q, "sni", &self.sni);
                put(&mut q, "fp", &self.fp);
                put(&mut q, "alpn", &self.alpn.join(","));
                if self.insecure {
                    q.append_pair("allowInsecure", "1");
                }
            }
            other => return Err(format!("{scheme} proxies can't use {other}")),
        }
        self.extra_query(&mut q);
        let auth = if self.user.is_empty() { String::new() } else { format!("{}:{}@", enc(&self.user), enc(&self.pass)) };
        let query = q.finish();
        let query = if query.is_empty() { query } else { format!("?{query}") };
        Ok(format!("{scheme}://{auth}{}:{}{query}#{}", host_part(&self.server), self.port, enc(self.label())))
    }

    fn check(&self) -> Result<(), String> {
        if self.server.is_empty() {
            return Err("no server address".into());
        }
        if self.port == 0 {
            return Err("no port".into());
        }
        Ok(())
    }

    fn label(&self) -> &str {
        if self.name.is_empty() { &self.server } else { &self.name }
    }

    pub fn to_link(&self) -> Result<String, String> {
        self.check()?;
        let name = self.label();
        let addr = host_part(&self.server);
        let port = self.port;
        let mut q = form_urlencoded::Serializer::new(String::new());
        Ok(match self.kind.as_str() {
            "vless" => {
                q.append_pair("encryption", if self.encryption.is_empty() { "none" } else { &self.encryption });
                put(&mut q, "flow", &self.flow);
                self.stream_query(&mut q);
                self.extra_query(&mut q);
                format!("vless://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "trojan" => {
                self.stream_query(&mut q);
                self.extra_query(&mut q);
                format!("trojan://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "vmess" => {
                // v2rayN keeps the gRPC and XHTTP mode where the header type goes.
                let vmess_type = match self.net() {
                    "grpc" | "xhttp" if !self.mode.is_empty() => self.mode.as_str(),
                    _ if self.header_type.is_empty() => "none",
                    _ => self.header_type.as_str(),
                };
                let mut v = serde_json::json!({
                    "v": "2", "ps": name, "add": self.server, "port": port.to_string(), "id": self.user, "aid": self.alter_id.to_string(),
                    "scy": if self.method.is_empty() { "auto" } else { &self.method }, "net": self.net(),
                    "type": vmess_type, "host": self.host,
                    "path": if self.net() == "grpc" && !self.service_name.is_empty() { &self.service_name } else { &self.path },
                    "tls": if self.security == "none" { "" } else { &self.security }, "sni": self.sni, "fp": self.fp, "alpn": self.alpn.join(","),
                });
                if !self.authority.is_empty() {
                    v["authority"] = Value::String(self.authority.clone());
                }
                if !self.xhttp_extra.is_empty() {
                    v["extra"] = Value::String(self.xhttp_extra.clone());
                }
                if self.insecure {
                    v["allowInsecure"] = Value::String("1".into());
                }
                if self.net() == "kcp" && !self.seed.is_empty() {
                    v["seed"] = Value::String(self.seed.clone());
                }
                for (k, val) in &self.extra {
                    if v.get(k).is_none() && !val.is_empty() {
                        v[k.as_str()] = Value::String(val.clone());
                    }
                }
                format!("vmess://{}", STANDARD.encode(v.to_string()))
            }
            "ss" => {
                if self.method.is_empty() {
                    return Err("no Shadowsocks method".into());
                }
                let ui = URL_SAFE_NO_PAD.encode(format!("{}:{}", self.method, self.user));
                let mut link = format!("ss://{ui}@{addr}:{port}");
                if !self.plugin.is_empty() {
                    link.push_str(&format!("?plugin={}", enc(&self.plugin)));
                }
                format!("{link}#{}", enc(name))
            }
            "hysteria2" => {
                put(&mut q, "sni", &self.sni);
                if self.insecure {
                    q.append_pair("insecure", "1");
                }
                if !self.obfs_password.is_empty() {
                    q.append_pair("obfs", if self.obfs.is_empty() { "salamander" } else { &self.obfs });
                    q.append_pair("obfs-password", &self.obfs_password);
                }
                self.extra_query(&mut q);
                format!("hysteria2://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "wireguard" => {
                self.extra_query(&mut q);
                format!("wireguard://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "socks" => return self.proxy_link("socks"),
            other => return Err(format!("{other} profiles are not supported yet")),
        })
    }
}

pub fn s(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub fn b(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(x)) => *x,
        Some(Value::String(x)) => matches!(x.as_str(), "true" | "1"),
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        _ => false,
    }
}

pub fn port(v: &Value, key: &str) -> u16 {
    s(v, key).parse().unwrap_or(0)
}

/// A list given either as an array or as one comma-separated string.
pub fn list(v: &Value, key: &str) -> Vec<String> {
    match v.get(key) {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|x| !x.is_empty()).collect(),
        Some(Value::String(x)) => x.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect(),
        _ => Vec::new(),
    }
}

/// Header names match case-insensitively, and arrays yield their first item.
pub fn header(v: &Value, name: &str) -> String {
    let Some(obj) = v.as_object() else { return String::new() };
    for (k, val) in obj {
        if k.eq_ignore_ascii_case(name) {
            return match val {
                Value::String(x) => x.clone(),
                Value::Array(a) => a.first().and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                _ => String::new(),
            };
        }
    }
    String::new()
}
