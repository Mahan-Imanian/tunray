use serde_json::{Value, json};

use crate::model::{Profile, Protocol, Security, Transport};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    #[error("{0} is not supported by the Xray engine in this build yet")]
    Unsupported(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Credentials {
    pub user: String,
    pub pass: String,
}

impl Credentials {
    pub fn random() -> Self {
        use rand::Rng;
        let mut r = rand::rng();
        let s = |r: &mut rand::rngs::ThreadRng, n: usize| (0..n).map(|_| char::from(b"abcdefghijkmnpqrstuvwxyz23456789"[r.random_range(0..32)])).collect::<String>();
        Credentials { user: s(&mut r, 10), pass: s(&mut r, 24) }
    }
}

#[derive(Debug, Clone)]
pub struct LocalInbound {
    pub socks_port: u16,
    pub http_port: u16,
    pub creds: Credentials,
    pub system_port: Option<u16>,
}

fn stream(p: &Profile) -> Value {
    let mut s = serde_json::Map::new();
    match &p.transport {
        Transport::Tcp { header, host, path } => {
            s.insert("network".into(), json!("raw"));
            if header.as_deref() == Some("http") {
                s.insert(
                    "rawSettings".into(),
                    json!({ "header": { "type": "http", "request": { "path": [path.clone().unwrap_or_else(|| "/".into())], "headers": { "Host": host.clone().map(|h| vec![h]).unwrap_or_default() } } } }),
                );
            }
        }
        Transport::Ws { path, host } => {
            s.insert("network".into(), json!("ws"));
            s.insert("wsSettings".into(), json!({ "path": path, "host": host.clone().unwrap_or_default() }));
        }
        Transport::Grpc { service_name, multi, authority } => {
            s.insert("network".into(), json!("grpc"));
            s.insert("grpcSettings".into(), json!({ "serviceName": service_name, "multiMode": multi, "authority": authority.clone().unwrap_or_default() }));
        }
        Transport::Xhttp { path, host, mode, extra } => {
            s.insert("network".into(), json!("xhttp"));
            let mut x = json!({ "path": path, "host": host.clone().unwrap_or_default(), "mode": mode.clone().unwrap_or_else(|| "auto".into()) });
            if let Some(e) = extra {
                x["extra"] = e.clone();
            }
            s.insert("xhttpSettings".into(), x);
        }
        Transport::HttpUpgrade { path, host } => {
            s.insert("network".into(), json!("httpupgrade"));
            s.insert("httpupgradeSettings".into(), json!({ "path": path, "host": host.clone().unwrap_or_default() }));
        }
        Transport::Kcp { seed, header } => {
            s.insert("network".into(), json!("kcp"));
            s.insert("kcpSettings".into(), json!({ "seed": seed.clone().unwrap_or_default(), "header": { "type": header.clone().unwrap_or_else(|| "none".into()) } }));
        }
        Transport::Udp => {}
    }
    match &p.security {
        Security::None => {
            s.insert("security".into(), json!("none"));
        }
        Security::Tls { sni, alpn, fingerprint, allow_insecure } => {
            s.insert("security".into(), json!("tls"));
            let mut t = json!({ "serverName": sni.clone().unwrap_or_else(|| p.address.clone()), "allowInsecure": allow_insecure });
            if !alpn.is_empty() {
                t["alpn"] = json!(alpn);
            }
            if let Some(fp) = fingerprint {
                t["fingerprint"] = json!(fp);
            }
            s.insert("tlsSettings".into(), t);
        }
        Security::Reality { sni, fingerprint, public_key, short_id, spider_x, mldsa65_verify } => {
            s.insert("security".into(), json!("reality"));
            let mut r = json!({ "serverName": sni, "fingerprint": fingerprint, "password": public_key, "shortId": short_id, "spiderX": spider_x.clone().unwrap_or_default() });
            if let Some(v) = mldsa65_verify {
                r["mldsa65Verify"] = json!(v);
            }
            s.insert("realitySettings".into(), r);
        }
    }
    Value::Object(s)
}

pub fn outbound(p: &Profile, tag: &str) -> Result<Value, ConfigError> {
    let o = match &p.protocol {
        Protocol::Vless { id, flow, encryption } => json!({
            "protocol": "vless",
            "settings": { "vnext": [{ "address": p.address, "port": p.port, "users": [{ "id": id, "encryption": encryption, "flow": flow.clone().unwrap_or_default() }] }] },
            "streamSettings": stream(p),
        }),
        Protocol::Vmess { id, alter_id, security } => json!({
            "protocol": "vmess",
            "settings": { "vnext": [{ "address": p.address, "port": p.port, "users": [{ "id": id, "alterId": alter_id, "security": security }] }] },
            "streamSettings": stream(p),
        }),
        Protocol::Trojan { password } => json!({
            "protocol": "trojan",
            "settings": { "servers": [{ "address": p.address, "port": p.port, "password": password }] },
            "streamSettings": stream(p),
        }),
        Protocol::Shadowsocks { method, password } => json!({
            "protocol": "shadowsocks",
            "settings": { "servers": [{ "address": p.address, "port": p.port, "method": method, "password": password }] },
            "streamSettings": stream(p),
        }),
        Protocol::Wireguard { secret_key, peer_public_key, address, reserved, mtu } => json!({
            "protocol": "wireguard",
            "settings": {
                "secretKey": secret_key,
                "address": if address.is_empty() { vec!["172.16.0.2/32".to_string()] } else { address.clone() },
                "peers": [{ "publicKey": peer_public_key, "endpoint": format!("{}:{}", p.address, p.port) }],
                "reserved": reserved.clone().unwrap_or_default(),
                "mtu": mtu.unwrap_or(1420),
            },
        }),
        Protocol::Hysteria2 { .. } => return Err(ConfigError::Unsupported("Hysteria2")),
    };
    let mut o = o;
    o["tag"] = json!(tag);
    Ok(o)
}

fn inbound_pair(socks_tag: &str, http_tag: &str, socks_port: u16, http_port: u16, c: &Credentials) -> [Value; 2] {
    [
        json!({ "tag": socks_tag, "listen": "127.0.0.1", "port": socks_port, "protocol": "socks",
                "settings": { "auth": "password", "accounts": [{ "user": c.user, "pass": c.pass }], "udp": true },
                "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true } }),
        json!({ "tag": http_tag, "listen": "127.0.0.1", "port": http_port, "protocol": "http",
                "settings": { "accounts": [{ "user": c.user, "pass": c.pass }] } }),
    ]
}

pub fn connect_config(p: &Profile, local: &LocalInbound) -> Result<Value, ConfigError> {
    let [socks, http] = inbound_pair("in-socks", "in-http", local.socks_port, local.http_port, &local.creds);
    let mut inbounds = vec![socks, http];
    if let Some(p) = local.system_port {
        inbounds.push(json!({ "tag": "in-system", "listen": "127.0.0.1", "port": p, "protocol": "mixed", "settings": { "auth": "noauth", "udp": true },
                              "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true } }));
    }
    Ok(json!({
        "log": { "loglevel": "warning" },
        "inbounds": inbounds,
        "outbounds": [outbound(p, "proxy")?, { "tag": "direct", "protocol": "freedom" }, { "tag": "block", "protocol": "blackhole" }],
        "routing": { "domainStrategy": "AsIs", "rules": [{ "type": "field", "ip": ["127.0.0.0/8", "::1/128"], "outboundTag": "direct" }] },
    }))
}

pub struct TestPlan {
    pub config: Value,
    pub ports: Vec<(String, Option<u16>)>,
}

pub fn test_config(profiles: &[Profile], free: &[u16], creds: &Credentials) -> TestPlan {
    let mut inbounds = Vec::new();
    let mut outbounds = Vec::new();
    let mut rules = Vec::new();
    let mut ports = Vec::new();
    let mut free = free.iter().copied();
    for (i, p) in profiles.iter().enumerate() {
        let out_tag = format!("o{i}");
        match outbound(p, &out_tag) {
            Ok(o) => {
                let Some(port) = free.next() else { ports.push((p.id.clone(), None)); continue };
                let in_tag = format!("i{i}");
                inbounds.push(json!({ "tag": in_tag, "listen": "127.0.0.1", "port": port, "protocol": "socks",
                                      "settings": { "auth": "password", "accounts": [{ "user": creds.user, "pass": creds.pass }], "udp": false } }));
                outbounds.push(o);
                rules.push(json!({ "type": "field", "inboundTag": [in_tag], "outboundTag": out_tag }));
                ports.push((p.id.clone(), Some(port)));
            }
            Err(_) => ports.push((p.id.clone(), None)),
        }
    }
    outbounds.push(json!({ "tag": "block", "protocol": "blackhole" }));
    TestPlan {
        config: json!({ "log": { "loglevel": "error" }, "inbounds": inbounds, "outbounds": outbounds, "routing": { "rules": rules } }),
        ports,
    }
}

const SECRET_KEYS: &[&str] = &["id", "encryption", "password", "pass", "user", "address", "serverName", "host", "path", "shortId", "secretKey", "publicKey", "endpoint", "serviceName", "authority", "spiderX", "mldsa65Verify"];

pub fn mask_secrets(v: &mut Value) {
    match v {
        Value::Object(m) => {
            for (k, val) in m.iter_mut() {
                if SECRET_KEYS.contains(&k.as_str()) && (val.is_string() || val.is_array()) {
                    *val = json!("***");
                } else {
                    mask_secrets(val);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(mask_secrets),
        _ => {}
    }
}
