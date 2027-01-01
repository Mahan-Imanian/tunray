// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Every way in the WARP scan tries has to be a config the pinned Xray accepts. Xray only checks the config here, so
//! nothing leaves the PC.

use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use vpn_core::warp::{self, Keys, Options};
use vpn_core::xray::config::{Credentials, LocalInbound, Tuning};

fn keys() -> (Keys, Keys) {
    let wg = Keys { private_key: B64.encode([7u8; 32]), public_key: warp::WG_PEER.into(), address: vec!["172.16.0.2/32".into(), "2606:4700:110:8a36::1/128".into()], reserved: vec![1, 2, 3] };
    let (private, public) = warp::new_key().unwrap();
    let masque = Keys { private_key: B64.encode(private), public_key: B64.encode(public), address: wg.address.clone(), reserved: Vec::new() };
    (wg, masque)
}

#[tokio::test]
async fn every_way_the_scan_tries_is_a_config_xray_accepts() {
    let cores = vpn_core::xray::core::CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let bin = match cores.active_binary() {
        Ok((_, bin)) => bin,
        // CI fetches the pinned cores first, so a missing Xray there is a failure.
        Err(e) if std::env::var_os("CI").is_some() => panic!("no Xray to check the configs with: {e:#}"),
        Err(e) => {
            eprintln!("SKIPPED: no Xray in core/cores, so no config was checked: {e:#}");
            return;
        }
    };
    let (wg, masque) = keys();
    let mut rng = rand::rng();
    let mut all = Vec::new();
    for n in 0..6 {
        let servers: Vec<_> = vpn_core::warp_scan::round(n, true, &mut rng).iter().map(|o| warp::profile(if o.wireguard { &wg } else { &masque }, "WARP", o)).collect();
        let free: Vec<u16> = (0..servers.len() as u16).map(|i| 21_000 + i).collect();
        let plan = vpn_core::xray::config::test_config_via(&servers, &free, &Credentials::random(), Some("Wi-Fi"), &Default::default());
        assert!(plan.ports.iter().all(|(_, p)| p.is_some()));
        vpn_core::xray::core::config_check(&bin, &plan.config).await.unwrap_or_else(|e| panic!("round {n}: {e:#}"));
        all.extend(servers);
    }
    // One of each kind the way a connect builds it.
    let kinds = [
        Options { wireguard: true, opener: true, port: 7559, ..Default::default() },
        Options { wireguard: true, opener: true, stun: true, port: 4500, ..Default::default() },
        Options { http2: true, sni: "www.chess.com".into(), ipv6: true, address: "2606:4700:103::9a3:1".into(), ..Default::default() },
        Options { opener: true, port: 8095, address: "162.159.199.1".into(), sni: "chatgpt.com".into(), ..Default::default() },
    ];
    for o in kinds {
        let p = warp::profile(if o.wireguard { &wg } else { &masque }, "WARP", &o);
        let local = LocalInbound::loopback(21_100, 21_101, Credentials::random());
        let cfg = vpn_core::xray::config::connect_config_tuned(&p, &local, &Default::default(), &Tuning { interface: Some("Wi-Fi".into()), ..Default::default() }).unwrap();
        vpn_core::xray::core::config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{o:?}: {e:#}"));
    }
    assert!(all.len() >= 150);
}

#[tokio::test]
async fn the_split_relay_for_warp_keys_is_a_config_xray_accepts() {
    let cores = vpn_core::xray::core::CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let bin = match cores.active_binary() {
        Ok((_, bin)) => bin,
        Err(e) if std::env::var_os("CI").is_some() => panic!("no Xray to check the config with: {e:#}"),
        Err(e) => {
            eprintln!("SKIPPED: no Xray in core/cores: {e:#}");
            return;
        }
    };
    let cfg = warp::split_relay([21_100, 21_101, 21_102], &Credentials::random());
    assert_eq!(cfg["outbounds"][0]["streamSettings"]["finalmask"]["tcp"][0]["type"], "fragment");
    vpn_core::xray::core::config_check(&bin, &cfg).await.unwrap();
}

/// Sends a request through the split relay to Cloudflare, without registering anything. Run with --ignored.
#[tokio::test]
#[ignore]
async fn the_split_relay_reaches_cloudflare() {
    let cores = vpn_core::xray::core::CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let (_, bin) = cores.active_binary().unwrap();
    let creds = Credentials::random();
    let free = vpn_core::xray::process::free_ports(3).unwrap();
    let port = free[0];
    let mut child = vpn_core::xray::process::spawn(&bin, &warp::split_relay([free[0], free[1], free[2]], &creds)).await.unwrap();
    vpn_core::xray::process::wait_port_or_exit(&mut child, port, std::time::Duration::from_secs(5)).await.unwrap();
    let proxy = reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)).unwrap();
    // Any HTTP answer means the split TLS hello got through to the API.
    let r = reqwest::Client::builder().proxy(proxy).build().unwrap().get("https://api.cloudflareclient.com/").send().await;
    let _ = child.start_kill();
    let r = r.unwrap();
    assert!(r.headers().get("server").is_some_and(|v| v.as_bytes().starts_with(b"cloudflare")), "{r:?}");
}
