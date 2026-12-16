// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! A STUN request like the one a browser sends to start a call (RFC 8489, with the ICE fields of RFC 8445). Sent ahead
//! of WARP's HTTP/3 handshake, it makes the UDP flow start like a call. Some filters cut UDP flows they don't
//! recognise after a few packets. The WARP endpoint ignores it.

use rand::{Rng, RngCore};

const BINDING_REQUEST: u16 = 0x0001;
const MAGIC_COOKIE: u32 = 0x2112_a442;
const USERNAME: u16 = 0x0006;
const MESSAGE_INTEGRITY: u16 = 0x0008;
const PRIORITY: u16 = 0x0024;
const FINGERPRINT: u16 = 0x8028;
const ICE_CONTROLLING: u16 = 0x802a;
/// RFC 8445's priority for a peer-reflexive UDP candidate: type preference 110, one local address, component 1.
const PRFLX_PRIORITY: u32 = (110 << 24) | (65_535 << 8) | 255;
const HEADER: usize = 20;

fn attribute(message: &mut Vec<u8>, kind: u16, value: &[u8]) {
    message.extend_from_slice(&kind.to_be_bytes());
    message.extend_from_slice(&(value.len() as u16).to_be_bytes());
    message.extend_from_slice(value);
    message.resize(message.len().next_multiple_of(4), 0);
}

/// CRC-32 as in ITU V.42, which the FINGERPRINT attribute uses.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A new request with its own random ids. The integrity hash is random, since only the two ends of a call could check
/// it, and the fingerprint is real.
pub fn binding_request() -> Vec<u8> {
    let mut rng = rand::rng();
    let mut letters = || char::from(rng.sample(rand::distr::Alphanumeric));
    let username: String = (0..9).map(|i| if i == 4 { ':' } else { letters() }).collect();
    let mut transaction = [0u8; 12];
    let mut tie_breaker = [0u8; 8];
    let mut integrity = [0u8; 20];
    rng.fill_bytes(&mut transaction);
    rng.fill_bytes(&mut tie_breaker);
    rng.fill_bytes(&mut integrity);

    let mut m = Vec::with_capacity(96);
    m.extend_from_slice(&BINDING_REQUEST.to_be_bytes());
    m.extend_from_slice(&[0, 0]);
    m.extend_from_slice(&MAGIC_COOKIE.to_be_bytes());
    m.extend_from_slice(&transaction);
    attribute(&mut m, USERNAME, username.as_bytes());
    attribute(&mut m, ICE_CONTROLLING, &tie_breaker);
    attribute(&mut m, PRIORITY, &PRFLX_PRIORITY.to_be_bytes());
    attribute(&mut m, MESSAGE_INTEGRITY, &integrity);
    // The length counts the fingerprint, which is itself taken over everything before it.
    let length = (m.len() - HEADER + 8) as u16;
    m[2..4].copy_from_slice(&length.to_be_bytes());
    let fingerprint = crc32(&m) ^ 0x5354_554e;
    attribute(&mut m, FINGERPRINT, &fingerprint.to_be_bytes());
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_is_crc32() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn the_request_reads_as_stun_with_a_valid_fingerprint() {
        let m = binding_request();
        assert_eq!(m[..2], [0, 1]);
        assert_eq!(m[4..8], MAGIC_COOKIE.to_be_bytes());
        assert_eq!(usize::from(u16::from_be_bytes([m[2], m[3]])) + HEADER, m.len());
        let (mut at, mut kinds) = (HEADER, Vec::new());
        while at < m.len() {
            let len = usize::from(u16::from_be_bytes([m[at + 2], m[at + 3]]));
            kinds.push(u16::from_be_bytes([m[at], m[at + 1]]));
            at += 4 + len.next_multiple_of(4);
        }
        assert_eq!(at, m.len());
        assert_eq!(kinds, [USERNAME, ICE_CONTROLLING, PRIORITY, MESSAGE_INTEGRITY, FINGERPRINT]);
        let (body, print) = m.split_at(m.len() - 8);
        assert_eq!(print[4..], (crc32(body) ^ 0x5354_554e).to_be_bytes());
        assert_ne!(binding_request(), m);
    }
}
