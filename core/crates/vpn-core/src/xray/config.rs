// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use serde_json::{Value, json};

use crate::antifilter::{Fragment, Shaping, shape, udphop_mask};
use crate::model::{Profile, Protocol, Security, Transport};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    #[error("{0} is not supported by the Xray engine in this build yet")]
    Unsupported(&'static str),
    /// OpenVPN runs as its own program through the service, never inside Xray.
    #[error("OpenVPN servers work in VPN mode only. Turn on VPN mode to use this server.")]
    OpenVpnNeedsVpnMode,
    #[error("The decoy relay isn't running")]
    NoRelay,
    #[error("No server in {0} to reach WARP through")]
    NoEntry(String),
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
    pub allow_lan: bool,
    pub auth: bool,
}

impl LocalInbound {
    pub fn loopback(socks_port: u16, http_port: u16, creds: Credentials) -> Self {
        Self { socks_port, http_port, creds, system_port: None, allow_lan: false, auth: true }
    }

    fn listen(&self) -> &'static str {
        if self.allow_lan { "0.0.0.0" } else { "127.0.0.1" }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tuning {
    /// Multiplex connections over one. Skipped where Xray doesn't allow it (Vision flow, XHTTP).
    pub mux: bool,
    /// "debug", "info", "warning", "error" or "none".
    pub log_level: String,
    /// While another VPN is on: the real adapter to reach the server through, as its test did.
    pub interface: Option<String>,
    /// The way into Xray's API, so changes reach a running core without a restart.
    pub ctl: Option<Ctl>,
    /// TLS hello splitting and the default fingerprint, as for tests.
    pub shaping: Shaping,
    /// Loopback port where Xray serves its traffic counters. Live connections only, never tests.
    pub metrics_port: Option<u16>,
    /// Also carry the phone's VPN interface, on Android. The live core only: tests and trials never get it.
    pub tun: Option<PhoneTun>,
}

/// The interface the Android app opened, as Xray needs to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneTun {
    pub mtu: u16,
    pub ipv6: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { mux: false, log_level: "warning".into(), interface: None, ctl: None, shaping: Shaping::default(), metrics_port: None, tun: None }
    }
}

fn stream(p: &Profile) -> Result<Value, ConfigError> {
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
            let tunnel = crate::dns_route::server::asked(p).then(|| crate::dns_route::server::mask(p, &[]).ok_or(ConfigError::Unsupported("This server's DNS tunnel"))).transpose()?;
            let masks = if let Some(m) = tunnel { vec![m] } else { crate::antifilter::kcp_masks(seed.as_deref(), header.as_deref()).ok_or(ConfigError::Unsupported("This mKCP header type"))? };
            s.insert("finalmask".into(), json!({ "udp": masks }));
        }
        Transport::Udp => {}
    }
    match &p.security {
        Security::None => {
            s.insert("security".into(), json!("none"));
        }
        Security::Tls { sni, alpn, fingerprint, allow_insecure: _ } => {
            s.insert("security".into(), json!("tls"));
            // Xray 26 refuses "allowInsecure" outright, so it's dropped. Links can pin the certificate instead (pcs, vcn).
            let mut t = json!({ "serverName": sni.clone().unwrap_or_else(|| p.address.clone()) });
            for (key, field) in [("pcs", "pinnedPeerCertSha256"), ("vcn", "verifyPeerCertByName"), ("ech", "echConfigList"), ("cs", "cipherSuites")] {
                if let Some(v) = p.extra.get(key).filter(|v| !v.is_empty()) {
                    t[field] = json!(v);
                }
            }
            if let Some(cp) = p.extra.get("cp") {
                let curves: Vec<&str> = cp.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
                if !curves.is_empty() {
                    t["curvePreferences"] = json!(curves);
                }
            }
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
    if let Some(masks) = crate::antifilter::link_masks(p) {
        s.insert("finalmask".into(), json!({ "tcp": masks }));
    }
    Ok(Value::Object(s))
}

pub fn outbound(p: &Profile, tag: &str) -> Result<Value, ConfigError> {
    let o = match &p.protocol {
        Protocol::OpenVpn { .. } => return Err(ConfigError::OpenVpnNeedsVpnMode),
        Protocol::Vless { id, flow, encryption } => json!({
            "protocol": "vless",
            "settings": { "address": p.address, "port": p.port, "id": id, "encryption": encryption, "flow": flow.clone().unwrap_or_default() },
            "streamSettings": stream(p)?,
        }),
        Protocol::Vmess { id, alter_id, security } => json!({
            "protocol": "vmess",
            "settings": { "address": p.address, "port": p.port, "id": id, "alterId": alter_id, "security": security },
            "streamSettings": stream(p)?,
        }),
        Protocol::Trojan { password } => json!({
            "protocol": "trojan",
            "settings": { "address": p.address, "port": p.port, "password": password },
            "streamSettings": stream(p)?,
        }),
        // Xray has no SIP003 plugins (obfs-local, v2ray-plugin), and without one the server can only fail.
        Protocol::Shadowsocks { .. } if p.extra.get("plugin").is_some_and(|v| !v.trim().is_empty()) => return Err(ConfigError::Unsupported("Shadowsocks plugins")),
        Protocol::Shadowsocks { method, password } => json!({
            "protocol": "shadowsocks",
            "settings": { "address": p.address, "port": p.port, "method": method, "password": password },
            "streamSettings": stream(p)?,
        }),
        Protocol::Wireguard { secret_key, peer_public_key, address, reserved, mtu } => {
            let mut o = json!({
                "protocol": "wireguard",
                "settings": {
                    "secretKey": secret_key,
                    "address": if address.is_empty() { vec!["172.16.0.2/32".to_string()] } else { address.clone() },
                    "peers": [{ "publicKey": peer_public_key, "endpoint": if p.address.contains(':') { format!("[{}]:{}", p.address, p.port) } else { format!("{}:{}", p.address, p.port) } }],
                    "reserved": reserved.clone().unwrap_or_default(),
                    "mtu": mtu.unwrap_or(1420),
                    // As root on Linux, Xray makes a wg0 adapter of its own, which looks like another VPN to the kill switch.
                    "noKernelTun": cfg!(target_os = "linux"),
                },
            });
            if let Some(mask) = crate::warp::opener_mask(p) {
                o["streamSettings"] = json!({ "finalmask": { "udp": [mask] } });
            }
            o
        }
        Protocol::Masque { private_key, public_key, address, http2 } => {
            let mut st = stream(p)?;
            st["network"] = json!("masque");
            st["masqueSettings"] = json!({ "warp": { "privateKey": private_key, "publicKey": public_key, "address": address } });
            // Xray picks HTTP/2 from the ALPN alone, and HTTP/3 otherwise. QUIC can't take a browser fingerprint.
            if let Some(t) = st["tlsSettings"].as_object_mut() {
                if *http2 {
                    t.insert("alpn".into(), json!(["h2"]));
                } else {
                    t.remove("alpn");
                    t.remove("fingerprint");
                }
            }
            if let Some(mask) = crate::warp::opener_mask(p) {
                st["finalmask"] = json!({ "udp": [mask] });
            }
            json!({ "protocol": "masque", "settings": { "address": p.address, "port": p.port }, "streamSettings": st })
        }
        Protocol::Socks { user, pass } | Protocol::Http { user, pass } => {
            let mut server = json!({ "address": p.address, "port": p.port });
            if let Some(u) = user {
                server["user"] = json!(u);
                server["pass"] = json!(pass.clone().unwrap_or_default());
            }
            json!({
                "protocol": if matches!(p.protocol, Protocol::Http { .. }) { "http" } else { "socks" },
                "settings": server,
                "streamSettings": stream(p)?,
            })
        }
        Protocol::Hysteria2 { password, obfs, obfs_password } => {
            // Xray runs Hysteria2 as the "hysteria" protocol, version 2, over its own QUIC transport.
            let mut st = stream(p)?;
            st["network"] = json!("hysteria");
            st["hysteriaSettings"] = json!({ "version": 2, "auth": password });
            let mut masks: Vec<Value> = Vec::new();
            match (obfs.as_deref(), obfs_password) {
                (None | Some("") | Some("none"), _) => {}
                (Some("salamander"), Some(pw)) => masks.push(json!({ "type": "salamander", "settings": { "password": pw } })),
                (Some("gecko"), Some(pw)) => {
                    let (min, max) = crate::antifilter::gecko_sizes(p);
                    masks.push(json!({ "type": "salamander", "settings": { "password": pw, "packetSize": format!("{min}-{max}") } }));
                }
                _ => return Err(ConfigError::Unsupported("This Hysteria2 obfuscation")),
            }
            // Port hopping opens the sockets itself, so Xray takes it only as the last mask.
            masks.extend(udphop_mask(p));
            if !masks.is_empty() {
                st["finalmask"] = json!({ "udp": masks });
            }
            json!({ "protocol": "hysteria", "settings": { "version": 2, "address": p.address, "port": p.port }, "streamSettings": st })
        }
    };
    let mut o = o;
    o["tag"] = json!(tag);
    Ok(o)
}

fn inbound_pair(local: &LocalInbound) -> [Value; 2] {
    let c = &local.creds;
    let listen = local.listen();
    let (socks_settings, http_settings) = if local.auth {
        (json!({ "auth": "password", "accounts": [{ "user": c.user, "pass": c.pass }], "udp": true }), json!({ "accounts": [{ "user": c.user, "pass": c.pass }] }))
    } else {
        (json!({ "auth": "noauth", "udp": true }), json!({}))
    };
    [
        json!({ "tag": "in-socks", "listen": listen, "port": local.socks_port, "protocol": "socks", "settings": socks_settings,
                "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true } }),
        json!({ "tag": "in-http", "listen": listen, "port": local.http_port, "protocol": "http", "settings": http_settings }),
    ]
}

/// Xray multiplexes VLESS and VMess only.
fn mux_allowed(p: &Profile) -> bool {
    let kind = match &p.protocol {
        Protocol::Vless { flow, .. } => flow.as_deref().is_none_or(str::is_empty),
        Protocol::Vmess { .. } => true,
        _ => false,
    };
    kind && !matches!(p.transport, Transport::Xhttp { .. })
}

pub fn connect_config(p: &Profile, local: &LocalInbound) -> Result<Value, ConfigError> {
    connect_config_routed(p, local, &crate::routing::Routing::default())
}

/// The connect config with the user's routing rules applied after the loopback rule.
pub fn connect_config_routed(p: &Profile, local: &LocalInbound, routing: &crate::routing::Routing) -> Result<Value, ConfigError> {
    connect_config_tuned(p, local, routing, &Tuning::default())
}

/// The password-protected loopback port that leads to a core's API, and nowhere else.
#[derive(Debug, Clone, PartialEq)]
pub struct Ctl {
    pub port: u16,
    pub creds: Credentials,
}

impl Ctl {
    /// The one a config was built with.
    pub fn of(cfg: &Value) -> Option<Self> {
        let i = cfg["inbounds"].as_array()?.iter().find(|i| i["tag"] == CTL_TAG)?;
        let a = &i["settings"]["accounts"][0];
        Some(Self { port: u16::try_from(i["port"].as_u64()?).ok()?, creds: Credentials { user: a["user"].as_str()?.into(), pass: a["pass"].as_str()?.into() } })
    }
}

pub const CTL_TAG: &str = "in-ctl";

/// Must stay the first rule: it keeps the port from being used as a proxy, and nothing else leads to the API.
pub fn ctl_rule() -> Value {
    json!({ "type": "field", "inboundTag": [CTL_TAG], "outboundTag": "api" })
}

/// Opens the API of a core behind `ctl`. The API itself doesn't listen anywhere.
fn with_ctl(cfg: &mut Value, ctl: &Ctl) {
    cfg["api"] = json!({ "tag": "api", "services": ["RoutingService", "HandlerService"] });
    if let Some(i) = cfg["inbounds"].as_array_mut() {
        i.push(json!({ "tag": CTL_TAG, "listen": "127.0.0.1", "port": ctl.port, "protocol": "http", "settings": { "accounts": [{ "user": ctl.creds.user, "pass": ctl.creds.pass }] } }));
    }
    if let Some(r) = cfg["routing"]["rules"].as_array_mut() {
        r.insert(0, ctl_rule());
    }
}

/// Counts the bytes of every inbound and serves the counters as JSON at `/debug/vars` on a loopback port, for the
/// live speed. Nothing listens beyond 127.0.0.1, and test configs never get it.
pub fn with_metrics(cfg: &mut Value, port: u16) {
    cfg["stats"] = json!({});
    cfg["policy"] = json!({ "system": { "statsInboundUplink": true, "statsInboundDownlink": true, "statsOutboundDownlink": true } });
    cfg["metrics"] = json!({ "tag": "metrics", "listen": format!("127.0.0.1:{port}") });
}

/// The rules of a proxy-mode connection: loopback stays local, then the user's rules.
pub fn proxy_rules(routing: &crate::routing::Routing) -> Vec<Value> {
    std::iter::once(json!({ "type": "field", "ip": ["127.0.0.0/8", "::1/128"], "outboundTag": "direct" })).chain(routing.xray_rules()).collect()
}

/// The way out to the server of a proxy-mode connection, tagged "proxy".
pub fn proxy_outbound(p: &Profile, tuning: &Tuning) -> Result<Value, ConfigError> {
    let mut proxy = outbound(p, "proxy")?;
    // Behind an entry the network sees only the entry's handshake, so the splits and fingerprint go there.
    if crate::chain::entry_of(p).is_none() {
        shape(&mut proxy, p, &tuning.shaping);
    }
    if tuning.mux && mux_allowed(p) {
        proxy["settings"]["multiplex"] = json!({ "maxInnerConns": 8 });
    }
    if let Some(name) = &tuning.interface
        && !on_local_network(&p.address)
    {
        proxy["streamSettings"]["sockopt"]["interface"] = json!(name);
    }
    Ok(proxy)
}

/// The way out to the server of VPN mode, tagged "proxy".
pub fn tun_outbound(p: &Profile, fragment: Option<Fragment>) -> Result<Value, ConfigError> {
    let mut o = outbound(p, "proxy")?;
    if crate::chain::entry_of(p).is_none() {
        shape(&mut o, p, &Shaping { fragment, ..Default::default() });
    }
    Ok(o)
}

/// Puts `p`'s entry server, if it has one, in front of the outbound tagged `tag`: Xray reaches the server through the
/// entry, and only the entry's address leaves this PC. The entry gets the splits and the adapter binding instead.
fn with_via(cfg: &mut Value, p: &Profile, tag: &str, shaping: &Shaping, iface: Option<&str>) -> Result<(), ConfigError> {
    if let Some(country) = crate::chain::missing_entry(p) {
        return Err(ConfigError::NoEntry(country.into()));
    }
    let Some(entry) = crate::chain::entry_of(p) else { return Ok(()) };
    let via = format!("{tag}-via");
    let mut e = outbound(&entry, &via)?;
    shape(&mut e, &entry, shaping);
    if let Some(name) = iface
        && !on_local_network(&entry.address)
    {
        e["streamSettings"]["sockopt"]["interface"] = json!(name);
    }
    let outbounds = cfg["outbounds"].as_array_mut().expect("outbounds");
    if let Some(main) = outbounds.iter_mut().find(|o| o["tag"] == tag) {
        if !main["streamSettings"].is_object() {
            main["streamSettings"] = json!({});
        }
        if let Some(sockopt) = main["streamSettings"]["sockopt"].as_object_mut() {
            sockopt.remove("interface");
        }
        main["streamSettings"]["sockopt"]["dialerProxy"] = json!(via);
    }
    outbounds.push(e);
    Ok(())
}

/// Sends a marked server's outbound, or its marked entry's, through the decoy relay, which leaves through `adapter`, or
/// as Windows picks.
fn with_decoy(cfg: &mut Value, p: &Profile, tag: &str, adapter: Option<&str>) -> Result<(), ConfigError> {
    if let Some(entry) = crate::chain::entry_of(p) {
        return with_decoy(cfg, &entry, &format!("{tag}-via"), adapter);
    }
    if !crate::decoy::marked(p) {
        return Ok(());
    }
    let relay = match crate::decoy::relay() {
        Some(r) => r,
        // A saved WARP server, on a system without the relay. It may well work as it is.
        None if matches!(p.protocol, Protocol::Masque { .. }) => return Ok(()),
        None => return Err(ConfigError::NoRelay),
    };
    let via = format!("{tag}-via");
    let outbounds = cfg["outbounds"].as_array_mut().expect("outbounds");
    if let Some(main) = outbounds.iter_mut().find(|o| o["tag"] == tag) {
        if let Some(sockopt) = main["streamSettings"]["sockopt"].as_object_mut() {
            sockopt.remove("interface");
        }
        main["streamSettings"]["sockopt"]["dialerProxy"] = json!(via);
    }
    outbounds.push(json!({ "tag": via, "protocol": "socks", "settings": { "address": "127.0.0.1", "port": relay.port, "user": adapter.unwrap_or("-"), "pass": relay.pass } }));
    Ok(())
}

/// Whether a running core can take this server over from another one. Hysteria2 and MASQUE need host routes in VPN
/// mode, WireGuard brings its own network stack, OpenVPN isn't Xray, and a server behind an entry or the decoy relay needs
/// two outbounds.
pub fn swappable(p: &Profile) -> bool {
    !matches!(p.protocol, Protocol::Hysteria2 { .. } | Protocol::Wireguard { .. } | Protocol::Masque { .. } | Protocol::OpenVpn { .. })
        && crate::chain::entry_of(p).is_none()
        && !crate::decoy::marked(p)
}

/// The server dialled by address instead of by name, with the name kept wherever the server sees it. For when a
/// lookup would have to go through a tunnel that may be dead.
pub fn pin_address(p: &Profile, ip: std::net::IpAddr) -> Profile {
    if !swappable(p) || p.address.parse::<std::net::IpAddr>().is_ok() {
        return p.clone();
    }
    with_address(p, ip)
}

/// `pin_address` for any server, also one that needs a fresh start.
pub fn with_address(p: &Profile, ip: std::net::IpAddr) -> Profile {
    let mut out = p.clone();
    let name = p.address.clone();
    let fill = |h: &mut Option<String>| {
        if h.as_deref().is_none_or(str::is_empty) {
            *h = Some(name.clone());
        }
    };
    if let Security::Tls { sni, .. } = &mut out.security {
        fill(sni);
    }
    // What these send as the host when none is set: the TLS name, then the address.
    let seen = match &out.security {
        Security::Tls { sni, .. } => sni.clone(),
        _ => None,
    };
    match &mut out.transport {
        Transport::Ws { host, .. } | Transport::Xhttp { host, .. } | Transport::HttpUpgrade { host, .. } if host.as_deref().is_none_or(str::is_empty) => *host = seen.or(Some(name)),
        Transport::Grpc { authority, .. } if authority.as_deref().is_none_or(str::is_empty) => *authority = seen.or(Some(name)),
        _ => {}
    }
    out.address = ip.to_string();
    out
}

pub fn connect_config_tuned(p: &Profile, local: &LocalInbound, routing: &crate::routing::Routing, tuning: &Tuning) -> Result<Value, ConfigError> {
    let mut cfg = assemble(proxy_outbound(p, tuning)?, local, routing, tuning);
    with_via(&mut cfg, p, "proxy", &tuning.shaping, tuning.interface.as_deref())?;
    with_decoy(&mut cfg, p, "proxy", tuning.interface.as_deref())?;
    if let Some(tun) = &tuning.tun {
        with_phone_tun(&mut cfg, p, tun, routing);
    }
    Ok(cfg)
}

pub fn has_tun(cfg: &Value) -> bool {
    cfg["inbounds"].as_array().is_some_and(|l| l.iter().any(|i| i["protocol"] == "tun"))
}

/// The resolver the phone's VPN interface names. It only exists inside the tunnel, so Android can't quietly move lookups
/// to a public resolver's encrypted port, where neither Xray's cache nor the Activity list would see them.
pub const PHONE_DNS: &str = "172.19.0.2";

/// Adds the phone's VPN interface to a core, with the same DNS as VPN mode on Windows: lookups from apps are answered
/// by Xray and go out through the server. The server's own name is left to the phone's DNS, which TunRay reaches
/// outside the VPN, so a server that stopped answering can't stop the lookup of the next one.
fn with_phone_tun(cfg: &mut Value, p: &Profile, tun: &PhoneTun, routing: &crate::routing::Routing) {
    let push = |cfg: &mut Value, key: &str, v: Value| cfg[key].as_array_mut().expect("a list").push(v);
    push(
        cfg,
        "inbounds",
        json!({ "tag": "in-tun", "protocol": "tun", "settings": { "name": "tun0", "mtu": tun.mtu },
                "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true } }),
    );
    push(cfg, "outbounds", json!({ "tag": "dns-out", "protocol": "dns" }));
    let mut servers: Vec<Value> = TUN_DNS.iter().map(|s| json!({ "address": s, "timeoutMs": DNS_TIMEOUT_MS })).collect();
    let names: Vec<String> = std::iter::once(p.address.clone())
        .chain(crate::chain::entry_of(p).map(|e| e.address))
        .filter(|a| a.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_err())
        .map(|a| format!("full:{a}"))
        .collect();
    if !names.is_empty() {
        servers.insert(0, json!({ "address": "localhost", "domains": names, "skipFallback": true }));
    }
    let hosts: serde_json::Map<String, Value> = DOH_HOSTS.iter().map(|(name, ips)| (name.to_string(), json!(ips))).collect();
    cfg["dns"] = json!({ "tag": "dns-internal", "servers": servers, "hosts": hosts, "queryStrategy": if tun.ipv6 { "UseIP" } else { "UseIPv4" }, "enableParallelQuery": true, "serveStale": true, "serveExpiredTTL": 3600 });
    // The answers give the Activity list its names: apps connect to the addresses.
    cfg["log"]["dnsLog"] = json!(true);
    let ctl = cfg["routing"]["rules"].as_array().and_then(|r| r.first()).filter(|r| **r == ctl_rule()).cloned();
    cfg["routing"]["rules"] = ctl.into_iter().chain(phone_rules(routing)).collect();
}

/// The rules of a core that carries the phone's VPN: DNS first, the local network directly, then the user's rules.
pub fn phone_rules(routing: &crate::routing::Routing) -> Vec<Value> {
    let local: Vec<&str> = ["127.0.0.0/8", "::1/128"].into_iter().chain(LAN_RANGES.iter().copied()).collect();
    [
        json!({ "type": "field", "inboundTag": ["in-tun"], "network": "udp", "port": "53", "outboundTag": "dns-out" }),
        json!({ "type": "field", "inboundTag": ["dns-internal"], "outboundTag": "proxy" }),
        json!({ "type": "field", "ip": [PHONE_DNS], "port": "53", "outboundTag": "dns-out" }),
        json!({ "type": "field", "ip": [PHONE_DNS], "outboundTag": "block" }),
        json!({ "type": "field", "ip": local, "outboundTag": "direct" }),
    ]
    .into_iter()
    .chain(routing.xray_rules())
    .collect()
}

/// The rules for a live core, whichever kind it is.
pub fn live_rules_for(routing: &crate::routing::Routing, tuning_tun: bool) -> Vec<Value> {
    if tuning_tun { phone_rules(routing) } else { proxy_rules(routing) }
}

/// The local ports apps use.
pub fn local_inbounds(local: &LocalInbound) -> Vec<Value> {
    let [socks, http] = inbound_pair(local);
    let mut inbounds = vec![socks, http];
    if let Some(port) = local.system_port {
        inbounds.push(json!({ "tag": "in-system", "listen": local.listen(), "port": port, "protocol": "mixed", "settings": { "auth": "noauth", "udp": true },
                              "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true } }));
    }
    inbounds
}

fn assemble(proxy: Value, local: &LocalInbound, routing: &crate::routing::Routing, tuning: &Tuning) -> Value {
    let mut cfg = json!({
        "log": { "loglevel": tuning.log_level },
        "inbounds": local_inbounds(local),
        "outbounds": [proxy, { "tag": "direct", "protocol": "freedom" }, { "tag": "block", "protocol": "blackhole" }],
        "routing": { "domainStrategy": "AsIs", "rules": proxy_rules(routing) },
    });
    if let Some(ctl) = &tuning.ctl {
        with_ctl(&mut cfg, ctl);
    }
    if let Some(port) = tuning.metrics_port {
        with_metrics(&mut cfg, port);
    }
    cfg
}

/// Four /2 blocks per family: the default route stays alone, and they beat the /1 pairs other VPNs install without metric games.
#[cfg(not(target_os = "macos"))]
pub const TUN_ROUTES: &[&str] = &["0.0.0.0/2", "64.0.0.0/2", "128.0.0.0/2", "192.0.0.0/2", "::/2", "4000::/2", "8000::/2", "c000::/2"];

/// macOS takes any route that starts at 0.0.0.0 or :: for the default one. Through the adapter it would hide the real
/// default route from sockets bound to the real adapter, Xray's own among them, so the first block goes in pieces.
#[cfg(target_os = "macos")]
pub const TUN_ROUTES: &[&str] = &[
    "1.0.0.0/8",
    "2.0.0.0/7",
    "4.0.0.0/6",
    "8.0.0.0/5",
    "16.0.0.0/4",
    "32.0.0.0/3",
    "64.0.0.0/2",
    "128.0.0.0/2",
    "192.0.0.0/2",
    "100::/8",
    "200::/7",
    "400::/6",
    "800::/5",
    "1000::/4",
    "2000::/3",
    "4000::/2",
    "8000::/2",
    "c000::/2",
];

/// The adapter's own IPv6 address, a unique local one. Without it Windows gives the adapter only a link-local address,
/// IPv6 for the internet can't leave through it, and stays on Teredo or the real adapter outside the tunnel. A unique
/// local source also keeps Windows preferring IPv4 for names that have both (RFC 6724), as without the tunnel.
pub const TUN_IPV6: &str = "fd54:756e:5261::1/126";

/// Names of public DoH servers with their addresses. Xray's own DoH connections pass the name to the server unchanged,
/// so these entries are for apps on the PC that look the names up (browsers' secure DNS, Windows' own DoH): they're
/// answered at once, IPv4 only, without a lookup round trip or an IPv6 attempt.
pub const DOH_HOSTS: &[(&str, &[&str])] = &[("dns.google", &["8.8.8.8", "8.8.4.4"]), ("cloudflare-dns.com", &["1.1.1.1", "1.0.0.1"])];

#[derive(Debug, Clone)]
pub struct TunOptions {
    pub subnet: (std::net::Ipv4Addr, u8),
    pub dns: Vec<String>,
    pub mtu: u16,
    /// Block DNS outside the tunnel with WFP. Off when chaining, so the other VPN's own lookups keep working.
    pub block_leaks: bool,
    /// Pin Xray's own connections to this adapter when chaining through another VPN. `None` means the physical adapter.
    pub outbound_interface: Option<String>,
    /// When chaining, local-network traffic leaves through this physical adapter instead of the other VPN.
    pub lan_interface: Option<String>,
    /// The way into Xray's API, so changes apply without rebuilding the adapter.
    pub ctl: Option<Ctl>,
    /// Send proxied traffic out through this adapter instead of to a server: OpenVPN's tunnel, when Xray sits in
    /// front of it.
    pub proxy_interface: Option<String>,
    /// The server's addresses, looked up before the adapter came up, when the profile names it by domain.
    pub server_ips: Vec<std::net::IpAddr>,
    /// Split the TLS hello. The default fingerprint is already in the profile the engine sent.
    pub fragment: Option<Fragment>,
    /// Loopback port for the traffic counters, as in `Tuning`.
    pub metrics_port: Option<u16>,
    /// Give the adapter its IPv6 address and routes. Without them Xray's misconfigtun filter blocks IPv6 outside the
    /// adapter, and lookups answer with IPv4 only.
    pub ipv6: bool,
}

impl Default for TunOptions {
    fn default() -> Self {
        Self {
            subnet: (std::net::Ipv4Addr::new(172, 19, 0, 0), 30),
            dns: vec!["1.1.1.1".into(), "8.8.8.8".into()],
            mtu: 1500,
            block_leaks: true,
            outbound_interface: None,
            lan_interface: None,
            ctl: None,
            proxy_interface: None,
            server_ips: Vec::new(),
            fragment: None,
            metrics_port: None,
            ipv6: true,
        }
    }
}

/// Pins a server given by name to the addresses found before the adapter came up. Without this Xray looks the name up
/// through Windows, whose lookups this TUN captures and answers with DoH through that same server: once the Windows
/// cache is cleared, no new connection to the server can open. One address family only, since Xray picks an address
/// at random and an IPv6 one fails on a network without IPv6.
fn pin_server(cfg: &mut Value, p: &Profile, ips: &[std::net::IpAddr]) {
    // Behind an entry, the entry is the server this PC connects to.
    let (p, tag) = match crate::chain::entry_of(p) {
        Some(e) => (e, "proxy-via"),
        None => (p.clone(), "proxy"),
    };
    if p.address.parse::<std::net::IpAddr>().is_ok() || ips.is_empty() {
        return;
    }
    let v4: Vec<String> = ips.iter().filter(|ip| ip.is_ipv4()).map(|ip| ip.to_string()).collect();
    let (list, v6) = if v4.is_empty() { (ips.iter().map(|ip| ip.to_string()).collect::<Vec<_>>(), true) } else { (v4, false) };
    cfg["dns"]["hosts"][p.address.as_str()] = json!(list);
    let Some(o) = cfg["outbounds"].as_array_mut().expect("outbounds").iter_mut().find(|o| o["tag"] == tag) else { return };
    // WireGuard looks its endpoint up with Xray's DNS by itself, so the hosts entry is enough. Its own strategy also
    // decides how sites inside its tunnel are looked up, so it's left as it is.
    if o["protocol"] != "wireguard" {
        if !o["streamSettings"].is_object() {
            o["streamSettings"] = json!({});
        }
        o["streamSettings"]["sockopt"]["domainStrategy"] = json!(if v6 { "UseIPv6" } else { "UseIPv4" });
    }
}

/// The addresses Xray sends to for a server whose traffic is UDP (Hysteria2, WireGuard, MASQUE over HTTP/3), which get
/// a host route through the real adapter while VPN mode is on. Hysteria2 failed in VPN mode although Xray 26.11.9 binds
/// its UDP sockets to the real adapter as it does TCP ones. The route keeps the server's packets out of the VPN routes
/// even if that binding doesn't hold, which hasn't been confirmed on a live PC. Empty for other protocols. Pinned
/// addresses as `pin_server` picks them: IPv4 when there are any.
pub fn server_routes(p: &Profile, looked_up: &[std::net::IpAddr]) -> Vec<std::net::IpAddr> {
    if crate::dns_route::server::asked(p) {
        return crate::dns_route::server::routes(p);
    }
    if !matches!(p.protocol, Protocol::Hysteria2 { .. } | Protocol::Wireguard { .. } | Protocol::Masque { http2: false, .. }) {
        return Vec::new();
    }
    if let Ok(ip) = p.address.trim_matches(|c| c == '[' || c == ']').parse::<std::net::IpAddr>() {
        return vec![ip];
    }
    let v4: Vec<std::net::IpAddr> = looked_up.iter().filter(|ip| ip.is_ipv4()).copied().collect();
    if v4.is_empty() { looked_up.to_vec() } else { v4 }
}

/// VPN mode's resolvers, both asked through the server at once, and the first answer wins. Plain DNS over TCP to
/// 8.8.8.8 passes through most servers that carry TCP, with a new connection per lookup, as the TUN modes of v2rayN
/// (sing-box), Hiddify and others do by default. DoH to `dns.google` by name covers servers that refuse connections to
/// bare IP addresses, and the server resolves that name. Four DoH servers asked at once all timed out together
/// through servers that worked in App ports and Whole PC.
pub const TUN_DNS: &[&str] = &["tcp://8.8.8.8", "https://dns.google/dns-query"];

/// The resolvers in front of OpenVPN, by address only. A DoH host given by name would need a lookup first, and with a
/// plain `freedom` outbound that lookup goes to the system resolver, which this TUN answers with these same
/// resolvers: it never finishes.
pub const FRONTED_DNS: &[&str] = &["tcp://8.8.8.8", "https://1.1.1.1/dns-query"];

/// How long Xray waits for each resolver. A DoH lookup through a slow server took up to about 5 s in testing, and
/// expired answers are served while they refresh.
pub const DNS_TIMEOUT_MS: u64 = 4000;

/// A documentation address (RFC 5737) that nothing on the internet uses. A DNS query over TCP to it on port 53,
/// through the authenticated SOCKS port, goes to Xray's own DNS as the adapter's lookups do. The service asks it before
/// and after VPN mode goes live, so a server that carries traffic but not VPN mode's lookups isn't reported as working.
pub const DNS_CHECK_IP: std::net::Ipv4Addr = std::net::Ipv4Addr::new(192, 0, 2, 53);

pub const LAN_RANGES: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "224.0.0.0/4", "255.255.255.255/32", "fc00::/7", "fe80::/10", "ff00::/8"];

/// The authenticated local ports stay (the connect probe uses them). Xray binds its sockets to the physical adapter so they never
/// loop into the tunnel, answers DNS through the proxy, and blocks outside DNS with WFP filters it removes on exit.
pub fn tun_config(p: &Profile, local: &LocalInbound, tun: &TunOptions) -> Result<Value, ConfigError> {
    let proxy = match &tun.proxy_interface {
        // Names are looked up by Xray's own DNS: the system resolver is captured by this TUN, so it would loop back here.
        Some(name) => json!({ "tag": "proxy", "protocol": "freedom", "settings": { "domainStrategy": "UseIPv4" }, "streamSettings": { "sockopt": { "interface": name } } }),
        None => tun_outbound(p, tun.fragment.clone())?,
    };
    let mut cfg = assemble(proxy, &LocalInbound { system_port: None, ..local.clone() }, &crate::routing::Routing::default(), &Tuning::default());
    let gateway = std::net::Ipv4Addr::from(u32::from(tun.subnet.0) + 1);
    let leaks: Vec<&str> = if tun.block_leaks { vec!["dns", "misconfigtun"] } else { vec!["misconfigtun"] };
    let gateways: Vec<String> = std::iter::once(format!("{gateway}/{}", tun.subnet.1)).chain(tun.ipv6.then(|| TUN_IPV6.to_string())).collect();
    let routes: Vec<&str> = TUN_ROUTES.iter().copied().filter(|r| tun.ipv6 || !r.contains(':')).collect();
    cfg["inbounds"].as_array_mut().expect("inbounds").push(json!({
        "tag": "in-tun",
        "protocol": "tun",
        "settings": {
            "name": crate::netenv::OWN_ADAPTER,
            "desc": "TunRay",
            "mtu": tun.mtu,
            "gateway": gateways,
            "dns": tun.dns,
            "autoSystemRoutingTable": routes,
            "autoOutboundsInterface": tun.outbound_interface.as_deref().unwrap_or("auto"),
            "autoSystemWfpBlockLeak": leaks,
        },
        "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true },
    }));
    cfg["outbounds"].as_array_mut().expect("outbounds").push(json!({ "tag": "dns-out", "protocol": "dns" }));
    // Both resolvers are asked at once: asked one by one, a resolver the server reaches slowly would make every new
    // site wait out its timeout.
    let resolvers = if tun.proxy_interface.is_some() { FRONTED_DNS } else { TUN_DNS };
    let servers: Vec<Value> = resolvers.iter().map(|s| json!({ "address": s, "timeoutMs": DNS_TIMEOUT_MS })).collect();
    // Behind OpenVPN, or without IPv6 on the adapter, there's no IPv6 way out, so lookups answer with IPv4 only and
    // apps don't stall on IPv6.
    let strategy = if tun.proxy_interface.is_some() || !tun.ipv6 { "UseIPv4" } else { "UseIP" };
    let hosts: serde_json::Map<String, Value> = DOH_HOSTS.iter().map(|(name, ips)| (name.to_string(), json!(ips))).collect();
    cfg["dns"] = json!({ "tag": "dns-internal", "servers": servers, "hosts": hosts, "queryStrategy": strategy, "enableParallelQuery": true, "serveStale": true, "serveExpiredTTL": 3600 });
    if tun.proxy_interface.is_none() {
        with_via(&mut cfg, p, "proxy", &Shaping { fragment: tun.fragment.clone(), ..Default::default() }, None)?;
        with_decoy(&mut cfg, p, "proxy", Some(tun.outbound_interface.as_deref().unwrap_or(crate::decoy::REAL_ADAPTER)))?;
        pin_server(&mut cfg, p, &tun.server_ips);
    }
    if tun.proxy_interface.is_some()
        && let Some(o) = cfg["outbounds"].as_array_mut().expect("outbounds").iter_mut().find(|o| o["tag"] == "direct")
    {
        o["settings"] = json!({ "domainStrategy": "UseIPv4" });
    }
    let mut direct: Vec<&str> = vec!["127.0.0.0/8", "::1/128"];
    direct.extend(LAN_RANGES);
    let lan_tag = match &tun.lan_interface {
        Some(lan) => {
            cfg["outbounds"].as_array_mut().expect("outbounds").push(json!({ "tag": "lan", "protocol": "freedom", "streamSettings": { "sockopt": { "interface": lan } } }));
            "lan"
        }
        None => "direct",
    };
    cfg["routing"]["rules"] = json!([
        { "type": "field", "inboundTag": ["in-socks"], "ip": [format!("{DNS_CHECK_IP}/32")], "network": "tcp", "port": "53", "outboundTag": "dns-out" },
        { "type": "field", "inboundTag": ["in-tun"], "network": "udp", "port": "53", "outboundTag": "dns-out" },
        { "type": "field", "inboundTag": ["dns-internal"], "outboundTag": "proxy" },
        { "type": "field", "ip": direct, "outboundTag": lan_tag },
    ]);
    if let Some(ctl) = &tun.ctl {
        with_ctl(&mut cfg, ctl);
    }
    if let Some(port) = tun.metrics_port {
        with_metrics(&mut cfg, port);
    }
    Ok(cfg)
}

pub struct TestPlan {
    pub config: Value,
    pub ports: Vec<(String, Option<u16>)>,
}

pub fn test_config(profiles: &[Profile], free: &[u16], creds: &Credentials) -> TestPlan {
    test_config_via(profiles, free, creds, None, &Shaping::default())
}

/// A server on this PC or the local network. Binding to the real adapter, as is done around another VPN, buys nothing
/// there and stalls: Windows drops the first attempt to a loopback address from a bound socket and retries after ~3 s.
pub fn on_local_network(address: &str) -> bool {
    if address.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match address.trim_matches(|c| c == '[' || c == ']').parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
        Err(_) => false,
    }
}

pub fn test_config_via(profiles: &[Profile], free: &[u16], creds: &Credentials, iface: Option<&str>, shaping: &Shaping) -> TestPlan {
    let mut inbounds = Vec::new();
    let mut outbounds = Vec::new();
    let mut rules = Vec::new();
    let mut ports = Vec::new();
    let mut free = free.iter().copied();
    for (i, p) in profiles.iter().enumerate() {
        let out_tag = format!("o{i}");
        match outbound(p, &out_tag) {
            Ok(mut o) => {
                let chained = crate::chain::entry_of(p).is_some();
                if !chained {
                    shape(&mut o, p, shaping);
                }
                if let Some(name) = iface
                    && !on_local_network(&p.address)
                    && !chained
                {
                    o["streamSettings"]["sockopt"]["interface"] = json!(name);
                }
                // A server whose entry can't be built can't be reached, so it gets no port.
                let mut part = json!({ "outbounds": [o] });
                if with_via(&mut part, p, &out_tag, shaping, iface).and_then(|()| with_decoy(&mut part, p, &out_tag, iface)).is_err() {
                    ports.push((p.id.clone(), None));
                    continue;
                }
                let Some(port) = free.next() else {
                    ports.push((p.id.clone(), None));
                    continue;
                };
                let in_tag = format!("i{i}");
                inbounds.push(json!({ "tag": in_tag, "listen": "127.0.0.1", "port": port, "protocol": "socks",
                                      "settings": { "auth": "password", "accounts": [{ "user": creds.user, "pass": creds.pass }], "udp": false } }));
                outbounds.extend(part["outbounds"].as_array().cloned().unwrap_or_default());
                rules.push(json!({ "type": "field", "inboundTag": [in_tag], "outboundTag": out_tag }));
                ports.push((p.id.clone(), Some(port)));
            }
            Err(_) => ports.push((p.id.clone(), None)),
        }
    }
    outbounds.push(json!({ "tag": "block", "protocol": "blackhole" }));
    TestPlan { config: json!({ "log": { "loglevel": "error" }, "inbounds": inbounds, "outbounds": outbounds, "routing": { "rules": rules } }), ports }
}

const SECRET_KEYS: &[&str] =
    &["id", "encryption", "password", "pass", "user", "address", "serverName", "host", "path", "shortId", "secretKey", "publicKey", "endpoint", "serviceName", "authority", "spiderX", "mldsa65Verify"];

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

#[cfg(test)]
mod tests {
    use super::*;

    fn tun(link: &str, ips: &[&str]) -> Value {
        let p = crate::parse::parse_link(link).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        tun_config(&p, &local, &TunOptions { server_ips: ips.iter().map(|i| i.parse().unwrap()).collect(), ..Default::default() }).unwrap()
    }

    const NAMED: &str = "vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@srv.example.net:443?type=tcp&security=none&encryption=none#n";

    #[test]
    fn a_named_server_is_pinned_to_one_address_family() {
        let c = tun(NAMED, &["2001:db8::1", "198.51.100.7", "198.51.100.8"]);
        assert_eq!(c["dns"]["hosts"]["srv.example.net"], json!(["198.51.100.7", "198.51.100.8"]));
        assert_eq!(c["outbounds"][0]["streamSettings"]["sockopt"]["domainStrategy"], "UseIPv4");
        let c = tun(NAMED, &["2001:db8::1"]);
        assert_eq!(c["dns"]["hosts"]["srv.example.net"], json!(["2001:db8::1"]));
        assert_eq!(c["outbounds"][0]["streamSettings"]["sockopt"]["domainStrategy"], "UseIPv6");
    }

    fn phone(link: &str, routing: &crate::routing::Routing, ipv6: bool) -> Value {
        let p = crate::parse::parse_link(link).unwrap();
        let tuning = Tuning { tun: Some(PhoneTun { mtu: 1500, ipv6 }), ..Default::default() };
        connect_config_tuned(&p, &LocalInbound::loopback(10880, 10881, Credentials::random()), routing, &tuning).unwrap()
    }

    #[test]
    fn a_phone_core_takes_the_vpn_interface_and_answers_its_lookups() {
        let c = phone(NAMED, &Default::default(), false);
        assert!(has_tun(&c));
        assert_eq!(c["dns"]["queryStrategy"], "UseIPv4");
        assert_eq!(phone(NAMED, &Default::default(), true)["dns"]["queryStrategy"], "UseIP");
        // The server's own name never goes through the server.
        assert_eq!(c["dns"]["servers"][0], json!({ "address": "localhost", "domains": ["full:srv.example.net"], "skipFallback": true }));
        let by_ip = phone("ss://YWVzLTEyOC1nY206cHc@198.51.100.7:8388#n", &Default::default(), false);
        assert_ne!(by_ip["dns"]["servers"][0]["address"], "localhost");
        let p = crate::parse::parse_link(NAMED).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        assert!(!has_tun(&connect_config_tuned(&p, &local, &Default::default(), &Tuning::default()).unwrap()));
    }

    #[test]
    fn phone_rules_answer_dns_first_and_keep_the_users_rules_last() {
        let rules = phone_rules(&Default::default());
        let tags: Vec<&str> = rules.iter().take(5).map(|r| r["outboundTag"].as_str().unwrap()).collect();
        assert_eq!(tags, ["dns-out", "proxy", "dns-out", "block", "direct"]);
        assert!(rules[4]["ip"].as_array().unwrap().contains(&json!("192.168.0.0/16")));
        let iranian = crate::routing::Routing {
            rules: vec![crate::routing::Rule { id: "1".into(), matcher: "domain:ir".into(), action: crate::routing::Action::Direct, enabled: true, preset: None }],
            ..Default::default()
        };
        assert_eq!(phone_rules(&iranian)[..5], rules[..5]);
        assert!(phone_rules(&iranian).len() > rules.len());
        assert_eq!(phone(NAMED, &iranian, false)["routing"]["rules"], Value::Array(phone_rules(&iranian)));
    }

    const UUID: &str = "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10";
    const PBK: &str = "q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM";

    fn fragmented() -> Shaping {
        Shaping { fragment: Some(Fragment::default()), ..Default::default() }
    }

    fn proxy_of(link: &str, tuning: &Tuning) -> Value {
        let p = crate::parse::parse_link(link).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        let cfg = connect_config_tuned(&p, &local, &crate::routing::Routing::default(), tuning).unwrap();
        cfg["outbounds"][0].clone()
    }

    #[test]
    fn the_fragment_goes_on_tls_and_reality_over_tcp_only() {
        let split = [
            format!("vless://{UUID}@203.0.113.1:443?type=tcp&security=reality&pbk={PBK}&sni=a.example&flow=xtls-rprx-vision#r"),
            format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example#ws"),
            format!("vless://{UUID}@203.0.113.1:443?type=grpc&serviceName=s&security=tls&sni=a.example#g"),
            format!("vless://{UUID}@203.0.113.1:443?type=httpupgrade&path=%2Fu&security=tls&sni=a.example#hu"),
            format!("vless://{UUID}@203.0.113.1:443?type=xhttp&path=%2Fx&security=reality&pbk={PBK}&sni=a.example#x"),
            "trojan://pw@203.0.113.1:443?sni=a.example#t".to_string(),
        ];
        let tuning = Tuning { shaping: fragmented(), ..Default::default() };
        for l in &split {
            let o = proxy_of(l, &tuning);
            assert_eq!(o["streamSettings"]["finalmask"]["tcp"], json!([Fragment::default().mask()]), "{l}");
        }
        let left = [
            format!("vless://{UUID}@203.0.113.1:443?type=tcp&security=none#plain"),
            format!("vless://{UUID}@203.0.113.1:443?type=kcp&security=tls&sni=a.example#kcp"),
            format!("vless://{UUID}@203.0.113.1:443?type=xhttp&path=%2Fx&security=tls&sni=a.example&alpn=h3#x3"),
            "hy2://pw@203.0.113.1:443?sni=a.example#hy".to_string(),
            "ss://YWVzLTI1Ni1nY206cHc@203.0.113.1:8388#ss".to_string(),
        ];
        for l in &left {
            let o = proxy_of(l, &tuning);
            assert!(o["streamSettings"]["finalmask"].get("tcp").is_none(), "{l}");
        }
    }

    #[test]
    fn no_shaping_builds_the_same_config_as_before() {
        let links = [
            format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example#ws"),
            format!("vless://{UUID}@203.0.113.1:443?type=tcp&security=reality&pbk={PBK}&sni=a.example#r"),
            "hy2://pw@203.0.113.1:443?sni=a.example&obfs=salamander&obfs-password=m#hy".to_string(),
        ];
        for l in &links {
            let p = crate::parse::parse_link(l).unwrap();
            let mut plain = outbound(&p, "proxy").unwrap();
            shape(&mut plain, &p, &Shaping::default());
            assert_eq!(plain, outbound(&p, "proxy").unwrap(), "{l}");
        }
        let o = proxy_of(&links[0], &Tuning::default());
        assert!(o["streamSettings"].get("finalmask").is_none());
        assert!(o["streamSettings"]["tlsSettings"].get("fingerprint").is_none());
    }

    #[test]
    fn the_adapter_binding_stays_with_the_fragment() {
        let tuning = Tuning { shaping: fragmented(), interface: Some("Wi-Fi".into()), ..Default::default() };
        let o = proxy_of(&format!("vless://{UUID}@203.0.113.1:443?type=tcp&security=reality&pbk={PBK}&sni=a.example#r"), &tuning);
        assert_eq!(o["streamSettings"]["sockopt"]["interface"], "Wi-Fi");
        assert!(o["streamSettings"]["finalmask"]["tcp"].is_array());
        let p = crate::parse::parse_link(&format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example#ws")).unwrap();
        let plan = test_config_via(std::slice::from_ref(&p), &[20000], &Credentials::random(), Some("Wi-Fi"), &fragmented());
        assert_eq!(plan.config["outbounds"][0]["streamSettings"]["sockopt"]["interface"], "Wi-Fi");
        assert!(plan.config["outbounds"][0]["streamSettings"]["finalmask"]["tcp"].is_array());
    }

    #[test]
    fn the_default_fingerprint_fills_only_links_without_one() {
        let tuning = Tuning { shaping: Shaping { fingerprint: "firefox".into(), ..Default::default() }, ..Default::default() };
        let none = proxy_of(&format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example#ws"), &tuning);
        assert_eq!(none["streamSettings"]["tlsSettings"]["fingerprint"], "firefox");
        let own = proxy_of(&format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example&fp=safari#ws"), &tuning);
        assert_eq!(own["streamSettings"]["tlsSettings"]["fingerprint"], "safari");
        let hy = proxy_of("hy2://pw@203.0.113.1:443?sni=a.example#hy", &tuning);
        assert!(hy["streamSettings"]["tlsSettings"].get("fingerprint").is_none());
        let p = crate::parse::parse_link(&format!("vless://{UUID}@203.0.113.1:443?type=ws&path=%2Fw&security=tls&sni=a.example#ws")).unwrap();
        let filled = crate::antifilter::with_fingerprint(&p, "chrome");
        assert!(matches!(&filled.security, Security::Tls { fingerprint: Some(f), .. } if f == "chrome"));
        assert_eq!(filled.id, p.id, "the copy keeps the saved server's id");
    }

    #[test]
    fn mkcp_seed_and_header_become_masks() {
        let of = |q: &str| proxy_of(&format!("vless://{UUID}@203.0.113.1:443?type=kcp{q}#k"), &Tuning::default())["streamSettings"].clone();
        let bare = of("");
        assert_eq!((&bare["network"], &bare["finalmask"]), (&json!("kcp"), &json!({ "udp": [{ "type": "mkcp-legacy" }] })));
        assert_eq!(
            of("&seed=s33d&headerType=wechat-video")["finalmask"]["udp"],
            json!([{ "type": "mkcp-legacy", "settings": { "value": "s33d" } }, { "type": "mkcp-legacy", "settings": { "header": "wechat" } }])
        );
        let odd = crate::parse::parse_link(&format!("vless://{UUID}@203.0.113.1:443?type=kcp&headerType=odd#k")).unwrap();
        assert_eq!(outbound(&odd, "proxy"), Err(ConfigError::Unsupported("This mKCP header type")));
    }

    #[test]
    fn gecko_is_salamander_with_packet_sizes() {
        let mask = |q: &str| proxy_of(&format!("hy2://pw@203.0.113.1?sni=a.example&obfs=gecko&obfs-password=mask1234{q}#g"), &Tuning::default())["streamSettings"]["finalmask"]["udp"][0].clone();
        assert_eq!(mask(""), json!({ "type": "salamander", "settings": { "password": "mask1234", "packetSize": "512-1200" } }));
        assert_eq!(mask("&minPacketSize=600&maxPacketSize=900")["settings"]["packetSize"], "600-900");
        assert_eq!(mask("&minPacketSize=9000&maxPacketSize=100")["settings"]["packetSize"], "512-1200", "sizes Xray would refuse fall back");
    }

    #[test]
    fn port_hopping_comes_last_among_the_udp_masks() {
        let hop = proxy_of("hy2://pw@203.0.113.1:443,20000-30000?sni=a.example&obfs=salamander&obfs-password=m&hop-interval=15#hy", &Tuning::default());
        let udp = &hop["streamSettings"]["finalmask"]["udp"];
        assert_eq!(udp[1], json!({ "type": "udphop", "settings": { "mode": "intervalLocal,intervalRemote", "interval": "15-15", "remotePorts": "443,20000-30000" } }));
        assert_eq!(udp[0]["type"], "salamander");
        assert_eq!(hop["settings"]["port"], 443);
        let bare = proxy_of("hy2://pw@203.0.113.1:20000-20010?sni=a.example#hy", &Tuning::default());
        assert_eq!(bare["streamSettings"]["finalmask"]["udp"].as_array().unwrap().len(), 1);
        assert_eq!(bare["streamSettings"]["finalmask"]["udp"][0]["settings"]["interval"], "30-30");
        // A list saved before this version that doesn't pass the check is left out.
        let mut p = crate::parse::parse_link("hy2://pw@203.0.113.1:443?sni=a.example#hy").unwrap();
        p.extra.insert("mport".into(), "env:X".into());
        assert!(outbound(&p, "proxy").unwrap()["streamSettings"].get("finalmask").is_none());
    }

    #[test]
    fn vpn_mode_keeps_the_server_pin_with_the_fragment() {
        let p = crate::parse::parse_link(&format!("vless://{UUID}@srv.example.net:443?type=tcp&security=reality&pbk={PBK}&sni=a.example#r")).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        let opts = TunOptions { server_ips: vec!["198.51.100.7".parse().unwrap()], fragment: Some(Fragment::default()), ..Default::default() };
        let c = tun_config(&p, &local, &opts).unwrap();
        assert_eq!(c["outbounds"][0]["streamSettings"]["sockopt"]["domainStrategy"], "UseIPv4");
        assert_eq!(c["outbounds"][0]["streamSettings"]["finalmask"]["tcp"], json!([Fragment::default().mask()]));
        let without = tun_config(&p, &local, &TunOptions { server_ips: vec!["198.51.100.7".parse().unwrap()], ..Default::default() }).unwrap();
        assert!(without["outbounds"][0]["streamSettings"].get("finalmask").is_none());
    }

    #[test]
    fn a_server_given_by_address_is_left_alone() {
        let c = tun("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@198.51.100.7:443?type=tcp&security=none&encryption=none#a", &["198.51.100.7"]);
        assert!(c["dns"]["hosts"].get("198.51.100.7").is_none());
        assert_eq!(c["dns"]["hosts"].as_object().unwrap().len(), DOH_HOSTS.len());
        assert!(c["outbounds"][0]["streamSettings"].get("sockopt").is_none());
    }

    #[test]
    fn the_doh_names_are_answered_without_a_lookup() {
        let c = tun(NAMED, &["198.51.100.7"]);
        assert_eq!(c["dns"]["hosts"]["dns.google"], json!(["8.8.8.8", "8.8.4.4"]));
        assert_eq!(c["dns"]["hosts"]["cloudflare-dns.com"], json!(["1.1.1.1", "1.0.0.1"]));
        // The server's own pin sits beside them.
        assert_eq!(c["dns"]["hosts"]["srv.example.net"], json!(["198.51.100.7"]));
        // Every resolver given by name has an entry.
        for s in TUN_DNS {
            let host = s.split("://").nth(1).unwrap().split('/').next().unwrap();
            assert!(host.parse::<std::net::IpAddr>().is_ok() || c["dns"]["hosts"].get(host).is_some(), "{s}");
        }
    }

    /// The four kinds of VPN-mode config: alone, without the kill switch, chained through another VPN, and in front of
    /// OpenVPN.
    fn every_mode() -> Vec<(&'static str, Value)> {
        let p = crate::parse::parse_link(NAMED).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        let ips = vec!["198.51.100.7".parse().unwrap()];
        let opts = [
            ("alone", TunOptions { server_ips: ips.clone(), ..Default::default() }),
            ("no kill switch", TunOptions { server_ips: ips.clone(), block_leaks: false, ..Default::default() }),
            ("chained", TunOptions { server_ips: ips.clone(), block_leaks: false, outbound_interface: Some("Other VPN".into()), lan_interface: Some("Ethernet".into()), ..Default::default() }),
            ("fronted", TunOptions { proxy_interface: Some("TunRay OpenVPN".into()), outbound_interface: Some("Ethernet".into()), ..Default::default() }),
        ];
        opts.into_iter().map(|(name, o)| (name, tun_config(&p, &local, &o).unwrap())).collect()
    }

    #[test]
    fn vpn_mode_races_two_resolvers_through_the_server() {
        for (mode, c) in every_mode() {
            let want = if mode == "fronted" { FRONTED_DNS } else { TUN_DNS };
            let servers = c["dns"]["servers"].as_array().unwrap();
            let addrs: Vec<&str> = servers.iter().map(|s| s["address"].as_str().unwrap()).collect();
            assert_eq!(addrs, want, "{mode}");
            assert!(servers.iter().all(|s| s["timeoutMs"] == DNS_TIMEOUT_MS), "{mode}");
            assert_eq!(c["dns"]["enableParallelQuery"], true, "{mode}");
            assert_eq!(c["dns"]["tag"], "dns-internal", "{mode}");
            // Plain DNS over TCP first, which any server that carries TCP passes on.
            assert_eq!(addrs[0], "tcp://8.8.8.8", "{mode}");
            let rules = c["routing"]["rules"].as_array().unwrap();
            let own = rules.iter().find(|r| r["inboundTag"] == json!(["dns-internal"])).unwrap();
            assert_eq!(own["outboundTag"], "proxy", "{mode}: Xray's own lookups go through the server");
        }
        // In front of OpenVPN a resolver given by name would be looked up through the system resolver, which loops.
        for s in FRONTED_DNS {
            let host = s.split("://").nth(1).unwrap().split('/').next().unwrap();
            assert!(host.parse::<std::net::IpAddr>().is_ok(), "{s}");
        }
    }

    #[test]
    fn the_dns_check_reaches_xrays_own_dns_from_the_socks_port_only() {
        for (mode, c) in every_mode() {
            let rules = c["routing"]["rules"].as_array().unwrap();
            assert_eq!(rules[0], json!({ "type": "field", "inboundTag": ["in-socks"], "ip": ["192.0.2.53/32"], "network": "tcp", "port": "53", "outboundTag": "dns-out" }), "{mode}");
            let socks = c["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-socks").unwrap();
            assert_eq!(socks["listen"], "127.0.0.1", "{mode}");
            assert_eq!(socks["settings"]["auth"], "password", "{mode}");
            // The adapter's own lookups still reach the same DNS.
            assert!(rules.iter().any(|r| r["inboundTag"] == json!(["in-tun"]) && r["port"] == "53" && r["outboundTag"] == "dns-out"), "{mode}");
            assert_eq!(c["outbounds"].as_array().unwrap().iter().filter(|o| o["tag"] == "dns-out").count(), 1, "{mode}");
        }
    }

    #[test]
    fn sniffing_still_routes_by_name_without_changing_the_address() {
        // The address an app connects to stays, so IP rules, the local network and the kill switch see it. The name
        // found by sniffing only picks the rule.
        for (mode, c) in every_mode() {
            let tun = c["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-tun").unwrap();
            assert_eq!(tun["sniffing"], json!({ "enabled": true, "destOverride": ["http", "tls", "quic"], "routeOnly": true }), "{mode}");
            let leaks = &tun["settings"]["autoSystemWfpBlockLeak"];
            assert_eq!(leaks.as_array().unwrap().iter().any(|l| l == "dns"), mode == "alone" || mode == "fronted", "{mode}");
        }
    }

    #[test]
    fn the_adapter_gets_an_ipv6_address_for_its_ipv6_routes() {
        let c = tun(NAMED, &[]);
        let tun = &c["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-tun").unwrap()["settings"];
        assert_eq!(tun["gateway"], json!(["172.19.0.1/30", TUN_IPV6]));
        let (ip, prefix) = TUN_IPV6.split_once('/').unwrap();
        let ip: std::net::Ipv6Addr = ip.parse().unwrap();
        assert!(ip.is_unique_local(), "a unique local source keeps IPv4 preferred");
        assert_eq!(prefix, "126");
        assert!(tun["autoSystemRoutingTable"].as_array().unwrap().iter().any(|r| r == "4000::/2"));
    }

    #[test]
    fn without_ipv6_the_adapter_gets_ipv4_only_and_misconfigtun_stays() {
        let p = crate::parse::parse_link(NAMED).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        for block_leaks in [true, false] {
            let c = tun_config(&p, &local, &TunOptions { ipv6: false, block_leaks, ..Default::default() }).unwrap();
            let tun = &c["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-tun").unwrap()["settings"];
            assert_eq!(tun["gateway"], json!(["172.19.0.1/30"]));
            let routes: Vec<&str> = tun["autoSystemRoutingTable"].as_array().unwrap().iter().filter_map(|r| r.as_str()).collect();
            assert!(routes.ends_with(&["64.0.0.0/2", "128.0.0.0/2", "192.0.0.0/2"]) && !routes.iter().any(|r| r.contains(':')), "{routes:?}");
            assert_eq!(routes.contains(&"0.0.0.0/2"), !cfg!(target_os = "macos"));
            // With no IPv6 route into the adapter, misconfigtun blocks IPv6 outside it.
            assert!(tun["autoSystemWfpBlockLeak"].as_array().unwrap().iter().any(|l| l == "misconfigtun"));
            assert_eq!(c["dns"]["queryStrategy"], "UseIPv4");
        }
    }

    #[test]
    fn only_hysteria2_servers_get_host_routes() {
        let ips: Vec<std::net::IpAddr> = vec!["2001:db8::1".parse().unwrap(), "198.51.100.7".parse().unwrap()];
        let hy = crate::parse::parse_link("hy2://pw@srv.example.net:443?sni=a.example#hy").unwrap();
        assert_eq!(server_routes(&hy, &ips), vec!["198.51.100.7".parse::<std::net::IpAddr>().unwrap()]);
        assert_eq!(server_routes(&hy, &ips[..1]), vec!["2001:db8::1".parse::<std::net::IpAddr>().unwrap()]);
        assert!(server_routes(&hy, &[]).is_empty());
        let by_ip = crate::parse::parse_link("hy2://pw@203.0.113.1:443?sni=a.example#hy").unwrap();
        assert_eq!(server_routes(&by_ip, &[]), vec!["203.0.113.1".parse::<std::net::IpAddr>().unwrap()]);
        let vless = crate::parse::parse_link(NAMED).unwrap();
        assert!(server_routes(&vless, &ips).is_empty());
    }

    #[test]
    fn traffic_counters_go_on_live_configs_only_and_stay_on_loopback() {
        let p = crate::parse::parse_link(&format!("vless://{UUID}@198.51.100.7:443?type=tcp&security=none&encryption=none#a")).unwrap();
        let local = LocalInbound::loopback(10880, 10881, Credentials::random());
        let live = connect_config_tuned(&p, &local, &crate::routing::Routing::default(), &Tuning { metrics_port: Some(10990), ..Default::default() }).unwrap();
        assert_eq!(live["metrics"], json!({ "tag": "metrics", "listen": "127.0.0.1:10990" }));
        assert_eq!(live["stats"], json!({}));
        assert_eq!(live["policy"]["system"], json!({ "statsInboundUplink": true, "statsInboundDownlink": true, "statsOutboundDownlink": true }));
        let tun = tun_config(&p, &local, &TunOptions { metrics_port: Some(10991), ..Default::default() }).unwrap();
        assert_eq!(tun["metrics"]["listen"], "127.0.0.1:10991");
        let plain = connect_config_tuned(&p, &local, &crate::routing::Routing::default(), &Tuning::default()).unwrap();
        let test = test_config(std::slice::from_ref(&p), &[10992], &Credentials::random()).config;
        for c in [&plain, &test, &tun_config(&p, &local, &TunOptions::default()).unwrap()] {
            assert!(c.get("metrics").is_none() && c.get("stats").is_none() && c.get("policy").is_none(), "{c}");
        }
    }
}
