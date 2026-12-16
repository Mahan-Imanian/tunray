// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Registers a real WARP device and connects through it with the pinned Xray, over HTTP/2 and HTTP/3, with a chosen
//! TLS name, with and without the STUN opener, and with a server behind it as its entry. It contacts Cloudflare, so it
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
    let keys = vpn_core::warp::register(&reqwest::Client::new()).await.expect("WARP registration");
    let entry = set("TUNRAY_WARP_ENTRY").map(|l| vpn_core::parse::parse_link(&l).expect("the entry link"));
    let report = set("TUNRAY_WARP_REPORT").is_some();
    let families: &[bool] = if set("TUNRAY_WARP_IPV6").is_some() { &[false, true] } else { &[false] };
    for ipv6 in families {
        for (http2, sni, stun) in [(true, "chatgpt.com", false), (true, "www.chess.com", false), (true, "", false), (false, "chatgpt.com", false), (false, "chatgpt.com", true)] {
            let p = vpn_core::warp::profile(&keys, "WARP", &Options { http2, sni: sni.into(), ipv6: *ipv6, stun });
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
#[ignore = "runs the pinned Xray core"]
async fn the_stun_request_leaves_before_the_quic_handshake() {
    let sink = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let keys = vpn_core::warp::register(&reqwest::Client::new()).await.expect("WARP registration");
    let mut p = vpn_core::warp::profile(&keys, "WARP", &Options { stun: true, ..Default::default() });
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
