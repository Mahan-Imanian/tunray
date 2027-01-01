// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Reads the certificate a TLS server shows, so a server with its own certificate can be pinned. Xray dropped
//! `allowInsecure`, so links with insecure=1 only work once the certificate's SHA-256 is pinned (`pcs`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};

use crate::model::{Profile, Protocol, Security, Transport};

/// Accepts any certificate and keeps the first one, the server's own. Nothing sent over this connection matters: it
/// closes as soon as the certificate is in.
#[derive(Debug)]
struct Recorder {
    leaf: Mutex<Option<Vec<u8>>>,
    schemes: Vec<SignatureScheme>,
}

impl ServerCertVerifier for Recorder {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        if let Ok(mut l) = self.leaf.lock() {
            l.get_or_insert_with(|| end_entity.to_vec());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes.clone()
    }
}

/// A TLS server over TCP whose link turns certificate checks off, so the certificate it shows can be trusted, again
/// after it changed. Hysteria2 shows its certificate over QUIC, which this can't read.
pub fn trustable(p: &Profile) -> bool {
    let tcp = matches!(p.transport, Transport::Tcp { .. } | Transport::Ws { .. } | Transport::Grpc { .. } | Transport::HttpUpgrade { .. } | Transport::Xhttp { .. });
    tcp && !matches!(p.protocol, Protocol::Hysteria2 { .. } | Protocol::Wireguard { .. } | Protocol::OpenVpn { .. }) && matches!(p.security, Security::Tls { allow_insecure: true, .. })
}

/// Marks a pin the user set through TunRay, never one the provider's link brought. Kept out of share links.
pub const USER_PIN: &str = "pcs-user";

/// Such a server whose pin the user set, so they may trust a new certificate in its place.
pub fn user_pinned(p: &Profile) -> bool {
    trustable(p) && p.extra.get("pcs").is_some_and(|v| !v.trim().is_empty()) && p.extra.get(USER_PIN).is_some_and(|v| v == "1")
}

/// Such a server that pins nothing yet.
pub fn can_pin(p: &Profile) -> bool {
    trustable(p) && !p.extra.get("pcs").is_some_and(|v| !v.trim().is_empty())
}

/// A link that turns certificate checks off, which Xray no longer does, with nothing pinned in their place.
pub fn insecure_unpinned(p: &Profile) -> bool {
    matches!(p.security, Security::Tls { allow_insecure: true, .. }) && !p.extra.get("pcs").is_some_and(|v| !v.trim().is_empty()) && !p.extra.get("vcn").is_some_and(|v| !v.trim().is_empty())
}

/// What a failed test or connect of such a server says. The app translates each as a whole sentence.
pub const INSECURE_REASON: &str =
    "This link turns certificate checks off (insecure=1), which Xray no longer allows. Trust the server's certificate from its menu, or ask your provider for a link with pcs.";
pub const INSECURE_REASON_NO_PIN: &str = "This link turns certificate checks off (insecure=1), which Xray no longer allows. Ask your provider for a link with pinSHA256 or pcs.";

/// The reason to show for a failed test or connect, when the link's insecure=1 is the likely cause.
pub fn insecure_reason(p: &Profile) -> Option<&'static str> {
    if !insecure_unpinned(p) {
        return None;
    }
    Some(if can_pin(p) { INSECURE_REASON } else { INSECURE_REASON_NO_PIN })
}

/// The SHA-256 of the certificate the server shows, as lowercase hex, the form Xray's `pinnedPeerCertSha256` takes.
pub async fn fetch_sha256(p: &Profile, timeout: Duration) -> Result<String> {
    let Security::Tls { sni, alpn, .. } = &p.security else { bail!("This server doesn't use TLS") };
    let name = sni.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| p.address.clone());
    let server_name = ServerName::try_from(name.trim_matches(|c| c == '[' || c == ']').to_string()).map_err(|_| anyhow::anyhow!("The server name isn't valid"))?;
    // Deprecated for its lack of post-quantum keys. This handshake only reads the certificate and carries nothing.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let recorder = Arc::new(Recorder { leaf: Mutex::new(None), schemes: provider.signature_verification_algorithms.supported_schemes() });
    let mut cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("TLS setup failed")?
        .dangerous()
        .with_custom_certificate_verifier(recorder.clone())
        .with_no_client_auth();
    cfg.alpn_protocols = alpn.iter().map(|a| a.as_bytes().to_vec()).collect();
    let host = p.address.trim_matches(|c| c == '[' || c == ']').to_string();
    // Short sentences without the system's error text, so the app can show them in the user's language.
    let work = async {
        let tcp = tokio::net::TcpStream::connect((host.as_str(), p.port)).await.map_err(|_| anyhow::anyhow!("The server didn't accept the connection"))?;
        // Only the certificate is needed, so a handshake that fails after it still counts.
        let _ = tokio_rustls::TlsConnector::from(Arc::new(cfg)).connect(server_name, tcp).await;
        anyhow::Ok(())
    };
    tokio::time::timeout(timeout, work).await.map_err(|_| anyhow::anyhow!("The server didn't answer in time"))??;
    let leaf = recorder.leaf.lock().ok().and_then(|l| l.clone()).context("The server didn't show a certificate")?;
    Ok(hex::encode(Sha256::digest(&leaf)))
}

/// A SHA-256 as Xray takes it: 64 hex digits, colons allowed between pairs. Returned lowercase without colons.
pub fn normalize_sha256(v: &str) -> Option<String> {
    let h: String = v.trim().chars().filter(|c| *c != ':').collect::<String>().to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())).then_some(h)
}

/// Hysteria2 links pin the certificate as `pinSHA256`, which Xray takes as `pcs`. A value that isn't a SHA-256 is left
/// alone, since Xray refuses a config with one.
pub fn adopt_hysteria_pin(p: &mut Profile) {
    if !matches!(p.protocol, Protocol::Hysteria2 { .. }) || p.extra.get("pcs").is_some_and(|v| !v.trim().is_empty()) {
        return;
    }
    if let Some(pin) = p.extra.get("pinSHA256").and_then(|v| normalize_sha256(v)) {
        p.extra.insert("pcs".into(), pin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_insecure_tls_over_tcp_without_a_pin_can_be_pinned() {
        let p = |l: &str| crate::parse::parse_link(l).unwrap();
        assert!(can_pin(&p("trojan://pw@203.0.113.1:443?sni=a.example&allowInsecure=1#t")));
        assert!(can_pin(&p("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.1:443?type=ws&security=tls&insecure=1#w")));
        assert!(!can_pin(&p("trojan://pw@203.0.113.1:443?sni=a.example#t")));
        assert!(!can_pin(&p("trojan://pw@203.0.113.1:443?sni=a.example&allowInsecure=1&pcs=ab#t")));
        assert!(!can_pin(&p("hy2://pw@203.0.113.1:443?sni=a.example&insecure=1#h")));
        assert!(insecure_unpinned(&p("hy2://pw@203.0.113.1:443?sni=a.example&insecure=1#h")));
        assert!(!insecure_unpinned(&p("trojan://pw@203.0.113.1:443?allowInsecure=1&vcn=a.example#t")));
    }

    #[test]
    fn hashes_are_read_in_xrays_forms() {
        let h = "AB:".repeat(31) + "AB";
        assert_eq!(normalize_sha256(&h).unwrap(), "ab".repeat(32));
        assert!(normalize_sha256("abc").is_none());
        assert!(normalize_sha256(&"zz".repeat(32)).is_none());
    }
}
