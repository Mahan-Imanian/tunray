// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The first packet an OpenVPN client sends (P_CONTROL_HARD_RESET_CLIENT), signed or encrypted the way the config's
//! tls-auth, tls-crypt or tls-crypt-v2 key asks, so a server that drops unsigned packets still answers a ping. Only the
//! client's half of the key is used, and nothing past the server's first reply.

use aes::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};

const HARD_RESET_CLIENT_V2: u8 = 7;
const HARD_RESET_CLIENT_V3: u8 = 10;
pub const HARD_RESET_SERVER_V2: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Digest {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Digest {
    fn len(self) -> usize {
        match self {
            Digest::Sha1 => 20,
            Digest::Sha256 => 32,
            Digest::Sha384 => 48,
            Digest::Sha512 => 64,
        }
    }

    fn mac(self, key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
        fn run<M: Mac + hmac::digest::KeyInit>(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
            let mut m = <M as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
            for p in parts {
                m.update(p);
            }
            m.finalize().into_bytes().to_vec()
        }
        match self {
            Digest::Sha1 => run::<Hmac<sha1::Sha1>>(key, parts),
            Digest::Sha256 => run::<Hmac<sha2::Sha256>>(key, parts),
            Digest::Sha384 => run::<Hmac<sha2::Sha384>>(key, parts),
            Digest::Sha512 => run::<Hmac<sha2::Sha512>>(key, parts),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Wrap {
    None,
    /// tls-auth: an HMAC with the client's sending key.
    Auth {
        key: Vec<u8>,
        digest: Digest,
    },
    /// tls-crypt: AES-256-CTR and HMAC-SHA256 with the client's sending keys.
    Crypt {
        cipher: [u8; 32],
        auth: [u8; 32],
    },
    /// tls-crypt-v2: tls-crypt with the client key, followed by the wrapped key the server unwraps.
    CryptV2 {
        cipher: [u8; 32],
        auth: [u8; 32],
        wrapped: Vec<u8>,
    },
    /// A key TunRay can't use here (a digest it doesn't know, or a damaged key).
    Unknown,
}

fn block<'a>(config: &'a str, tag: &str) -> Option<Vec<&'a str>> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut lines = config.lines().map(str::trim).skip_while(|l| !l.eq_ignore_ascii_case(&open));
    lines.next()?;
    Some(lines.take_while(|l| !l.eq_ignore_ascii_case(&close)).collect())
}

/// The 256 bytes of an "OpenVPN Static key V1".
fn static_key(lines: &[&str]) -> Option<Vec<u8>> {
    let hex: String = lines.iter().skip_while(|l| !l.starts_with("-----BEGIN")).skip(1).take_while(|l| !l.starts_with("-----END")).copied().collect();
    let key = hex::decode(hex).ok()?;
    (key.len() == 256).then_some(key)
}

fn pem(lines: &[&str]) -> Option<Vec<u8>> {
    use base64::Engine;
    let b64: String = lines.iter().skip_while(|l| !l.starts_with("-----BEGIN")).skip(1).take_while(|l| !l.starts_with("-----END")).copied().collect();
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

/// The client sends with the second half of a static key (OpenVPN's inverse key direction), as the server expects.
fn crypt_keys(key: &[u8]) -> ([u8; 32], [u8; 32]) {
    let mut cipher = [0u8; 32];
    let mut auth = [0u8; 32];
    cipher.copy_from_slice(&key[128..160]);
    auth.copy_from_slice(&key[192..224]);
    (cipher, auth)
}

/// Reads the control-channel key from a sanitised config (inline blocks only, as the importer requires).
pub fn wrap_of(config: &str) -> Wrap {
    let directive = |name: &str| config.lines().map(str::trim).find(|l| l.split_whitespace().next() == Some(name)).map(|l| l.split_whitespace().skip(1).map(str::to_string).collect::<Vec<_>>());
    if let Some(lines) = block(config, "tls-crypt-v2") {
        // Kc (four 64-byte keys, as in tls-crypt) followed by WKc.
        return match pem(&lines) {
            Some(k) if k.len() > 256 => {
                let (cipher, auth) = crypt_keys(&k);
                Wrap::CryptV2 { cipher, auth, wrapped: k[256..].to_vec() }
            }
            _ => Wrap::Unknown,
        };
    }
    if let Some(lines) = block(config, "tls-crypt") {
        return match static_key(&lines) {
            Some(k) => {
                let (cipher, auth) = crypt_keys(&k);
                Wrap::Crypt { cipher, auth }
            }
            None => Wrap::Unknown,
        };
    }
    if let Some(lines) = block(config, "tls-auth") {
        let Some(k) = static_key(&lines) else { return Wrap::Unknown };
        let digest = match directive("auth").and_then(|a| a.first().map(|d| d.to_ascii_uppercase())).as_deref() {
            None | Some("SHA1") | Some("SHA-1") => Digest::Sha1,
            Some("SHA256") | Some("SHA-256") => Digest::Sha256,
            Some("SHA384") | Some("SHA-384") => Digest::Sha384,
            Some("SHA512") | Some("SHA-512") => Digest::Sha512,
            Some(_) => return Wrap::Unknown,
        };
        // Direction 1 sends with the second half, 0 with the first, and without one both sides share the first.
        let dir = directive("key-direction").and_then(|a| a.first().cloned()).or_else(|| directive("tls-auth").and_then(|a| a.get(1).cloned()));
        let offset = if dir.as_deref() == Some("1") { 192 } else { 64 };
        return Wrap::Auth { key: k[offset..offset + digest.len()].to_vec(), digest };
    }
    Wrap::None
}

/// A client hello. `packet_id` should go up with each resend, as a real client's does.
pub fn hello(wrap: &Wrap, session: [u8; 8], packet_id: u32, now: u32) -> Option<Vec<u8>> {
    // No acks, message packet id 0.
    let rest = [0u8, 0, 0, 0, 0];
    let pid = packet_id.to_be_bytes();
    let time = now.to_be_bytes();
    Some(match wrap {
        Wrap::None => {
            let mut p = vec![HARD_RESET_CLIENT_V2 << 3];
            p.extend(session);
            p.extend(rest);
            p
        }
        Wrap::Auth { key, digest } => {
            let op = [HARD_RESET_CLIENT_V2 << 3];
            // The HMAC covers the packet id and time first, then the header and the rest.
            let tag = digest.mac(key, &[&pid, &time, &op, &session, &rest]);
            let mut p = op.to_vec();
            p.extend(session);
            p.extend(tag);
            p.extend(pid);
            p.extend(time);
            p.extend(rest);
            p
        }
        Wrap::Crypt { cipher, auth } | Wrap::CryptV2 { cipher, auth, .. } => {
            let op = if matches!(wrap, Wrap::CryptV2 { .. }) { HARD_RESET_CLIENT_V3 } else { HARD_RESET_CLIENT_V2 };
            let mut p = vec![op << 3];
            p.extend(session);
            p.extend(pid);
            p.extend(time);
            let tag = Digest::Sha256.mac(auth, &[&p, &rest]);
            let mut body = rest.to_vec();
            let mut iv = [0u8; 16];
            iv.copy_from_slice(&tag[..16]);
            ctr::Ctr128BE::<aes::Aes256>::new(cipher.into(), &iv.into()).apply_keystream(&mut body);
            p.extend(tag);
            p.extend(body);
            if let Wrap::CryptV2 { wrapped, .. } = wrap {
                p.extend(wrapped);
            }
            p
        }
        Wrap::Unknown => return None,
    })
}

/// True when a reply is the server's answer to the hello.
pub fn is_server_reset(reply: &[u8]) -> bool {
    reply.first().is_some_and(|b| b >> 3 == HARD_RESET_SERVER_V2)
}
