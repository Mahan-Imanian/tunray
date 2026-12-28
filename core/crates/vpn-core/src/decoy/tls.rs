// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The TLS side of a decoy: reading a ClientHello, writing a believable one for another name, and cutting the real
//! one into records so its first part is exactly as long as the decoy.

use rand::Rng;

const HEADER: usize = 5;
/// Some servers refuse a hello whose first record holds less than this.
const FIRST_LEAST: usize = 6;

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize)
}

/// The length of the ClientHello record at the start of `b`, once its header is there. None when it isn't one.
pub fn record_len(b: &[u8]) -> Option<usize> {
    (b.len() > HEADER && b[0] == 0x16 && b[1] == 3 && b[5] == 1).then(|| HEADER + u16_at(b, 3).unwrap_or(0))
}

/// Where the session id of a ClientHello or ServerHello record is.
pub fn session_id(b: &[u8]) -> Option<&[u8]> {
    let at = HEADER + 4 + 2 + 32;
    let n = *b.get(at)? as usize;
    (b[0] == 0x16 && n > 0).then(|| b.get(at + 1..at + 1 + n)).flatten()
}

/// Where the server name is in a ClientHello that is one whole record.
pub fn name_span(b: &[u8]) -> Option<(usize, usize)> {
    let end = record_len(b).filter(|n| *n <= b.len())?;
    let mut p = HEADER + 4 + 2 + 32;
    p += 1 + *b.get(p)? as usize;
    p += 2 + u16_at(b, p)?;
    p += 1 + *b.get(p)? as usize;
    let last = (p + 2 + u16_at(b, p)?).min(end);
    p += 2;
    while p + 4 <= last {
        let len = u16_at(b, p + 2)?;
        if u16_at(b, p)? == 0 {
            let (from, n) = (p + 9, u16_at(b, p + 7)?);
            return (n > 0 && from + n <= last).then_some((from, from + n));
        }
        p += 4 + len;
    }
    None
}

/// One ClientHello record cut into several at these places of the whole record.
fn cut(hello: &[u8], at: &[usize]) -> Vec<u8> {
    let mut out = Vec::with_capacity(hello.len() + at.len() * HEADER);
    let mut from = HEADER;
    for to in at.iter().copied().chain([hello.len()]) {
        out.extend_from_slice(&hello[..3]);
        out.extend_from_slice(&((to - from) as u16).to_be_bytes());
        out.extend_from_slice(&hello[from..to]);
        from = to;
    }
    out
}

/// A hello with its name cut in two, for one that goes out without a decoy.
pub fn split_name(hello: &[u8]) -> Option<Vec<u8>> {
    let (from, to) = name_span(hello)?;
    Some(cut(hello, &[from + (to - from) / 2]))
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    /// The first bytes of the real hello, as long as `decoy`.
    pub real: Vec<u8>,
    pub decoy: Vec<u8>,
    pub tail: Vec<u8>,
}

/// The tail needs a few packets of its own, so the server reports the missing first part soon.
const TAIL_LEAST: usize = 24;

/// Cuts `hello`, one whole record, so a record ends where the decoy does and the real name is never whole in one
/// record. `most` is what fits one packet.
pub fn plan(hello: &[u8], name: &str, most: usize) -> Option<Plan> {
    let (from, to) = name_span(hello)?;
    if record_len(hello) != Some(hello.len()) {
        return None;
    }
    let middle = from + (to - from) / 2;
    let most = most.min((hello.len() + 2 * HEADER).checked_sub(TAIL_LEAST)?);
    let near = (most.saturating_sub(FIRST_LEAST + HEADER) + 1..most).contains(&middle);
    // Too near the end for a record of its own there, so the first part ends inside the name.
    let n = if near { middle } else { most };
    let decoy = client_hello(name, n)?;
    // Both cuts in the first part add a header each to it.
    let framed = if middle + FIRST_LEAST + HEADER <= n {
        cut(hello, &[middle, n - HEADER])
    } else if middle > n {
        cut(hello, &[n, middle])
    } else {
        cut(hello, &[n])
    };
    Some(Plan { real: framed[..n].to_vec(), decoy, tail: framed[n..].to_vec() })
}

fn ext(out: &mut Vec<u8>, kind: u16, body: &[u8]) {
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&(body.len() as u16).to_be_bytes());
    out.extend_from_slice(body);
}

/// A ClientHello for `name`, `len` bytes long with its record header, the way Chrome wrote it before its key share
/// outgrew one packet. None when it doesn't fit.
pub fn client_hello(name: &str, len: usize) -> Option<Vec<u8>> {
    let mut rng = rand::rng();
    let grease: [u16; 4] = std::array::from_fn(|_| rng.random_range(0..16u16) * 0x1010 + 0x0a0a);
    let mut body = vec![3, 3];
    body.extend_from_slice(&rng.random::<[u8; 32]>());
    body.push(32);
    body.extend_from_slice(&rng.random::<[u8; 32]>());
    let ciphers = [grease[0], 0x1301, 0x1302, 0x1303, 0xc02b, 0xc02f, 0xc02c, 0xc030, 0xcca9, 0xcca8, 0xc013, 0xc014, 0x009c, 0x009d, 0x002f, 0x0035];
    body.extend_from_slice(&(2 * ciphers.len() as u16).to_be_bytes());
    ciphers.iter().for_each(|c| body.extend_from_slice(&c.to_be_bytes()));
    body.extend_from_slice(&[1, 0]);

    let mut exts: Vec<(u16, Vec<u8>)> = vec![(grease[1], vec![])];
    let n = name.len() as u16;
    let mut sni = (n + 3).to_be_bytes().to_vec();
    sni.push(0);
    sni.extend_from_slice(&n.to_be_bytes());
    sni.extend_from_slice(name.as_bytes());
    exts.extend([(0, sni), (0x0017, vec![]), (0xff01, vec![0])]);
    let mut groups = vec![0, 8];
    [grease[2], 0x001d, 0x0017, 0x0018].iter().for_each(|g| groups.extend_from_slice(&g.to_be_bytes()));
    exts.extend([
        (0x000a, groups),
        (0x000b, vec![1, 0]),
        (0x0023, vec![]),
        (0x0010, b"\x00\x0c\x02h2\x08http/1.1".to_vec()),
        (0x0005, vec![1, 0, 0, 0, 0]),
        (0x000d, vec![0, 16, 4, 3, 8, 4, 4, 1, 5, 3, 8, 5, 5, 1, 8, 6, 6, 1]),
        (0x0012, vec![]),
    ]);
    let mut share = vec![0, 41];
    share.extend_from_slice(&grease[2].to_be_bytes());
    share.extend_from_slice(&[0, 1, 0, 0, 0x1d, 0, 32]);
    share.extend_from_slice(&rng.random::<[u8; 32]>());
    exts.extend([(0x0033, share), (0x002d, vec![1, 1])]);
    let mut versions = vec![6];
    [grease[3], 0x0304, 0x0303].iter().for_each(|v| versions.extend_from_slice(&v.to_be_bytes()));
    let last = if grease[1] == 0xfafa { 0x0a0a } else { grease[1] + 0x1010 };
    exts.extend([(0x002b, versions), (0x001b, vec![2, 0, 2]), (0x4469, b"\x00\x03\x02h2".to_vec()), (last, vec![0])]);

    // A short one goes without what a server can do without, the least telling first.
    let mut spare = [last, 0x4469, 0x001b, 0x0012, 0x0005, 0x0023, grease[1], 0x0017, 0xff01, 0x000b, 0x0010].into_iter();
    let e = loop {
        let mut e = Vec::new();
        exts.iter().for_each(|(kind, body)| ext(&mut e, *kind, body));
        match len.checked_sub(HEADER + 4 + body.len() + 2 + e.len()) {
            Some(0) => break e,
            // The padding extension has a header of its own.
            Some(short @ 4..) => {
                ext(&mut e, 0x0015, &vec![0; short - 4]);
                break e;
            }
            _ => {
                let drop = spare.next()?;
                exts.retain(|(kind, _)| *kind != drop);
            }
        }
    };
    body.extend_from_slice(&(e.len() as u16).to_be_bytes());
    body.extend_from_slice(&e);
    let mut out = vec![0x16, 3, 1];
    out.extend_from_slice(&((body.len() + 4) as u16).to_be_bytes());
    out.extend_from_slice(&[1, 0]);
    out.extend_from_slice(&(body.len() as u16).to_be_bytes());
    out.extend_from_slice(&body);
    debug_assert_eq!(out.len(), len);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(records: &[u8]) -> (Vec<u8>, Vec<usize>) {
        let (mut at, mut body, mut ends) = (0, Vec::new(), Vec::new());
        while at < records.len() {
            assert_eq!(records[at], 0x16);
            let n = u16_at(records, at + 3).unwrap();
            body.extend_from_slice(&records[at + HEADER..at + HEADER + n]);
            at += HEADER + n;
            ends.push(at);
        }
        (body, ends)
    }

    #[test]
    fn a_decoy_names_the_other_site_at_any_length() {
        // The shortest go without some extensions.
        for len in (240..320).chain([500, 900, 1400]) {
            let h = client_hello("decoy.example", len).unwrap();
            assert_eq!((h.len(), record_len(&h)), (len, Some(len)));
            let (a, b) = name_span(&h).unwrap();
            assert_eq!(&h[a..b], b"decoy.example");
            assert_eq!(session_id(&h).unwrap().len(), 32);
        }
        assert_eq!(client_hello("decoy.example", 200), None);
    }

    #[test]
    fn the_real_hello_stays_whole_and_its_first_part_matches_the_decoy() {
        for (len, most) in [(517, 1460), (1200, 1460), (1800, 1460), (1800, 1200), (1500, 400)] {
            let real = client_hello("real.server.example", len).unwrap();
            let p = plan(&real, "decoy.example", most).unwrap();
            assert_eq!(p.real.len(), p.decoy.len());
            assert!(p.real.len() <= most && p.tail.len() >= TAIL_LEAST);
            let sent = [p.real.clone(), p.tail].concat();
            let (body, ends) = join(&sent);
            assert_eq!(body, real[HEADER..], "{len} {most}");
            assert!(ends.contains(&p.real.len()), "a record ends with the decoy");
            assert!(!sent.windows(19).any(|w| w == b"real.server.example"), "the name is cut");
        }
    }

    #[test]
    fn a_short_hello_with_its_name_anywhere_gets_a_decoy() {
        // About what WARP's sign-up sends: 266 bytes, its extensions in random order.
        let name = b"api.server.example";
        for before in 0..179 {
            let pad = |out: &mut Vec<u8>, n: usize| ext(out, 0x0015, &vec![0; n]);
            let (mut e, mut body) = (Vec::new(), vec![3u8; 34]);
            pad(&mut e, before);
            ext(&mut e, 0, &[&[0, 21, 0, 0, 18], &name[..]].concat());
            pad(&mut e, 179 - before);
            body.extend_from_slice(&[0, 0, 2, 0x13, 1, 1, 0]);
            body.extend_from_slice(&(e.len() as u16).to_be_bytes());
            body.extend_from_slice(&e);
            let size = |n: usize| (n as u16).to_be_bytes();
            let real = [&[0x16, 3, 1], &size(body.len() + 4)[..], &[1, 0], &size(body.len()), &body].concat();
            assert_eq!(real.len(), 266);
            let p = plan(&real, super::super::NAME, 1400).unwrap_or_else(|| panic!("no decoy with the name at {before}"));
            let sent = [p.real, p.tail].concat();
            assert_eq!(join(&sent).0, real[HEADER..], "{before}");
            assert!(!sent.windows(name.len()).any(|w| w == name), "{before}: the name is cut");
        }
    }

    #[test]
    fn a_name_past_the_first_packet_is_cut_there() {
        let real = client_hello("real.server.example", 1500).unwrap();
        let (from, _) = name_span(&real).unwrap();
        // No decoy is that short, so only the cut itself is checked.
        let framed = cut(&real, &[from - 20, from + 9]);
        assert_eq!(join(&framed).0, real[HEADER..]);
        assert_eq!(join(&split_name(&real).unwrap()).0, real[HEADER..]);
    }

    #[test]
    fn junk_is_no_hello() {
        assert_eq!(record_len(b"GET / HTTP/1.1\r\n"), None);
        assert_eq!(name_span(&[0x16, 3, 1, 0, 200, 1, 0, 0]), None);
        assert_eq!(plan(&[0x16, 3, 1, 0, 3, 1, 0, 0], "a.example", 1400), None);
    }
}
