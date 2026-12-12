// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Registers a real WARP device and connects through it with the pinned Xray, over HTTP/2 and HTTP/3, with a chosen
//! TLS name, and with a server behind it as its entry. It contacts Cloudflare, so it runs only when asked:
//! `cargo test -p vpn-core --test warp_live -- --ignored --nocapture`. Set TUNRAY_WARP_BEHIND to a share link to also
//! reach that server through WARP.

use std::path::PathBuf;

use vpn_core::xray::config::Tuning;
use vpn_core::xray::core::CoreStore;

const PROBE: &str = "https://www.gstatic.com/generate_204";

fn xray() -> PathBuf {
    CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")).active_binary().expect("the pinned Xray core").1
}

#[tokio::test]
#[ignore = "contacts Cloudflare's WARP API"]
async fn a_new_warp_device_carries_traffic_over_http2_and_http3_with_any_name() {
    let bin = xray();
    let keys = vpn_core::warp::register(&reqwest::Client::new()).await.expect("WARP registration");
    // TUNRAY_WARP_ENTRY: reach WARP itself through that server, for a network where WARP can't be reached directly.
    let entry = std::env::var("TUNRAY_WARP_ENTRY").ok().map(|l| vpn_core::parse::parse_link(&l).expect("the entry link"));
    for (http2, sni) in [(true, "chatgpt.com"), (true, ""), (false, "chatgpt.com")] {
        let p = vpn_core::warp::profile(&keys, "WARP", http2, sni);
        let p = match &entry {
            Some(e) => vpn_core::chain::attach(&p, e),
            None => p,
        };
        let ms = vpn_core::connect::prove(&bin, &p, PROBE, &Tuning::default()).await;
        println!("http2={http2} sni={sni:?}: {ms:?}");
        assert!(ms.is_ok(), "http2={http2} sni={sni:?}");
    }
    if let Ok(link) = std::env::var("TUNRAY_WARP_BEHIND") {
        let warp = vpn_core::warp::profile(&keys, "WARP", true, "chatgpt.com");
        let behind = vpn_core::chain::attach(&vpn_core::parse::parse_link(&link).expect("the link"), &warp);
        let ms = vpn_core::connect::prove(&bin, &behind, PROBE, &Tuning::default()).await;
        println!("behind WARP: {ms:?}");
        assert!(ms.is_ok());
    }
}
