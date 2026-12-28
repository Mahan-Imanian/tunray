// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Protocol {
    Vless {
        id: String,
        flow: Option<String>,
        encryption: String,
    },
    Vmess {
        id: String,
        alter_id: u32,
        security: String,
    },
    Trojan {
        password: String,
    },
    Shadowsocks {
        method: String,
        password: String,
    },
    Hysteria2 {
        password: String,
        obfs: Option<String>,
        obfs_password: Option<String>,
    },
    Wireguard {
        secret_key: String,
        peer_public_key: String,
        address: Vec<String>,
        reserved: Option<Vec<u8>>,
        mtu: Option<u32>,
    },
    /// Cloudflare WARP over MASQUE (HTTP/2 or HTTP/3), run by Xray's own MASQUE outbound. The address is the WARP
    /// endpoint, and the TLS name in `Security::Tls` can be any name: Xray checks the endpoint by its key.
    Masque {
        /// This device's ECDSA P-256 key, PKCS #8 DER in base64.
        private_key: String,
        /// The endpoint's public key, PKIX DER in base64 or PEM, as WARP's registration gives it.
        public_key: String,
        /// This device's addresses inside WARP, one IPv4 and one IPv6 at most.
        address: Vec<String>,
        /// HTTP/2 over TCP when true, HTTP/3 over QUIC when false.
        http2: bool,
    },
    /// A SOCKS5 proxy. Without a user it signs in with no password.
    Socks {
        user: Option<String>,
        pass: Option<String>,
    },
    /// An HTTP proxy, plain or over TLS. It carries TCP only, never UDP.
    Http {
        user: Option<String>,
        pass: Option<String>,
    },
    /// An OpenVPN client config, already sanitised (see `parse::ovpn`), run by the service in VPN mode only.
    #[serde(rename = "openvpn")]
    OpenVpn {
        config: String,
        /// Needed when the config has `auth-user-pass`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auth: Option<OvpnAuth>,
        #[serde(default)]
        needs_auth: bool,
    },
}

/// The password is DPAPI-protected at rest (`dpapi:` + base64, see `secret`). The engine unprotects it only to hand it
/// to the service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OvpnAuth {
    pub username: String,
    pub password: String,
}

impl Protocol {
    pub fn name(&self) -> &'static str {
        match self {
            Protocol::Vless { .. } => "VLESS",
            Protocol::Vmess { .. } => "VMess",
            Protocol::Trojan { .. } => "Trojan",
            Protocol::Shadowsocks { .. } => "Shadowsocks",
            Protocol::Hysteria2 { .. } => "Hysteria2",
            Protocol::Wireguard { .. } => "WireGuard",
            Protocol::Masque { .. } => "WARP MASQUE",
            Protocol::Socks { .. } => "SOCKS",
            Protocol::Http { .. } => "HTTP",
            Protocol::OpenVpn { .. } => "OpenVPN",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Transport {
    Tcp { header: Option<String>, host: Option<String>, path: Option<String> },
    Ws { path: String, host: Option<String> },
    Grpc { service_name: String, multi: bool, authority: Option<String> },
    Xhttp { path: String, host: Option<String>, mode: Option<String>, extra: Option<serde_json::Value> },
    HttpUpgrade { path: String, host: Option<String> },
    Kcp { seed: Option<String>, header: Option<String> },
    Udp,
}

impl Transport {
    pub fn name(&self) -> &'static str {
        match self {
            Transport::Tcp { .. } => "TCP",
            Transport::Ws { .. } => "WebSocket",
            Transport::Grpc { .. } => "gRPC",
            Transport::Xhttp { .. } => "XHTTP",
            Transport::HttpUpgrade { .. } => "HTTPUpgrade",
            Transport::Kcp { .. } => "mKCP",
            Transport::Udp => "UDP",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Security {
    None,
    Tls { sni: Option<String>, alpn: Vec<String>, fingerprint: Option<String>, allow_insecure: bool },
    Reality { sni: String, fingerprint: String, public_key: String, short_id: String, spider_x: Option<String>, mldsa65_verify: Option<String> },
}

impl Security {
    pub fn name(&self) -> &'static str {
        match self {
            Security::None => "none",
            Security::Tls { .. } => "TLS",
            Security::Reality { .. } => "REALITY",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub protocol: Protocol,
    pub transport: Transport,
    pub security: Security,
    pub extra: BTreeMap<String, String>,
    #[serde(default)]
    pub group: String,
}

impl Profile {
    pub fn summary(&self) -> String {
        format!("{} · {} · {}", self.protocol.name(), self.transport.name(), self.security.name())
    }

    pub fn compute_id(&self) -> String {
        let mut h = Sha256::new();
        // An OpenVPN server is its config. Saved sign-in details don't make it a different server.
        if let Protocol::OpenVpn { config, .. } = &self.protocol {
            h.update(b"openvpn:");
            h.update(config.as_bytes());
            return hex::encode(&h.finalize()[..6]);
        }
        h.update(serde_json::to_vec(&(&self.address, self.port, &self.protocol, &self.transport, &self.security)).unwrap_or_default());
        // Two Hysteria2 links that differ only in their port list are different servers. Without one, ids stay as
        // they were before port lists existed.
        if let Protocol::Hysteria2 { .. } = &self.protocol
            && let Some(m) = self.extra.get("mport").filter(|m| !m.is_empty())
        {
            h.update(b"mport:");
            h.update(m.as_bytes());
        }
        if let Some(o) = crate::warp::opener(self) {
            h.update(b"opener:");
            h.update(o.as_bytes());
        }
        if matches!(self.protocol, Protocol::Masque { .. }) && crate::decoy::marked(self) {
            h.update(b"decoy");
        }
        hex::encode(&h.finalize()[..6])
    }
}

impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.summary())
    }
}
