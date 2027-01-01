// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Cloudflare WARP keys, made on this PC. Xray connects with them but doesn't register a device, so TunRay does what
//! Cloudflare's app does: it registers a device with a WireGuard key and, for MASQUE, enrols an ECDSA P-256 key after
//! that. This contacts Cloudflare's WARP API only when the user asks for new keys.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};

use crate::model::{Profile, Protocol, Security, Transport};
use crate::race::with_backup;

/// The address of WARP's registration API, and the API version Cloudflare's Android app uses.
pub const API: &str = "https://api.cloudflareclient.com/v0a4471";
/// The TLS name Cloudflare's own app sends. Blocked on IPv4 in Iran since December 2026, so any other name can be set.
pub const DEFAULT_SNI: &str = "consumer-masque.cloudflareclient.com";
/// WARP's MASQUE endpoints: HTTP/2 over TCP and HTTP/3 over QUIC, both on port 443 unless another is set.
pub const ENDPOINT_H2: &str = "162.159.198.2";
pub const ENDPOINT_H3: &str = "162.159.198.1";
/// The same over IPv6. HTTP/2 gets no tunnel from `::1`.
pub const ENDPOINT_H2_V6: &str = "2606:4700:103::2";
pub const ENDPOINT_H3_V6: &str = "2606:4700:103::1";
/// WARP's WireGuard endpoints, the ports it answers on (the first is the usual one) and its public key. The key is how
/// a WireGuard server is told to be WARP.
pub const ENDPOINT_WG: &str = "162.159.192.1";
/// One in another range, for networks that block the first one's.
pub const ENDPOINT_WG_2: &str = "188.114.96.1";
pub const ENDPOINT_WG_V6: &str = "2606:4700:d0::a29f:c001";
/// The first four are the ones Cloudflare documents, the others are from the list in warp-plus (MIT).
pub const WG_PORTS: [u16; 54] = [
    2408, 500, 1701, 4500, 854, 859, 864, 878, 880, 890, 891, 894, 903, 908, 928, 934, 939, 942, 943, 945, 946, 955, 968, 987, 988, 1002, 1010, 1014, 1018, 1070, 1074, 1180, 1387, 1843, 2371, 2506,
    3138, 3476, 3581, 3854, 4177, 4198, 4233, 5279, 5956, 7103, 7152, 7156, 7281, 7559, 8319, 8742, 8854, 8886,
];
pub const WG_PEER: &str = "bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=";
const WG_MTU: u32 = 1280;
/// The `extra` field of a server whose UDP connection starts with something else: a STUN request before QUIC, or
/// random packets before WireGuard.
pub const OPENER: &str = "opener";
pub const OPENER_STUN: &str = "stun";
pub const OPENER_NOISE: &str = "noise";
pub const PORT: u16 = 443;
/// The ports WARP answers MASQUE on, the usual one first. Cloudflare lists the others as fallbacks for networks that
/// block it.
pub const MASQUE_PORTS: [u16; 7] = [PORT, 8095, 1701, 4500, 4443, 8443, 500];
pub const GROUP: &str = "WARP";

/// The browser whose TLS hello a MASQUE server copies over HTTP/2.
const FINGERPRINT: &str = "firefox";

const TIMEOUT: Duration = Duration::from_secs(20);
pub(crate) const API_HOST: &str = "api.cloudflareclient.com";
/// Cloudflare addresses that serve the registration API too, for networks whose DNS gives a wrong one.
pub(crate) const API_ADDRESSES: [[u8; 4]; 2] = [[188, 114, 98, 7], [162, 159, 135, 1]];
/// How long one of those gets to connect.
const API_CONNECT: Duration = Duration::from_secs(6);
/// How long one way of registering has before the next is tried beside it.
pub const API_SLOW: Duration = Duration::from_secs(2);

/// The keys and addresses of one registered WARP device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keys {
    pub private_key: String,
    pub public_key: String,
    pub address: Vec<String>,
    /// The three bytes WARP wants in each WireGuard packet's reserved field. Empty for MASQUE.
    pub reserved: Vec<u8>,
}

/// The P-256 public key as PKIX (SubjectPublicKeyInfo) DER: the fixed header for id-ecPublicKey with prime256v1, then
/// the uncompressed point.
fn spki_p256(point: &[u8]) -> Vec<u8> {
    const HEADER: [u8; 26] = [0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];
    let mut der = HEADER.to_vec();
    der.extend_from_slice(point);
    der
}

/// A new device key: PKCS #8 DER of the private key, and PKIX DER of its public key.
pub fn new_key() -> Result<(Vec<u8>, Vec<u8>)> {
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).map_err(|_| anyhow::anyhow!("making a key failed"))?;
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).map_err(|_| anyhow::anyhow!("reading the new key failed"))?;
    Ok((pkcs8.as_ref().to_vec(), spki_p256(pair.public_key().as_ref())))
}

/// UTC time as `2026-12-12T10:04:05.000+00:00`, the form the registration takes for when the terms were accepted.
fn timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000+00:00", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn headers(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    req.header("User-Agent", "WARP for Android").header("CF-Client-Version", "a-6.35-4471").header("Content-Type", "application/json; charset=UTF-8")
}

async fn answer(resp: reqwest::Response) -> Result<Value> {
    let status = resp.status();
    let body: Value = resp.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if !status.is_success() {
        let why = body["errors"][0]["message"].as_str().map(str::to_string).unwrap_or_default();
        bail!("WARP's registration answered HTTP {}{}", status.as_u16(), if why.is_empty() { String::new() } else { format!(": {why}") });
    }
    Ok(body)
}

/// Registers a new WARP device straight from this PC: at the address DNS gives, and at other Cloudflare addresses when
/// that fails or is slow. The TLS certificate is checked as usual at each.
pub async fn register_direct(wireguard: bool) -> Result<Keys> {
    let at = |ip: Option<[u8; 4]>| async move {
        let builder = reqwest::Client::builder().no_proxy().connect_timeout(API_CONNECT);
        let builder = if let Some(ip) = ip { builder.resolve(API_HOST, (ip, 443).into()) } else { builder };
        register(&builder.build()?, wireguard).await
    };
    let [second, third] = API_ADDRESSES.map(Some);
    with_backup(API_SLOW, at(None), with_backup(API_SLOW, at(second), at(third))).await
}

/// An Xray config that sends traffic out directly with the TLS hello split. Some networks in Iran block WARP's sign-up by
/// reading that hello, and let it through split. Each port has its own way: the first asks DNS for the address, the others
/// go to the addresses in `API_ADDRESSES`, for networks that give a wrong one as well.
pub fn split_relay(ports: [u16; 3], creds: &crate::xray::config::Credentials) -> Value {
    split_relay_to(ports, creds, API_ADDRESSES.map(|ip| (ip, 443).into()))
}

fn split_relay_to(ports: [u16; 3], creds: &crate::xray::config::Credentials, [second, third]: [std::net::SocketAddr; 2]) -> Value {
    let ways = [(ports[0], None), (ports[1], Some(second)), (ports[2], Some(third))];
    let inbound = |port: u16| json!({ "listen": "127.0.0.1", "port": port, "tag": format!("in{port}"), "protocol": "socks", "settings": { "auth": "password", "accounts": [{ "user": creds.user, "pass": creds.pass }], "udp": false } });
    let outbound = |port: u16, to: Option<std::net::SocketAddr>| {
        let mut o = json!({ "protocol": "freedom", "tag": format!("out{port}"), "settings": { "domainStrategy": "UseIPv4" }, "streamSettings": { "finalmask": { "tcp": [crate::antifilter::Fragment::default().mask()] } } });
        if let Some(to) = to {
            o["settings"]["redirect"] = json!(to.to_string());
        }
        o
    };
    json!({
        "log": { "loglevel": "warning" },
        "inbounds": ways.map(|(port, _)| inbound(port)),
        "outbounds": ways.map(|(port, to)| outbound(port, to)),
        "routing": { "rules": ports.map(|port| json!({ "inboundTag": [format!("in{port}")], "outboundTag": format!("out{port}") })) },
    })
}

/// New keys straight from this PC, with the TLS hello split by a throwaway Xray.
pub async fn register_split(bin: &std::path::Path, wireguard: bool) -> Result<Keys> {
    use crate::xray::process::{free_ports, spawn, wait_port_or_exit};
    let creds = crate::xray::config::Credentials::random();
    let free = free_ports(3)?;
    let ports = [free[0], free[1], free[2]];
    let mut child = spawn(bin, &split_relay(ports, &creds)).await?;
    let r = async {
        for port in ports {
            wait_port_or_exit(&mut child, port, Duration::from_secs(5)).await?;
        }
        let at = |port: u16| {
            let proxy = reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass));
            async move { register(&reqwest::Client::builder().proxy(proxy?).connect_timeout(API_CONNECT).build()?, wireguard).await }
        };
        with_backup(API_SLOW, at(ports[0]), with_backup(API_SLOW, at(ports[1]), at(ports[2]))).await
    }
    .await;
    let _ = child.start_kill();
    r
}

/// New keys straight from this PC, behind a decoy hello, for networks that block the sign-up by its name.
pub async fn register_decoy(wireguard: bool) -> Result<Keys> {
    let relay = crate::decoy::relay().context("no decoy relay here")?;
    let proxy = reqwest::Proxy::all(format!("socks5h://-:{}@127.0.0.1:{}", relay.pass, relay.port))?;
    register(&reqwest::Client::builder().proxy(proxy).connect_timeout(TIMEOUT).build()?, wireguard).await
}

/// Registers a new WARP device through `client`, with a WireGuard key or with a MASQUE one.
pub async fn register(client: &reqwest::Client, wireguard: bool) -> Result<Keys> {
    use rand::RngCore;
    let mut wg = [0u8; 32];
    let mut serial = [0u8; 8];
    rand::rng().fill_bytes(&mut wg);
    rand::rng().fill_bytes(&mut serial);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Cloudflare's app registers a WireGuard key first. MASQUE never uses it and gets its own key below.
    let wg_public = x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(wg));
    let reg = json!({
        "key": B64.encode(wg_public.as_bytes()), "install_id": "", "fcm_token": "", "tos": timestamp(now), "model": "PC",
        "serial_number": hex::encode(serial), "os_version": "", "key_type": "curve25519", "tunnel_type": "wireguard", "locale": "en_US",
    });
    let account = answer(headers(client.post(format!("{API}/reg"))).timeout(TIMEOUT).body(reg.to_string()).send().await.context("WARP's registration couldn't be reached")?).await?;
    if wireguard {
        return wg_keys_from(&account, &wg);
    }
    let id = account["id"].as_str().context("WARP's registration sent no device id")?;
    let token = account["token"].as_str().context("WARP's registration sent no token")?;

    let (private, public) = new_key()?;
    let enrol = json!({ "key": B64.encode(&public), "key_type": "secp256r1", "tunnel_type": "masque" });
    let device =
        answer(headers(client.patch(format!("{API}/reg/{id}"))).bearer_auth(token).timeout(TIMEOUT).body(enrol.to_string()).send().await.context("WARP's registration couldn't be reached")?).await?;
    keys_from(&device, &private)
}

/// The MASQUE keys from the enrolment's answer.
fn keys_from(device: &Value, private: &[u8]) -> Result<Keys> {
    let cfg = &device["config"];
    let public_key = bare_key(cfg["peers"][0]["public_key"].as_str().unwrap_or_default()).context("WARP's registration sent no endpoint key")?;
    Ok(Keys { private_key: B64.encode(private), public_key, address: addresses(cfg)?, reserved: Vec::new() })
}

/// The WireGuard keys from the registration's answer.
fn wg_keys_from(account: &Value, private: &[u8; 32]) -> Result<Keys> {
    let cfg = &account["config"];
    let public_key = cfg["peers"][0]["public_key"].as_str().filter(|k| B64.decode(k).is_ok_and(|b| b.len() == 32)).context("WARP's registration sent no endpoint key")?;
    let reserved = cfg["client_id"].as_str().and_then(|c| B64.decode(c).ok()).filter(|b| b.len() == 3).context("WARP's registration sent no client id")?;
    Ok(Keys { private_key: B64.encode(private), public_key: public_key.to_string(), address: addresses(cfg)?, reserved })
}

/// This device's addresses inside WARP.
fn addresses(cfg: &Value) -> Result<Vec<String>> {
    let mut address = Vec::new();
    for (key, bits) in [("v4", 32), ("v6", 128)] {
        if let Some(a) = cfg["interface"]["addresses"][key].as_str().filter(|a| !a.is_empty()) {
            address.push(if a.contains('/') { a.to_string() } else { format!("{a}/{bits}") });
        }
    }
    if address.is_empty() {
        bail!("WARP's registration sent no address for this device");
    }
    Ok(address)
}

/// A PEM key as one line of base64, which Xray also reads. Server fields can't hold line breaks.
fn bare_key(pem: &str) -> Option<String> {
    let b64: String = pem.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("-----")).collect();
    B64.decode(&b64).ok().filter(|der| !der.is_empty()).map(|_| b64)
}

/// What the user picks for a WARP server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// WireGuard instead of MASQUE. It has its own keys, so a saved server can't change this.
    pub wireguard: bool,
    /// MASQUE's HTTP/2 over TCP, or HTTP/3 over QUIC.
    pub http2: bool,
    /// The TLS name the network sees. Empty means Cloudflare's own. WireGuard has none.
    pub sni: String,
    /// Connect to WARP's IPv6 address.
    pub ipv6: bool,
    /// Connect to WireGuard's second IPv4 address. IPv6 and MASQUE have no second one.
    pub second: bool,
    /// Start an HTTP/3 connection with a STUN request, or a WireGuard one with random packets. HTTP/2 has no use for it.
    pub opener: bool,
    /// WireGuard's opener is a STUN request, like HTTP/3's, instead of random packets.
    pub stun: bool,
    /// HTTP/2 starts with a decoy hello for an allowed site (see `decoy`).
    pub decoy: bool,
    /// The port, one of `WG_PORTS` for WireGuard or of `MASQUE_PORTS` for MASQUE. 0 means the usual one.
    pub port: u16,
    /// Another WARP address than the usual ones, as the automatic setup finds them. Empty for the usual one.
    pub address: String,
}

impl Options {
    pub fn of(p: &Profile) -> Option<Self> {
        let o = if is_warp_wg(p) {
            Self { wireguard: true, ipv6: is_v6(&p.address), second: p.address == ENDPOINT_WG_2, opener: opener(p).is_some(), stun: opener(p) == Some(OPENER_STUN), port: p.port, ..Default::default() }
        } else {
            let Protocol::Masque { http2, .. } = &p.protocol else { return None };
            let sni = match &p.security {
                Security::Tls { sni: Some(s), .. } => s.clone(),
                _ => DEFAULT_SNI.into(),
            };
            Self { http2: *http2, sni, ipv6: is_v6(&p.address), opener: opener(p).is_some(), decoy: *http2 && crate::decoy::marked(p), port: p.port, ..Default::default() }
        };
        // The usual endpoint of its kind stays empty. Any other address, also another kind's usual one, is its own.
        let address = if o.endpoint() == p.address { String::new() } else { p.address.clone() };
        Some(Self { address, ..o })
    }

    fn endpoint(&self) -> &str {
        if !self.address.is_empty() {
            return &self.address;
        }
        match (self.wireguard, self.http2, self.ipv6) {
            (true, _, false) if self.second => ENDPOINT_WG_2,
            (true, _, false) => ENDPOINT_WG,
            (true, _, true) => ENDPOINT_WG_V6,
            (_, true, false) => ENDPOINT_H2,
            (_, true, true) => ENDPOINT_H2_V6,
            (_, false, false) => ENDPOINT_H3,
            (_, false, true) => ENDPOINT_H3_V6,
        }
    }

    fn the_port(&self) -> u16 {
        match (self.port, self.wireguard) {
            (0, true) => WG_PORTS[0],
            (0, false) => PORT,
            (p, _) => p,
        }
    }

    /// Whether WARP answers this kind on the port asked for.
    pub fn port_ok(&self) -> bool {
        self.port == 0
            || match (self.wireguard, self.http2) {
                (true, _) => WG_PORTS.contains(&self.port),
                // MASQUE over HTTP/2 is only known to answer on 443.
                (false, true) => self.port == PORT,
                (false, false) => MASQUE_PORTS.contains(&self.port),
            }
    }

    /// Apps from before MASQUE had a port choice send WireGuard's usual port for it, which means MASQUE's usual one.
    pub fn from_old_app(mut self) -> Self {
        if !self.wireguard && !self.port_ok() && WG_PORTS.contains(&self.port) {
            self.port = 0;
        }
        self
    }

    fn mark_start(&self, p: &mut Profile) {
        if self.opener && (self.wireguard || !self.http2) {
            p.extra.insert(OPENER.into(), if self.wireguard && !self.stun { OPENER_NOISE } else { OPENER_STUN }.into());
        } else {
            p.extra.remove(OPENER);
        }
        if self.decoy && self.http2 && !self.wireguard {
            *p = crate::decoy::mark(p);
        } else {
            crate::decoy::unmark(p);
        }
    }
}

/// Whether `address` can be a WARP server's own address: an IP address, or empty for the usual one.
pub fn valid_address(address: &str) -> bool {
    address.is_empty() || address.parse::<std::net::IpAddr>().is_ok()
}

/// Whether this PC reaches a server over MASQUE, itself or as its entry. WARP's MASQUE edges leave some connections
/// without an answer at random: waiting longer on the same one doesn't help, and a new one usually works.
pub fn needs_redial(p: &Profile) -> bool {
    matches!(crate::chain::dialled(p).protocol, Protocol::Masque { .. })
}

/// New connections a server like that gets before it counts as not answering, and how long each gets.
pub const REDIALS: usize = 4;
pub const REDIAL_TIMEOUT: Duration = Duration::from_millis(4500);

fn is_v6(address: &str) -> bool {
    address.trim_matches(['[', ']']).parse::<std::net::Ipv6Addr>().is_ok()
}

fn is_warp_wg(p: &Profile) -> bool {
    matches!(&p.protocol, Protocol::Wireguard { peer_public_key, .. } if peer_public_key == WG_PEER)
}

/// What a server's connection starts with, if it isn't its own handshake: `OPENER_STUN` or `OPENER_NOISE`. HTTP/3
/// takes only the first, WireGuard either.
pub fn opener(p: &Profile) -> Option<&'static str> {
    let fits: &[&'static str] = match p.protocol {
        Protocol::Masque { http2: false, .. } => &[OPENER_STUN],
        Protocol::Wireguard { .. } => &[OPENER_NOISE, OPENER_STUN],
        _ => return None,
    };
    let o = p.extra.get(OPENER)?;
    fits.iter().copied().find(|f| f == o)
}

/// Xray's mask for a server's opener.
pub fn opener_mask(p: &Profile) -> Option<Value> {
    Some(if opener(p)? == OPENER_STUN { stun_mask() } else { noise_mask() })
}

/// Three packets of random bytes before WireGuard's first one, and again after 15 silent seconds. A filter that looks
/// at a connection's first packets then doesn't see WireGuard's handshake there.
fn noise_mask() -> Value {
    let packet = json!({ "rand": "40-180", "delay": "3-8" });
    json!({ "type": "noise", "settings": { "reset": "15-15", "noise": [packet, packet, packet] } })
}

/// Xray's mask that sends the STUN request before the first packet, twice like a client whose first one got no
/// answer, and again when the connection has been silent for 15 seconds.
fn stun_mask() -> Value {
    let request = hex::encode(crate::stun::binding_request());
    let packet = json!({ "type": "hex", "packet": request, "delay": "5-15" });
    json!({ "type": "noise", "settings": { "reset": "15-15", "noise": [packet, packet] } })
}

/// A server for these keys, which must be of the kind `o` asks for.
pub fn profile(keys: &Keys, name: &str, o: &Options) -> Profile {
    let http2 = o.http2;
    if o.wireguard {
        let mut p = Profile {
            id: String::new(),
            name: name.to_string(),
            address: o.endpoint().to_string(),
            port: o.the_port(),
            protocol: Protocol::Wireguard {
                secret_key: keys.private_key.clone(),
                peer_public_key: keys.public_key.clone(),
                address: keys.address.clone(),
                reserved: Some(keys.reserved.clone()),
                mtu: Some(WG_MTU),
            },
            transport: Transport::Udp,
            security: Security::None,
            extra: BTreeMap::new(),
            group: GROUP.into(),
        };
        o.mark_start(&mut p);
        p.id = p.compute_id();
        return p;
    }
    let mut p = Profile {
        id: String::new(),
        name: name.to_string(),
        address: o.endpoint().to_string(),
        port: o.the_port(),
        protocol: Protocol::Masque { private_key: keys.private_key.clone(), public_key: keys.public_key.clone(), address: keys.address.clone(), http2 },
        transport: if http2 { Transport::Tcp { header: None, host: None, path: None } } else { Transport::Udp },
        security: Security::Tls { sni: Some(sni_or_default(&o.sni)), alpn: Vec::new(), fingerprint: Some(FINGERPRINT.into()), allow_insecure: false },
        extra: BTreeMap::new(),
        group: GROUP.into(),
    };
    o.mark_start(&mut p);
    p.id = p.compute_id();
    p
}

fn sni_or_default(sni: &str) -> String {
    let s = sni.trim().trim_end_matches('.').to_ascii_lowercase();
    if s.is_empty() { DEFAULT_SNI.into() } else { s }
}

/// Cloudflare's own page that says how a request reached it. Asked by address, so IPv4 and no lookup.
pub const TRACE_URL: &str = "https://1.1.1.1/cdn-cgi/trace";
pub const TRACE_HOST: &str = "1.1.1.1";

/// What sites see of a connection.
#[derive(Debug, Clone, PartialEq)]
pub struct Exit {
    pub ip: String,
    /// Two letters, such as IR.
    pub country: Option<String>,
}

/// The exit, and whether the request came through WARP. XX is an unknown country and T1 is Tor.
fn exit_of(trace: &str) -> Option<(Exit, bool)> {
    let get = |key: &str| trace.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim).filter(|v| !v.is_empty());
    let country = get("loc").filter(|c| c.len() == 2 && *c != "XX" && c.bytes().all(|b| b.is_ascii_uppercase())).map(String::from);
    Some((Exit { ip: get("ip")?.parse::<std::net::IpAddr>().ok()?.to_string(), country }, matches!(get("warp"), Some("on" | "plus"))))
}

/// The IP address sites see through `proxy`, or the way Windows routes it, and whether it's WARP's.
pub async fn trace(proxy: Option<&str>) -> Result<(Exit, bool)> {
    trace_at(TRACE_URL, proxy).await
}

pub async fn trace_at(url: &str, proxy: Option<&str>) -> Result<(Exit, bool)> {
    let b = reqwest::Client::builder().timeout(Duration::from_secs(6));
    let client = match proxy {
        Some(p) => b.proxy(reqwest::Proxy::all(p)?),
        None => b.no_proxy(),
    }
    .build()?;
    let text = client.get(url).send().await?.error_for_status()?.text().await?;
    exit_of(&text).context("the answer had no address")
}

/// The same for the live WARP connection. A request that didn't come through WARP, such as one a routing rule sends out
/// directly, is an error.
pub async fn exit(proxy: Option<&str>) -> Result<Exit> {
    let (exit, warp) = trace(proxy).await?;
    anyhow::ensure!(warp, "the request didn't go through WARP");
    Ok(exit)
}

/// Whether `sni` can go in a TLS hello: a host name, not an address.
pub fn valid_sni(sni: &str) -> bool {
    let s = sni.trim().trim_end_matches('.');
    s.is_empty()
        || (s.len() <= 253
            && s.contains('.')
            && s.parse::<std::net::IpAddr>().is_err()
            && s.split('.').all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')))
}

/// The same WARP server with other options. The id changes with them. None for a server that isn't WARP, and for a
/// move between WireGuard and MASQUE, which need different keys.
pub fn retuned(p: &Profile, o: &Options) -> Option<Profile> {
    let http2 = o.http2;
    if o.wireguard {
        if !is_warp_wg(p) {
            return None;
        }
        let mut out = p.clone();
        out.address = o.endpoint().to_string();
        out.port = o.the_port();
        o.mark_start(&mut out);
        out.id = out.compute_id();
        return Some(out);
    }
    let Protocol::Masque { private_key, public_key, address, .. } = &p.protocol else { return None };
    let mut out = p.clone();
    out.address = o.endpoint().to_string();
    out.port = o.the_port();
    out.protocol = Protocol::Masque { private_key: private_key.clone(), public_key: public_key.clone(), address: address.clone(), http2 };
    out.transport = if http2 { Transport::Tcp { header: None, host: None, path: None } } else { Transport::Udp };
    let fingerprint = match &p.security {
        Security::Tls { fingerprint, .. } => fingerprint.clone(),
        _ => None,
    };
    out.security = Security::Tls { sni: Some(sni_or_default(&o.sni)), alpn: Vec::new(), fingerprint, allow_insecure: false };
    o.mark_start(&mut out);
    out.id = out.compute_id();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The network gives a wrong address for the sign-up's name and blocks that name in a whole hello. Only a known
    /// address with the hello split is left.
    #[tokio::test]
    async fn a_split_hello_goes_to_a_known_address_whatever_dns_says() {
        use tokio::io::AsyncReadExt;
        let cores = crate::xray::core::CoreStore::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
        let bin = match cores.active_binary() {
            Ok((_, bin)) => bin,
            Err(e) if std::env::var_os("CI").is_some() => panic!("no Xray: {e:#}"),
            Err(e) => return eprintln!("SKIPPED: no Xray in core/cores: {e:#}"),
        };
        let known = [tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(), tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap()];
        let creds = crate::xray::config::Credentials::random();
        let free = crate::xray::process::free_ports(3).unwrap();
        let mut cfg = split_relay_to([free[0], free[1], free[2]], &creds, [known[0].local_addr().unwrap(), known[1].local_addr().unwrap()]);
        // A real one is never on this PC, and Xray refuses those unless told otherwise.
        for o in cfg["outbounds"].as_array_mut().unwrap() {
            o["settings"]["finalRules"] = json!([{ "action": "allow" }]);
        }
        let mut child = crate::xray::process::spawn(&bin, &cfg).await.unwrap();
        for (port, server) in free[1..].iter().zip(&known) {
            crate::xray::process::wait_port_or_exit(&mut child, *port, Duration::from_secs(5)).await.unwrap();
            let proxy = reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)).unwrap();
            let client = reqwest::Client::builder().proxy(proxy).build().unwrap();
            // A name no DNS has, as good as a wrong answer.
            let asked = tokio::spawn(async move { client.get("https://sign-up.invalid/").send().await });
            let first = async {
                let (mut c, _) = server.accept().await.unwrap();
                let mut b = vec![0u8; 4096];
                let n = c.read(&mut b).await.unwrap();
                b.truncate(n);
                b
            };
            let first = tokio::time::timeout(Duration::from_secs(5), first).await.expect("nothing reached the known address");
            assert_eq!(first[0], 0x16, "a TLS hello");
            let (record, hello) = (u16::from_be_bytes([first[3], first[4]]) as u32, u32::from_be_bytes([0, first[6], first[7], first[8]]));
            assert!(record < hello, "the hello came whole: {record} of {hello} bytes");
            asked.abort();
        }
        let _ = child.start_kill();
    }

    #[test]
    fn the_terms_time_reads_as_a_utc_date() {
        assert_eq!(timestamp(0), "1970-01-01T00:00:00.000+00:00");
        assert_eq!(timestamp(1_796_000_645), "2026-11-30T01:04:05.000+00:00");
        assert_eq!(timestamp(951_782_400), "2000-02-29T00:00:00.000+00:00");
    }

    #[test]
    fn a_new_key_is_a_p256_key_with_its_public_half_in_pkix() {
        let (private, public) = new_key().unwrap();
        assert_eq!(public.len(), 91);
        assert_eq!(public[26], 0x04);
        assert!(private.len() > 100);
    }

    fn enrolled() -> Value {
        json!({ "config": {
            "peers": [{ "public_key": "-----BEGIN PUBLIC KEY-----\nMFkwEwYH\nKoZIzj0C\n-----END PUBLIC KEY-----\n", "endpoint": { "v4": "162.159.198.1:0", "v6": "[2606:4700:103::]:0" } }],
            "interface": { "addresses": { "v4": "172.16.0.2", "v6": "2606:4700:110:8a36::1" } },
        } })
    }

    fn h2_as(sni: &str) -> Options {
        Options { http2: true, sni: sni.into(), ..Default::default() }
    }

    #[test]
    fn the_enrolment_gives_keys_and_addresses() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        assert_eq!(k.address, ["172.16.0.2/32", "2606:4700:110:8a36::1/128"]);

        assert_eq!(k.private_key, B64.encode(b"key"));
        assert_eq!(k.public_key, "MFkwEwYHKoZIzj0C");
        let mut bare = enrolled();
        bare["config"]["interface"]["addresses"] = json!({});
        assert!(keys_from(&bare, b"key").is_err());
        let mut keyless = enrolled();
        keyless["config"]["peers"][0]["public_key"] = json!("-----BEGIN PUBLIC KEY-----\n-----END PUBLIC KEY-----");
        assert!(keys_from(&keyless, b"key").is_err());
    }

    #[test]
    fn a_server_picks_its_endpoint_by_transport_and_keeps_the_chosen_name() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let h2 = profile(&k, "WARP", &h2_as(" ChatGPT.com. "));
        assert_eq!((h2.address.as_str(), h2.port), (ENDPOINT_H2, 443));
        assert!(matches!(&h2.security, Security::Tls { sni: Some(s), .. } if s == "chatgpt.com"));
        let h3 = profile(&k, "WARP", &Options::default());
        assert_eq!(h3.address, ENDPOINT_H3);
        assert!(matches!(&h3.security, Security::Tls { sni: Some(s), .. } if s == DEFAULT_SNI));
        let back = retuned(&h3, &h2_as("chatgpt.com")).unwrap();
        assert_eq!(back.address, ENDPOINT_H2);
        assert_eq!(back.id, h2.id);
        let mut own = h2.clone();
        own.address = "162.159.198.9".into();
        let kept = Options { http2: false, ..Options::of(&own).unwrap() };
        assert_eq!(retuned(&own, &kept).unwrap().address, "162.159.198.9", "an own address stays until it's emptied");
        assert_eq!(retuned(&own, &Options { address: String::new(), ..kept }).unwrap().address, ENDPOINT_H3);
    }

    #[test]
    fn ipv6_moves_a_server_to_the_ipv6_endpoint_and_back() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        for (http2, endpoint) in [(true, ENDPOINT_H2_V6), (false, ENDPOINT_H3_V6)] {
            let v6 = Options { http2, ipv6: true, sni: "www.chess.com".into(), ..Default::default() };
            let p = profile(&k, "WARP", &v6);
            assert_eq!(p.address, endpoint);
            assert_eq!(Options::of(&p).unwrap(), Options { port: PORT, ..v6.clone() });
            let v4 = retuned(&p, &Options { ipv6: false, ..v6.clone() }).unwrap();
            assert_eq!(v4.address, if http2 { ENDPOINT_H2 } else { ENDPOINT_H3 });
            assert_eq!(retuned(&v4, &v6).unwrap().id, p.id);
        }
        let h3 = profile(&k, "WARP", &Options { ipv6: true, ..Default::default() });
        assert_eq!(crate::xray::config::server_routes(&h3, &[]), vec![ENDPOINT_H3_V6.parse::<std::net::IpAddr>().unwrap()]);
    }

    #[test]
    fn masque_keeps_the_port_and_address_it_was_given() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let h3 = Options { port: 8095, opener: true, address: ENDPOINT_H2.into(), sni: "chatgpt.com".into(), ..Default::default() };
        let p = profile(&k, "WARP", &h3);
        assert_eq!((p.address.as_str(), p.port), (ENDPOINT_H2, 8095));
        assert_eq!(Options::of(&p).unwrap(), h3, "another kind's usual address stays its own");
        assert_eq!(crate::xray::config::outbound(&p, "proxy").unwrap()["settings"], json!({ "address": ENDPOINT_H2, "port": 8095 }));
        let back = retuned(&p, &Options { port: 0, ..h3.clone() }).unwrap();
        assert_eq!(back.port, PORT);
        assert_ne!(back.id, p.id);
        assert_eq!(retuned(&back, &h3).unwrap().id, p.id);
        for port in MASQUE_PORTS {
            assert!(Options { port, ..Default::default() }.port_ok());
        }
        assert!(!Options { port: 2408, ..Default::default() }.port_ok(), "a WireGuard port isn't one MASQUE has");
        assert!(!Options { wireguard: true, port: 8095, ..Default::default() }.port_ok());
        assert!(Options { wireguard: true, port: 0, ..Default::default() }.port_ok());
        assert!(Options { http2: true, port: PORT, ..Default::default() }.port_ok());
        assert!(!Options { http2: true, port: 8095, ..Default::default() }.port_ok(), "HTTP/2 stays on 443");
        for http2 in [false, true] {
            let old = Options { http2, port: WG_PORTS[0], ..Default::default() }.from_old_app();
            assert_eq!(old.port, 0, "an older app's WireGuard port on MASQUE means the usual one");
        }
        assert_eq!(Options { http2: true, port: 4500, ..Default::default() }.from_old_app().port, 0);
        assert_eq!(Options { port: 4500, ..Default::default() }.from_old_app().port, 4500, "HTTP/3 has 4500");
        assert_eq!(Options { wireguard: true, port: 7559, ..Default::default() }.from_old_app().port, 7559);
        assert!(!Options { port: 9999, ..Default::default() }.from_old_app().port_ok(), "a port of neither kind is still refused");
    }

    #[test]
    fn the_stun_opener_goes_only_with_http3_and_makes_another_server() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let on = Options { opener: true, ..Default::default() };
        let p = profile(&k, "WARP", &on);
        assert!(opener(&p) == Some(OPENER_STUN) && Options::of(&p).unwrap().opener);
        let plain = retuned(&p, &Options::default()).unwrap();
        assert!(opener(&plain).is_none());
        assert_ne!(plain.id, p.id);
        let mask = crate::xray::config::outbound(&p, "proxy").unwrap()["streamSettings"]["finalmask"].clone();
        assert!(mask.get("tcp").is_none());
        assert_eq!(mask["udp"][0]["type"], "noise");
        assert_eq!(mask["udp"][0]["settings"]["reset"], "15-15");
        assert!(mask["udp"][0]["settings"]["noise"][0]["packet"].as_str().unwrap().starts_with("0001"));
        assert!(crate::xray::config::outbound(&plain, "proxy").unwrap()["streamSettings"].get("finalmask").is_none());
        let h2 = retuned(&p, &Options { http2: true, ..on }).unwrap();
        assert!(opener(&h2).is_none() && !h2.extra.contains_key(OPENER));
    }

    fn wg_account() -> Value {
        json!({ "config": {
            "client_id": "AQID",
            "peers": [{ "public_key": WG_PEER, "endpoint": { "host": "engage.cloudflareclient.com:2408" } }],
            "interface": { "addresses": { "v4": "172.16.0.2", "v6": "2606:4700:110:8a36::1" } },
        } })
    }

    #[test]
    fn the_registration_gives_wireguard_keys() {
        let k = wg_keys_from(&wg_account(), &[7; 32]).unwrap();
        assert_eq!(k, Keys { private_key: B64.encode([7; 32]), public_key: WG_PEER.into(), address: vec!["172.16.0.2/32".into(), "2606:4700:110:8a36::1/128".into()], reserved: vec![1, 2, 3] });
        for (field, bad) in [("client_id", json!("AQ==")), ("client_id", Value::Null), ("peers", json!([{ "public_key": "AQID" }]))] {
            let mut a = wg_account();
            a["config"][field] = bad;
            assert!(wg_keys_from(&a, &[7; 32]).is_err(), "{field}");
        }
    }

    #[test]
    fn a_wireguard_server_changes_port_address_and_opener_but_not_its_kind() {
        let k = wg_keys_from(&wg_account(), &[7; 32]).unwrap();
        let on = Options { wireguard: true, opener: true, ..Default::default() };
        let p = profile(&k, "WARP", &on);
        assert_eq!((p.address.as_str(), p.port), (ENDPOINT_WG, 2408));
        assert_eq!(Options::of(&p).unwrap(), Options { port: 2408, ..on.clone() });
        let o = crate::xray::config::outbound(&p, "proxy").unwrap();
        assert_eq!(o["settings"]["reserved"], json!([1, 2, 3]));
        assert_eq!(o["settings"]["mtu"], 1280);
        assert_eq!(o["settings"]["noKernelTun"], cfg!(target_os = "linux"));
        assert_eq!(o["settings"]["peers"][0], json!({ "publicKey": WG_PEER, "endpoint": "162.159.192.1:2408" }));
        assert_eq!(o["streamSettings"]["finalmask"]["udp"][0]["settings"]["noise"].as_array().unwrap().len(), 3);
        assert_eq!(crate::xray::config::server_routes(&p, &[]), vec![ENDPOINT_WG.parse::<std::net::IpAddr>().unwrap()]);

        let v6 = retuned(&p, &Options { wireguard: true, ipv6: true, port: 500, ..Default::default() }).unwrap();
        assert_eq!((v6.address.as_str(), v6.port), (ENDPOINT_WG_V6, 500));
        let o = crate::xray::config::outbound(&v6, "proxy").unwrap();
        assert_eq!(o["settings"]["peers"][0]["endpoint"], "[2606:4700:d0::a29f:c001]:500");
        assert!(o["streamSettings"].get("finalmask").is_none());
        assert_eq!(retuned(&v6, &on).unwrap().id, p.id);
        assert_ne!(retuned(&p, &Options { opener: false, ..on.clone() }).unwrap().id, p.id);

        let mut own = p.clone();
        let second = retuned(&p, &Options { second: true, ..on.clone() }).unwrap();
        assert_eq!(second.address, ENDPOINT_WG_2);
        assert!(Options::of(&second).unwrap().second);
        assert_eq!(retuned(&second, &on).unwrap().id, p.id);
        (own.address, own.port) = ("188.114.97.9".into(), 854);
        let kept = retuned(&own, &Options { opener: false, ..Options::of(&own).unwrap() }).unwrap();
        assert_eq!((kept.address.as_str(), kept.port), ("188.114.97.9", 854), "one on its own address keeps it and its port");
        assert!(retuned(&p, &Options::default()).is_none(), "a WireGuard key can't run MASQUE");
        assert!(retuned(&profile(&keys_from(&enrolled(), b"key").unwrap(), "WARP", &Options::default()), &on).is_none());
        if let Protocol::Wireguard { peer_public_key, .. } = &mut own.protocol {
            *peer_public_key = "cHVi".into();
        }
        assert!(Options::of(&own).is_none() && retuned(&own, &on).is_none(), "someone else's WireGuard server isn't WARP");
    }

    #[test]
    fn a_wireguard_share_link_keeps_the_opener() {
        let k = wg_keys_from(&wg_account(), &[7; 32]).unwrap();
        for (stun, want) in [(false, OPENER_NOISE), (true, OPENER_STUN)] {
            let o = Options { wireguard: true, opener: true, stun, port: 7559, ..Default::default() };
            let p = profile(&k, "WARP", &o);
            let back = crate::parse::parse_link(&crate::share::to_link(&p).unwrap()).unwrap();
            assert_eq!(back.id, p.id);
            assert_eq!(opener(&back), Some(want));
            assert_eq!(Options::of(&back).unwrap(), o);
        }
    }

    #[test]
    fn an_http2_server_keeps_its_decoy() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let on = Options { http2: true, sni: "chatgpt.com".into(), decoy: true, port: PORT, ..Default::default() };
        let p = profile(&k, "WARP", &on);
        assert!(crate::decoy::marked(&p));
        assert_eq!(Options::of(&p).unwrap(), on);
        let saved: Profile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(Options::of(&saved).unwrap(), on);
        let off = retuned(&p, &Options { decoy: false, ..on.clone() }).unwrap();
        assert!(!crate::decoy::marked(&off) && off.id != p.id);
        assert_eq!(retuned(&off, &on).unwrap().id, p.id);
        let h3 = retuned(&p, &Options { http2: false, ..on }).unwrap();
        assert!(!crate::decoy::marked(&h3), "HTTP/3 has no TLS hello over TCP");
    }

    #[test]
    fn wireguard_can_start_like_a_call_too() {
        let k = wg_keys_from(&wg_account(), &[7; 32]).unwrap();
        let noise = profile(&k, "WARP", &Options { wireguard: true, opener: true, ..Default::default() });
        let stun = retuned(&noise, &Options { wireguard: true, opener: true, stun: true, ..Default::default() }).unwrap();
        assert_ne!(stun.id, noise.id);
        let mask = crate::xray::config::outbound(&stun, "proxy").unwrap()["streamSettings"]["finalmask"]["udp"][0].clone();
        assert!(mask["settings"]["noise"][0]["packet"].as_str().unwrap().starts_with("0001"), "a STUN request goes first");
        let off = retuned(&stun, &Options { wireguard: true, stun: true, ..Default::default() }).unwrap();
        assert!(opener(&off).is_none() && !Options::of(&off).unwrap().stun, "no opener means no STUN either");
        let mut h2 = profile(&keys_from(&enrolled(), b"key").unwrap(), "WARP", &Options { http2: true, ..Default::default() });
        h2.extra.insert(OPENER.into(), OPENER_STUN.into());
        assert!(opener(&h2).is_none(), "HTTP/2 has no opener");
        let mut h3 = retuned(&h2, &Options::default()).unwrap();
        h3.extra.insert(OPENER.into(), OPENER_NOISE.into());
        assert!(opener(&h3).is_none(), "HTTP/3 starts with STUN only");
    }

    #[test]
    fn a_servers_own_address_is_an_ip_address() {
        for ok in ["", "188.114.99.100", "2606:4700:d0::1"] {
            assert!(valid_address(ok), "{ok}");
        }
        for bad in ["engage.cloudflareclient.com", "1.2.3", "1.1.1.1:80"] {
            assert!(!valid_address(bad), "{bad}");
        }
    }

    #[test]
    fn the_exit_counts_only_through_warp() {
        let trace = |warp: &str| format!("fl=1f1\nh=1.1.1.1\nip=104.28.214.164\nts=1\ncolo=FRA\nloc=IR\nwarp={warp}\ngateway=off\n");
        let seen = Exit { ip: "104.28.214.164".into(), country: Some("IR".into()) };
        assert_eq!(exit_of(&trace("on")), Some((seen.clone(), true)));
        assert!(exit_of(&trace("plus")).is_some_and(|(_, warp)| warp));
        assert_eq!(exit_of(&trace("off")), Some((seen, false)), "the user's own address isn't WARP's");
        for unknown in ["XX", "T1", "", "<b>"] {
            assert_eq!(exit_of(&trace("off").replace("loc=IR", &format!("loc={unknown}"))).unwrap().0.country, None);
        }
        assert_eq!(exit_of("<html>blocked</html>"), None);
    }

    #[test]
    fn only_host_names_go_in_the_hello() {
        for ok in ["", "chatgpt.com", "www.speedtest.net."] {
            assert!(valid_sni(ok), "{ok}");
        }
        for bad in ["1.1.1.1", "localhost", "a..b", "-a.com", "a b.com", "x.y/z"] {
            assert!(!valid_sni(bad), "{bad}");
        }
    }

    #[test]
    fn xray_gets_a_masque_outbound_over_http2_or_http3() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let mut h2 = profile(&k, "WARP", &h2_as("chatgpt.com"));
        if let Security::Tls { fingerprint, .. } = &mut h2.security {
            *fingerprint = Some("firefox".into());
        }
        let o = crate::xray::config::outbound(&h2, "proxy").unwrap();
        assert_eq!(o["protocol"], "masque");
        assert_eq!(o["settings"], json!({ "address": ENDPOINT_H2, "port": 443 }));
        let st = &o["streamSettings"];
        assert_eq!(st["network"], "masque");
        assert_eq!(st["masqueSettings"]["warp"]["address"], json!(k.address));
        assert_eq!(st["tlsSettings"]["serverName"], "chatgpt.com");
        assert_eq!(st["tlsSettings"]["alpn"], json!(["h2"]));
        assert_eq!(st["tlsSettings"]["fingerprint"], "firefox");
        let h3 = retuned(&h2, &Options { sni: "chatgpt.com".into(), ..Default::default() }).unwrap();
        let st = crate::xray::config::outbound(&h3, "proxy").unwrap()["streamSettings"].clone();
        assert!(st["tlsSettings"].get("alpn").is_none() && st["tlsSettings"].get("fingerprint").is_none());
        assert_eq!(crate::xray::config::server_routes(&h3, &[]), vec![ENDPOINT_H3.parse::<std::net::IpAddr>().unwrap()]);
        assert!(crate::xray::config::server_routes(&h2, &[]).is_empty());
    }
}
