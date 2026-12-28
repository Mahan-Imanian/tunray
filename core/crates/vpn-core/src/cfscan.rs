// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Clean Cloudflare addresses for servers behind Cloudflare. Networks throttle or block some of Cloudflare's addresses
//! and not others, so a server reached through its CDN can work again at another address of the same CDN. Each
//! candidate is tested with the server itself, keeping its domain as SNI and Host, so a result means the whole path
//! works, not only that the address answers.

use std::net::Ipv4Addr;

use rand::Rng;

use crate::model::{Profile, Security, Transport};

/// Cloudflare's published IPv4 ranges (cloudflare.com/ips-v4).
pub const RANGES: [(Ipv4Addr, u8); 15] = [
    (Ipv4Addr::new(173, 245, 48, 0), 20),
    (Ipv4Addr::new(103, 21, 244, 0), 22),
    (Ipv4Addr::new(103, 22, 200, 0), 22),
    (Ipv4Addr::new(103, 31, 4, 0), 22),
    (Ipv4Addr::new(141, 101, 64, 0), 18),
    (Ipv4Addr::new(108, 162, 192, 0), 18),
    (Ipv4Addr::new(190, 93, 240, 0), 20),
    (Ipv4Addr::new(188, 114, 96, 0), 20),
    (Ipv4Addr::new(197, 234, 240, 0), 22),
    (Ipv4Addr::new(198, 41, 128, 0), 17),
    (Ipv4Addr::new(162, 158, 0, 0), 15),
    (Ipv4Addr::new(104, 16, 0, 0), 13),
    (Ipv4Addr::new(104, 24, 0, 0), 14),
    (Ipv4Addr::new(172, 64, 0, 0), 13),
    (Ipv4Addr::new(131, 0, 72, 0), 22),
];

/// The HTTPS ports Cloudflare proxies.
pub const PORTS: [u16; 6] = [443, 2053, 2083, 2087, 2096, 8443];

pub fn in_ranges(ip: Ipv4Addr) -> bool {
    RANGES.iter().any(|(base, len)| u32::from(ip) >> (32 - len) == u32::from(*base) >> (32 - len))
}

/// Addresses tried in one scan.
pub const CANDIDATES: usize = 96;

/// The domain a server behind a CDN is known by: its SNI, else its Host, else its address when that is a name. None
/// for a server that can't be moved to another Cloudflare address: REALITY, plain TCP, a port Cloudflare doesn't
/// proxy, or an IPv4 address outside Cloudflare's ranges.
pub fn fronted(p: &Profile) -> Option<String> {
    if !PORTS.contains(&p.port) || p.address.parse::<Ipv4Addr>().is_ok_and(|ip| !in_ranges(ip)) {
        return None;
    }
    let sni = match &p.security {
        Security::Tls { sni, .. } => sni.clone(),
        _ => return None,
    };
    let host = match &p.transport {
        Transport::Ws { host, .. } | Transport::HttpUpgrade { host, .. } | Transport::Xhttp { host, .. } => host.clone(),
        Transport::Grpc { authority, .. } => authority.clone(),
        _ => return None,
    };
    let named = (p.address.parse::<std::net::IpAddr>().is_err()).then(|| p.address.clone());
    [sni, host, named].into_iter().flatten().map(|s| s.trim().to_string()).find(|s| !s.is_empty() && s.parse::<std::net::IpAddr>().is_err())
}

/// The server at another address, with its domain kept as SNI and Host so the CDN still finds it.
pub fn at(p: &Profile, ip: Ipv4Addr, domain: &str) -> Profile {
    let mut q = p.clone();
    q.address = ip.to_string();
    if let Security::Tls { sni, .. } = &mut q.security
        && sni.as_deref().is_none_or(|s| s.trim().is_empty())
    {
        *sni = Some(domain.to_string());
    }
    match &mut q.transport {
        Transport::Ws { host, .. } | Transport::HttpUpgrade { host, .. } | Transport::Xhttp { host, .. } if host.as_deref().is_none_or(|h| h.trim().is_empty()) => *host = Some(domain.to_string()),
        Transport::Grpc { authority, .. } if authority.as_deref().is_none_or(|h| h.trim().is_empty()) => *authority = Some(domain.to_string()),
        _ => {}
    }
    q
}

/// `n` random addresses spread over the ranges by their size, one per /24 at most, never a network or broadcast address.
pub fn candidates(n: usize) -> Vec<Ipv4Addr> {
    let sizes: Vec<u64> = RANGES.iter().map(|(_, len)| 1u64 << (32 - u32::from(*len))).collect();
    let total: u64 = sizes.iter().sum();
    let mut rng = rand::rng();
    let mut out: Vec<Ipv4Addr> = Vec::with_capacity(n);
    let mut tries = 0;
    while out.len() < n && tries < n * 20 {
        tries += 1;
        let mut pick = rng.random_range(0..total);
        let (i, size) = sizes
            .iter()
            .enumerate()
            .find(|(_, s)| {
                if pick < **s {
                    true
                } else {
                    pick -= **s;
                    false
                }
            })
            .map(|(i, s)| (i, *s))
            .unwrap_or((0, sizes[0]));
        let base = u32::from(RANGES[i].0);
        let ip = Ipv4Addr::from(base + rng.random_range(0..size as u32));
        let last = ip.octets()[3];
        if last == 0 || last == 255 || out.iter().any(|o| o.octets()[..3] == ip.octets()[..3]) {
            continue;
        }
        out.push(ip);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(link: &str) -> Profile {
        crate::parse::parse_link(link).unwrap()
    }

    #[test]
    fn only_tls_servers_on_a_cdn_transport_can_move() {
        let ws = p("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@104.17.1.1:443?type=ws&security=tls&sni=a.example.com&host=a.example.com&path=%2F#w");
        assert_eq!(fronted(&ws).as_deref(), Some("a.example.com"));
        let named = p("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@b.example.com:443?type=grpc&security=tls&serviceName=x#g");
        assert_eq!(fronted(&named).as_deref(), Some("b.example.com"));
        let moved = at(&named, Ipv4Addr::new(104, 18, 2, 3), "b.example.com");
        assert_eq!(moved.address, "104.18.2.3");
        assert!(matches!(&moved.security, Security::Tls { sni: Some(s), .. } if s == "b.example.com"), "the domain stays as SNI");
        assert!(matches!(&moved.transport, Transport::Grpc { authority: Some(a), .. } if a == "b.example.com"));
        assert!(fronted(&p("trojan://pw@203.0.113.1:443?sni=c.example.com#t")).is_none(), "plain TCP isn't behind a CDN");
        let own = p("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.5:443?type=ws&security=tls&sni=my.example.com#v");
        assert!(fronted(&own).is_none(), "an address outside Cloudflare's ranges is someone else's server");
        let port = p("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@d.example.com:8080?type=ws&security=tls&sni=d.example.com#v");
        assert!(fronted(&port).is_none(), "Cloudflare doesn't proxy TLS on 8080");
    }

    #[test]
    fn candidates_are_inside_the_ranges_and_spread() {
        let got = candidates(CANDIDATES);
        assert_eq!(got.len(), CANDIDATES);
        for ip in &got {
            assert!(in_ranges(*ip), "{ip}");
            assert!(![0, 255].contains(&ip.octets()[3]));
        }
        let mut nets: Vec<[u8; 3]> = got.iter().map(|ip| [ip.octets()[0], ip.octets()[1], ip.octets()[2]]).collect();
        nets.sort();
        nets.dedup();
        assert_eq!(nets.len(), got.len(), "one address per /24");
    }
}
