// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The Xray config that sits in front of OpenVPN, and what VPN mode without OpenVPN keeps.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use vpn_core::xray::config::{Credentials, LocalInbound, TUN_DNS, TunOptions, tun_config};
use vpn_core::xray::core::{CoreStore, config_check};
use vpn_core::xray::process::{Supervisor, SupervisorOptions, free_ports};

fn xray() -> Option<PathBuf> {
    match CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")).active_binary() {
        Ok((_, b)) => Some(b),
        Err(e) => {
            eprintln!("skipping: no pinned Xray core ({e:#})");
            None
        }
    }
}

fn ovpn_profile() -> vpn_core::model::Profile {
    vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", None).unwrap().profile
}

fn fronted(proxy_interface: &str, local: &LocalInbound) -> Value {
    let opts = TunOptions { proxy_interface: Some(proxy_interface.into()), outbound_interface: Some("Wi-Fi".into()), lan_interface: None, ..Default::default() };
    tun_config(&ovpn_profile(), local, &opts).unwrap()
}

fn outbound<'a>(cfg: &'a Value, tag: &str) -> &'a Value {
    cfg["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == tag).unwrap_or_else(|| panic!("no {tag} outbound"))
}

fn resolver_hosts(cfg: &Value) -> Vec<String> {
    cfg["dns"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let a = s["address"].as_str().unwrap();
            a.split_once("://").and_then(|(_, r)| r.split('/').next()).unwrap_or_else(|| panic!("no scheme: {a}")).to_string()
        })
        .collect()
}

#[test]
fn in_front_of_openvpn_resolvers_need_no_lookup_and_freedom_uses_xrays_dns() {
    let cfg = fronted("TunRay OpenVPN", &LocalInbound::loopback(10910, 10911, Credentials::random()));
    let hosts = resolver_hosts(&cfg);
    assert!(!hosts.is_empty());
    for h in &hosts {
        assert!(h.parse::<std::net::IpAddr>().is_ok(), "resolver {h} needs a lookup through the system resolver, which the TUN captures");
    }
    assert!(hosts.contains(&"1.1.1.1".to_string()) && hosts.contains(&"8.8.8.8".to_string()));

    let proxy = outbound(&cfg, "proxy");
    assert_eq!(proxy["protocol"], "freedom");
    assert_eq!(proxy["settings"]["domainStrategy"], "UseIPv4");
    assert_eq!(proxy["streamSettings"]["sockopt"]["interface"], "TunRay OpenVPN");
    assert_eq!(outbound(&cfg, "direct")["settings"]["domainStrategy"], "UseIPv4");
    assert_eq!(cfg["dns"]["queryStrategy"], "UseIPv4");

    let rules = cfg["routing"]["rules"].as_array().unwrap();
    let dns_rule = rules.iter().find(|r| r["inboundTag"] == serde_json::json!(["dns-internal"])).expect("no rule for Xray's own lookups");
    assert_eq!(dns_rule["outboundTag"], "proxy");
    let hijack = rules.iter().find(|r| r["port"] == "53").expect("no rule for lookups caught by the TUN");
    assert_eq!(hijack["outboundTag"], "dns-out");
}

#[test]
fn vpn_mode_without_openvpn_keeps_its_dns_and_outbounds() {
    let p = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.10:443?security=tls&sni=a.example.com#n").unwrap();
    let cfg = tun_config(&p, &LocalInbound::loopback(10920, 10921, Credentials::random()), &TunOptions::default()).unwrap();
    let addrs: Vec<&str> = cfg["dns"]["servers"].as_array().unwrap().iter().map(|s| s["address"].as_str().unwrap()).collect();
    assert_eq!(addrs, TUN_DNS);
    assert_eq!(cfg["dns"]["queryStrategy"], "UseIP");
    assert_eq!(outbound(&cfg, "proxy")["protocol"], "vless");
    assert!(outbound(&cfg, "direct").get("settings").is_none());
}

#[tokio::test]
async fn the_fronted_config_passes_xray_validation() {
    let Some(bin) = xray() else { return };
    let cfg = fronted("TunRay OpenVPN", &LocalInbound::loopback(10930, 10931, Credentials::random()));
    config_check(&bin, &cfg).await.unwrap();
}

/// The fronted outbounds and DNS behind the SOCKS inbound only (a TUN needs admin rights), with the freedom outbound
/// bound to a real adapter in place of OpenVPN's. Needs internet: `TUNRAY_SIM_IFACE=Wi-Fi cargo test --test fronted -- --ignored`.
#[tokio::test]
#[ignore]
async fn fronted_dns_and_https_work_behind_socks() {
    let Some(bin) = xray() else { return };
    let iface = std::env::var("TUNRAY_SIM_IFACE").unwrap_or_else(|_| "Wi-Fi".into());
    let ports = free_ports(2).unwrap();
    let local = LocalInbound::loopback(ports[0], ports[1], Credentials::random());
    let mut cfg = fronted(&iface, &local);
    cfg["inbounds"].as_array_mut().unwrap().retain(|i| i["tag"] != "in-tun");
    cfg["log"] = serde_json::json!({ "loglevel": "info" });
    let sup = Supervisor::start(bin, cfg, SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await.unwrap();
    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    let mut results = Vec::new();
    for _ in 0..3 {
        results.push(vpn_core::connect::verify_through(&socks, "https://www.gstatic.com/generate_204", Duration::from_secs(10)).await);
    }
    sup.stop().await;
    for r in &results {
        eprintln!("generate_204 through the fronted outbounds: {r:?}");
    }
    assert!(results.iter().all(|r| r.is_ok()));
}
