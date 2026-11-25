use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::Value;
use url::form_urlencoded;

/// One outbound read from another app's config, normalised so every source shares a single
/// link builder and the link parser stays the only place that understands protocols.
#[derive(Debug, Default, Clone)]
pub struct Spec {
    /// vless, vmess, trojan, ss or hysteria2.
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
    }

    pub fn to_link(&self) -> Result<String, String> {
        if self.server.is_empty() {
            return Err("no server address".into());
        }
        if self.port == 0 {
            return Err("no port".into());
        }
        let name = if self.name.is_empty() { &self.server } else { &self.name };
        let addr = host_part(&self.server);
        let port = self.port;
        let mut q = form_urlencoded::Serializer::new(String::new());
        Ok(match self.kind.as_str() {
            "vless" => {
                q.append_pair("encryption", "none");
                put(&mut q, "flow", &self.flow);
                self.stream_query(&mut q);
                format!("vless://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "trojan" => {
                self.stream_query(&mut q);
                format!("trojan://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            "vmess" => {
                let v = serde_json::json!({
                    "v": "2", "ps": name, "add": self.server, "port": port.to_string(), "id": self.user, "aid": self.alter_id.to_string(),
                    "scy": if self.method.is_empty() { "auto" } else { &self.method }, "net": self.net(),
                    "type": if self.header_type.is_empty() { "none" } else { &self.header_type }, "host": self.host,
                    "path": if self.net() == "grpc" && !self.service_name.is_empty() { &self.service_name } else { &self.path },
                    "tls": if self.security == "none" { "" } else { &self.security }, "sni": self.sni, "fp": self.fp, "alpn": self.alpn.join(","),
                });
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
                format!("hysteria2://{}@{addr}:{port}?{}#{}", enc(&self.user), q.finish(), enc(name))
            }
            other => return Err(format!("{other} profiles are not supported yet")),
        })
    }
}

/// String view of a JSON or YAML scalar; numbers and booleans become their text form.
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

/// Value of a header such as Host, matched case-insensitively; arrays yield their first item.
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
