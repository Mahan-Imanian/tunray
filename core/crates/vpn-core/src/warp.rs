// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Cloudflare WARP keys for MASQUE, made on this PC. Xray's MASQUE outbound connects with them but doesn't register a
//! device, so TunRay does what Cloudflare's app does: it registers a device, then enrols an ECDSA P-256 key for
//! MASQUE. This contacts Cloudflare's WARP API only when the user asks for new keys.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};

use crate::model::{Profile, Protocol, Security, Transport};

/// The address of WARP's registration API, and the API version Cloudflare's Android app uses.
pub const API: &str = "https://api.cloudflareclient.com/v0a4471";
/// The TLS name Cloudflare's own app sends. Blocked on IPv4 in Iran since December 2026, so any other name can be set.
pub const DEFAULT_SNI: &str = "consumer-masque.cloudflareclient.com";
/// WARP's MASQUE endpoints: HTTP/2 over TCP and HTTP/3 over QUIC, both on port 443.
pub const ENDPOINT_H2: &str = "162.159.198.2";
pub const ENDPOINT_H3: &str = "162.159.198.1";
/// The same over IPv6. HTTP/2 gets no tunnel from `::1`.
pub const ENDPOINT_H2_V6: &str = "2606:4700:103::2";
pub const ENDPOINT_H3_V6: &str = "2606:4700:103::1";
/// The `extra` field of a server whose HTTP/3 connection starts with something else, and its only value.
pub const OPENER: &str = "opener";
pub const OPENER_STUN: &str = "stun";
pub const PORT: u16 = 443;
pub const GROUP: &str = "WARP";

const TIMEOUT: Duration = Duration::from_secs(20);

/// The keys and addresses of one registered WARP device.
#[derive(Debug, Clone, PartialEq)]
pub struct Keys {
    pub private_key: String,
    pub public_key: String,
    pub address: Vec<String>,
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

/// Registers a new WARP device and enrols a MASQUE key for it, through `client`.
pub async fn register(client: &reqwest::Client) -> Result<Keys> {
    use rand::RngCore;
    let mut wg = [0u8; 32];
    let mut serial = [0u8; 8];
    rand::rng().fill_bytes(&mut wg);
    rand::rng().fill_bytes(&mut serial);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Cloudflare's app registers a WireGuard key first. It's never used: MASQUE gets its own key below.
    let reg = json!({
        "key": B64.encode(wg), "install_id": "", "fcm_token": "", "tos": timestamp(now), "model": "PC",
        "serial_number": hex::encode(serial), "os_version": "", "key_type": "curve25519", "tunnel_type": "wireguard", "locale": "en_US",
    });
    let account = answer(headers(client.post(format!("{API}/reg"))).timeout(TIMEOUT).body(reg.to_string()).send().await.context("WARP's registration couldn't be reached")?).await?;
    let id = account["id"].as_str().context("WARP's registration sent no device id")?;
    let token = account["token"].as_str().context("WARP's registration sent no token")?;

    let (private, public) = new_key()?;
    let enrol = json!({ "key": B64.encode(&public), "key_type": "secp256r1", "tunnel_type": "masque" });
    let device =
        answer(headers(client.patch(format!("{API}/reg/{id}"))).bearer_auth(token).timeout(TIMEOUT).body(enrol.to_string()).send().await.context("WARP's registration couldn't be reached")?).await?;
    keys_from(&device, &private)
}

/// The keys from the enrolment's answer.
fn keys_from(device: &Value, private: &[u8]) -> Result<Keys> {
    let cfg = &device["config"];
    let peer = &cfg["peers"][0];
    let public_key = bare_key(peer["public_key"].as_str().unwrap_or_default()).context("WARP's registration sent no endpoint key")?;
    let mut address = Vec::new();
    for (key, bits) in [("v4", 32), ("v6", 128)] {
        if let Some(a) = cfg["interface"]["addresses"][key].as_str().filter(|a| !a.is_empty()) {
            address.push(if a.contains('/') { a.to_string() } else { format!("{a}/{bits}") });
        }
    }
    if address.is_empty() {
        bail!("WARP's registration sent no address for this device");
    }
    Ok(Keys { private_key: B64.encode(private), public_key, address })
}

/// A PEM key as one line of base64, which Xray also reads. Server fields can't hold line breaks.
fn bare_key(pem: &str) -> Option<String> {
    let b64: String = pem.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("-----")).collect();
    B64.decode(&b64).ok().filter(|der| !der.is_empty()).map(|_| b64)
}

/// What the user picks for a WARP server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// HTTP/2 over TCP, or HTTP/3 over QUIC.
    pub http2: bool,
    /// The TLS name the network sees. Empty means Cloudflare's own.
    pub sni: String,
    /// Connect to WARP's IPv6 address.
    pub ipv6: bool,
    /// Start an HTTP/3 connection with a STUN request. HTTP/2 has no use for it.
    pub stun: bool,
}

impl Options {
    pub fn of(p: &Profile) -> Option<Self> {
        let Protocol::Masque { http2, .. } = &p.protocol else { return None };
        let sni = match &p.security {
            Security::Tls { sni: Some(s), .. } => s.clone(),
            _ => DEFAULT_SNI.into(),
        };
        Some(Self { http2: *http2, sni, ipv6: is_v6(&p.address), stun: opens_with_stun(p) })
    }

    fn endpoint(&self) -> &'static str {
        match (self.ipv6, self.http2) {
            (true, true) => ENDPOINT_H2_V6,
            (true, false) => ENDPOINT_H3_V6,
            (false, true) => ENDPOINT_H2,
            (false, false) => ENDPOINT_H3,
        }
    }

    fn mark_opener(&self, p: &mut Profile) {
        if self.stun && !self.http2 {
            p.extra.insert(OPENER.into(), OPENER_STUN.into());
        } else {
            p.extra.remove(OPENER);
        }
    }
}

fn is_v6(address: &str) -> bool {
    address.trim_matches(['[', ']']).parse::<std::net::Ipv6Addr>().is_ok()
}

/// Whether a server's connection starts with a STUN request.
pub fn opens_with_stun(p: &Profile) -> bool {
    matches!(p.protocol, Protocol::Masque { http2: false, .. }) && p.extra.get(OPENER).is_some_and(|o| o == OPENER_STUN)
}

/// Xray's mask that sends the STUN request before the first packet, twice like a client whose first one got no
/// answer, and again when the connection has been silent for 15 seconds.
pub fn stun_mask() -> Value {
    let request = hex::encode(crate::stun::binding_request());
    let packet = json!({ "type": "hex", "packet": request, "delay": "5-15" });
    json!({ "type": "noise", "settings": { "reset": "15-15", "noise": [packet, packet] } })
}

/// A server for these keys.
pub fn profile(keys: &Keys, name: &str, o: &Options) -> Profile {
    let http2 = o.http2;

    let mut p = Profile {
        id: String::new(),
        name: name.to_string(),
        address: o.endpoint().to_string(),
        port: PORT,
        protocol: Protocol::Masque { private_key: keys.private_key.clone(), public_key: keys.public_key.clone(), address: keys.address.clone(), http2 },
        transport: if http2 { Transport::Tcp { header: None, host: None, path: None } } else { Transport::Udp },
        security: Security::Tls { sni: Some(sni_or_default(&o.sni)), alpn: Vec::new(), fingerprint: None, allow_insecure: false },
        extra: BTreeMap::new(),
        group: GROUP.into(),
    };
    o.mark_opener(&mut p);
    p.id = p.compute_id();
    p
}

fn sni_or_default(sni: &str) -> String {
    let s = sni.trim().trim_end_matches('.').to_ascii_lowercase();
    if s.is_empty() { DEFAULT_SNI.into() } else { s }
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

/// The same WARP server with other options. A server on one of WARP's own endpoints moves to the one that fits, and
/// one on another address keeps it until the user switches between IPv4 and IPv6. The id changes with it.
pub fn retuned(p: &Profile, o: &Options) -> Option<Profile> {
    let http2 = o.http2;
    let Protocol::Masque { private_key, public_key, address, .. } = &p.protocol else { return None };
    let mut out = p.clone();
    if [ENDPOINT_H2, ENDPOINT_H3, ENDPOINT_H2_V6, ENDPOINT_H3_V6].contains(&p.address.as_str()) || is_v6(&p.address) != o.ipv6 {
        out.address = o.endpoint().to_string();
    }
    out.protocol = Protocol::Masque { private_key: private_key.clone(), public_key: public_key.clone(), address: address.clone(), http2 };
    out.transport = if http2 { Transport::Tcp { header: None, host: None, path: None } } else { Transport::Udp };
    let fingerprint = match &p.security {
        Security::Tls { fingerprint, .. } => fingerprint.clone(),
        _ => None,
    };
    out.security = Security::Tls { sni: Some(sni_or_default(&o.sni)), alpn: Vec::new(), fingerprint, allow_insecure: false };
    o.mark_opener(&mut out);
    out.id = out.compute_id();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(retuned(&own, &Options::default()).unwrap().address, "162.159.198.9");
    }

    #[test]
    fn ipv6_moves_a_server_to_the_ipv6_endpoint_and_back() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        for (http2, endpoint) in [(true, ENDPOINT_H2_V6), (false, ENDPOINT_H3_V6)] {
            let v6 = Options { http2, ipv6: true, sni: "www.chess.com".into(), stun: false };
            let p = profile(&k, "WARP", &v6);
            assert_eq!(p.address, endpoint);
            assert_eq!(Options::of(&p).unwrap(), v6);
            let v4 = retuned(&p, &Options { ipv6: false, ..v6.clone() }).unwrap();
            assert_eq!(v4.address, if http2 { ENDPOINT_H2 } else { ENDPOINT_H3 });
            assert_eq!(retuned(&v4, &v6).unwrap().id, p.id);
            let mut own = v4.clone();
            own.address = "162.159.198.9".into();
            assert_eq!(retuned(&own, &v6).unwrap().address, endpoint);
        }
        let h3 = profile(&k, "WARP", &Options { ipv6: true, ..Default::default() });
        assert_eq!(crate::xray::config::server_routes(&h3, &[]), vec![ENDPOINT_H3_V6.parse::<std::net::IpAddr>().unwrap()]);
    }

    #[test]
    fn the_stun_opener_goes_only_with_http3_and_makes_another_server() {
        let k = keys_from(&enrolled(), b"key").unwrap();
        let on = Options { stun: true, ..Default::default() };
        let p = profile(&k, "WARP", &on);
        assert!(opens_with_stun(&p) && Options::of(&p).unwrap().stun);
        let plain = retuned(&p, &Options::default()).unwrap();
        assert!(!opens_with_stun(&plain));
        assert_ne!(plain.id, p.id);
        let mask = crate::xray::config::outbound(&p, "proxy").unwrap()["streamSettings"]["finalmask"].clone();
        assert!(mask.get("tcp").is_none());
        assert_eq!(mask["udp"][0]["type"], "noise");
        assert_eq!(mask["udp"][0]["settings"]["reset"], "15-15");
        assert!(mask["udp"][0]["settings"]["noise"][0]["packet"].as_str().unwrap().starts_with("0001"));
        assert!(crate::xray::config::outbound(&plain, "proxy").unwrap()["streamSettings"].get("finalmask").is_none());
        let h2 = retuned(&p, &Options { http2: true, ..on }).unwrap();
        assert!(!opens_with_stun(&h2) && !h2.extra.contains_key(OPENER));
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
