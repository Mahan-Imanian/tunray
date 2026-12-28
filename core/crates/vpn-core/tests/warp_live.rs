// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Registers real WARP devices and connects through them with the pinned Xray, over HTTP/2, HTTP/3 and WireGuard, with
//! a chosen TLS name, with and without an opener, and with a server behind WARP as its entry. It contacts Cloudflare, so it
//! runs only when asked: `cargo test -p vpn-core --test warp_live -- --ignored --nocapture`.
//! TUNRAY_WARP_BEHIND: a share link of a server to also reach through WARP.
//! TUNRAY_WARP_ENTRY: a share link of a server to reach WARP itself through, where it can't be reached directly.
//! TUNRAY_WARP_IPV6=1: also connect to WARP's IPv6 address. TUNRAY_WARP_REPORT=1: print failures instead of stopping.

use std::path::PathBuf;

use vpn_core::warp::Options;
use vpn_core::xray::config::Tuning;
use vpn_core::xray::core::CoreStore;

const PROBE: &str = "https://www.gstatic.com/generate_204";

fn xray() -> PathBuf {
    CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")).active_binary().expect("the pinned Xray core").1
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

#[tokio::test]
#[ignore = "contacts Cloudflare's WARP API"]
async fn a_new_warp_device_carries_traffic_over_http2_and_http3_with_any_name() {
    let bin = xray();
    let keys = vpn_core::warp::register(&reqwest::Client::new(), false).await.expect("WARP registration");
    let entry = set("TUNRAY_WARP_ENTRY").map(|l| vpn_core::parse::parse_link(&l).expect("the entry link"));
    let report = set("TUNRAY_WARP_REPORT").is_some();
    let families: &[bool] = if set("TUNRAY_WARP_IPV6").is_some() { &[false, true] } else { &[false] };
    for ipv6 in families {
        for (http2, sni, stun) in [(true, "chatgpt.com", false), (true, "www.chess.com", false), (true, "", false), (false, "chatgpt.com", false), (false, "chatgpt.com", true)] {
            let p = vpn_core::warp::profile(&keys, "WARP", &Options { http2, sni: sni.into(), ipv6: *ipv6, opener: stun, ..Default::default() });
            let p = match &entry {
                Some(e) => vpn_core::chain::attach(&p, e),
                None => p,
            };
            let ms = vpn_core::connect::prove(&bin, &p, PROBE, &Tuning::default()).await;
            println!("http2={http2} sni={sni:?} ipv6={ipv6} stun={stun}: {ms:?}");
            assert!(ms.is_ok() || report, "http2={http2} sni={sni:?} ipv6={ipv6} stun={stun}");
        }
    }
    if let Some(link) = set("TUNRAY_WARP_BEHIND") {
        let warp = vpn_core::warp::profile(&keys, "WARP", &Options { http2: true, sni: "chatgpt.com".into(), ..Default::default() });
        let behind = vpn_core::chain::attach(&vpn_core::parse::parse_link(&link).expect("the link"), &warp);
        let ms = vpn_core::connect::prove(&bin, &behind, PROBE, &Tuning::default()).await;
        println!("behind WARP: {ms:?}");
        assert!(ms.is_ok());
    }
}

#[tokio::test]
#[ignore = "contacts Cloudflare's WARP API"]
async fn a_new_warp_device_carries_traffic_over_wireguard_on_every_port() {
    let bin = xray();
    let keys = vpn_core::warp::register(&reqwest::Client::new(), true).await.expect("WARP registration");
    assert_eq!(keys.public_key, vpn_core::warp::WG_PEER, "WARP servers are told apart by this key");
    let entry = set("TUNRAY_WARP_ENTRY").map(|l| vpn_core::parse::parse_link(&l).expect("the entry link"));
    let report = set("TUNRAY_WARP_REPORT").is_some();
    let addresses: &[(bool, bool)] = if set("TUNRAY_WARP_IPV6").is_some() { &[(false, false), (false, true), (true, false)] } else { &[(false, false), (false, true)] };
    for (ipv6, second) in addresses {
        for port in vpn_core::warp::WG_PORTS {
            for opener in [false, true] {
                let p = vpn_core::warp::profile(&keys, "WARP", &Options { wireguard: true, ipv6: *ipv6, second: *second, opener, port, ..Default::default() });
                let p = match &entry {
                    Some(e) => vpn_core::chain::attach(&p, e),
                    None => p,
                };
                let ms = vpn_core::connect::prove(&bin, &p, PROBE, &Tuning::default()).await;
                println!("wireguard port={port} ipv6={ipv6} second={second} opener={opener}: {ms:?}");
                assert!(ms.is_ok() || report, "port={port} ipv6={ipv6} second={second} opener={opener}");
            }
        }
    }
}

#[tokio::test]
#[ignore = "contacts Cloudflare's WARP API"]
async fn random_packets_leave_before_the_wireguard_handshake() {
    let sink = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let keys = vpn_core::warp::register(&reqwest::Client::new(), true).await.expect("WARP registration");
    let mut p = vpn_core::warp::profile(&keys, "WARP", &Options { wireguard: true, opener: true, ..Default::default() });
    (p.address, p.port) = ("127.0.0.1".into(), sink.local_addr().unwrap().port());
    let dial = tokio::spawn(async move { vpn_core::connect::prove(&xray(), &p, PROBE, &Tuning::default()).await });
    let mut sizes = Vec::new();
    let mut buf = [0u8; 2048];
    for _ in 0..4 {
        let (n, _) = tokio::time::timeout(std::time::Duration::from_secs(10), sink.recv_from(&mut buf)).await.expect("a packet").unwrap();
        println!("{n} bytes, {}", hex::encode(&buf[..4]));
        sizes.push(n);
    }
    dial.abort();
    assert!(sizes[..3].iter().all(|n| (40..=180).contains(n)));
    // WireGuard's handshake initiation: type 1, 148 bytes.
    assert_eq!((buf[0], sizes[3]), (1, 148));
}

#[tokio::test]
#[ignore = "runs the pinned Xray core"]
async fn the_stun_request_leaves_before_the_quic_handshake() {
    let sink = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let keys = vpn_core::warp::register(&reqwest::Client::new(), false).await.expect("WARP registration");
    let mut p = vpn_core::warp::profile(&keys, "WARP", &Options { opener: true, ..Default::default() });
    (p.address, p.port) = ("127.0.0.1".into(), sink.local_addr().unwrap().port());
    let dial = tokio::spawn(async move { vpn_core::connect::prove(&xray(), &p, PROBE, &Tuning::default()).await });
    let mut firsts = Vec::new();
    let mut buf = [0u8; 2048];
    for _ in 0..3 {
        let (n, _) = tokio::time::timeout(std::time::Duration::from_secs(10), sink.recv_from(&mut buf)).await.expect("a packet").unwrap();
        println!("{n} bytes, {}", hex::encode(&buf[..8]));
        firsts.push(buf[..8].to_vec());
    }
    dial.abort();
    // Two STUN requests with the magic cookie, then a QUIC long header.
    assert!(firsts[..2].iter().all(|b| b[..2] == [0, 1] && b[4..] == [0x21, 0x12, 0xa4, 0x42]));
    assert_eq!(firsts[2][0] & 0xc0, 0xc0);
}

/// TUNRAY_XRAY: another Xray to run. TUNRAY_WARP_IFACE: the adapter to leave through, beside a VPN. TUNRAY_WARP_KEYS: a
/// file to keep the keys in between runs, so a repeat doesn't register new devices.
#[tokio::test]
#[ignore = "contacts Cloudflare's WARP API and tries many of its addresses"]
async fn the_automatic_setup_finds_a_way_in() {
    use vpn_core::warp_scan::{KeySet, Scan, keys_of};
    let bin = set("TUNRAY_XRAY").map(PathBuf::from).unwrap_or_else(xray);
    let saved: Vec<vpn_core::Profile> = set("TUNRAY_WARP_KEYS").and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut keys = KeySet::default();
    for (wireguard, k) in saved.iter().filter_map(keys_of) {
        *(if wireguard { &mut keys.wireguard } else { &mut keys.masque }) = Some(k);
    }
    for wireguard in [true, false] {
        let slot = if wireguard { &mut keys.wireguard } else { &mut keys.masque };
        if slot.is_none() {
            *slot = Some(vpn_core::warp::register_direct(wireguard).await.expect("WARP registration"));
        }
    }
    if let Some(f) = set("TUNRAY_WARP_KEYS") {
        let servers = [(&keys.wireguard, Options { wireguard: true, ..Default::default() }), (&keys.masque, Options { http2: true, ..Default::default() })];
        let servers: Vec<_> = servers.iter().map(|(k, o)| vpn_core::warp::profile(k.as_ref().unwrap(), "WARP", o)).collect();
        std::fs::write(f, serde_json::to_vec(&servers).unwrap()).unwrap();
    }
    let cancel = Default::default();
    let ipv6 = vpn_core::warp_scan::has_ipv6();
    println!("ipv6={ipv6}");
    let scan = Scan { bin: &bin, keys: &keys, probe: PROBE, known: &[], interface: set("TUNRAY_WARP_IFACE"), ipv6, decoy: false, cancel: &cancel };
    let t0 = std::time::Instant::now();
    let mut last = None;
    let found = scan.run(&mut |p| last = Some((t0.elapsed(), p.clone())).inspect(|(t, p)| println!("{:>6} ms {p:?}", t.as_millis()))).await.expect("the scan");
    println!("{} ms, last step {last:?}", t0.elapsed().as_millis());
    for f in &found {
        let opener = match (f.options.opener, f.options.stun || !f.options.wireguard) {
            (false, _) => "none",
            (true, true) => "stun",
            (true, false) => "noise",
        };
        println!("{:?} {}:{} sni={:?} opener={opener} ms={} passed={} upload={:?}", f.lane, f.options.address, f.options.port, f.options.sni, f.ms, f.passed, f.upload);
    }
    assert!(!found.is_empty());
    // What was found has to connect the way the app does it, and keep carrying traffic.
    let tuning = Tuning { interface: set("TUNRAY_WARP_IFACE"), ..Default::default() };
    for f in &found {
        let of = if f.options.wireguard { &keys.wireguard } else { &keys.masque };
        let p = vpn_core::warp::profile(of.as_ref().unwrap(), "WARP", &f.options);
        for i in 1..=5 {
            let t0 = std::time::Instant::now();
            let [a, b] = vpn_core::xray::process::free_ports(2).unwrap()[..] else { unreachable!() };
            let local = vpn_core::xray::config::LocalInbound::loopback(a, b, vpn_core::xray::config::Credentials::random());
            match vpn_core::connect::open_on(&bin, &p, PROBE, local, &Default::default(), &tuning).await {
                Ok(s) => {
                    let up = t0.elapsed().as_millis();
                    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(s.socks_url()).unwrap()).timeout(std::time::Duration::from_secs(30)).build().unwrap();
                    let t1 = std::time::Instant::now();
                    let trace = async { client.get("https://www.cloudflare.com/cdn-cgi/trace").send().await?.text().await }.await.unwrap_or_else(|e| e.to_string());
                    let warp = trace.lines().filter(|l| ["warp=", "ip=", "loc=", "colo="].iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join(" ");
                    let down = async { client.get("https://speed.cloudflare.com/__down?bytes=2000000").send().await?.bytes().await }.await;
                    println!("{:?} connect {i}: up in {up} ms, {warp}, {:?} bytes in {} ms", f.lane, down.map(|b| b.len()).map_err(|e| e.to_string()), t1.elapsed().as_millis());
                    s.stop().await;
                }
                Err(e) => println!("{:?} connect {i}: failed after {} ms: {e:#}", f.lane, t0.elapsed().as_millis()),
            }
        }
    }
}
