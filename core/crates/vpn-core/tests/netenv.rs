// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::net::Ipv4Addr;

use vpn_core::netenv::{Adapter, ConflictKind, OWN_ADAPTER, conflicts, pick_tun_subnet};

fn adapter(name: &str, description: &str, if_type: u32, ip: [u8; 4], prefix: u8) -> Adapter {
    Adapter { luid: 0, name: name.into(), description: description.into(), if_type, up: true, ipv4: vec![(Ipv4Addr::from(ip), prefix)], ipv6: Vec::new(), dialup_vpn: false }
}

#[test]
fn register_5_another_vpn_adapter_is_reported_but_does_not_block_tun() {
    let found = conflicts(
        &[
            adapter("Wi-Fi", "Intel Wireless-AC 9560", 71, [192, 168, 1, 20], 24),
            adapter("Local Area Connection", "Hotspot Shield WinTun Adapter", 53, [100, 127, 255, 253], 32),
            adapter("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter", 6, [172, 22, 16, 1], 20),
            adapter(OWN_ADAPTER, "Wintun Userspace Tunnel", 53, [172, 19, 0, 1], 30),
        ],
        Some("127.0.0.1:10808"),
    );
    let kinds: Vec<_> = found.iter().map(|c| (c.kind, c.blocks_tun)).collect();
    assert_eq!(kinds, vec![(ConflictKind::VpnAdapter, false), (ConflictKind::SystemProxy, false)], "{found:#?}");
    assert_eq!(found[0].name, "Hotspot Shield");
}

#[test]
fn register_5_a_clean_system_has_no_conflicts() {
    let found = conflicts(&[adapter("Ethernet", "Realtek PCIe GbE", 6, [10, 0, 0, 5], 24)], None);
    assert!(found.is_empty());
}

#[test]
fn register_6_tun_subnet_avoids_ranges_in_use() {
    assert_eq!(pick_tun_subnet(&[]), Some((Ipv4Addr::new(172, 19, 0, 0), 30)));
    let used = [(Ipv4Addr::new(172, 16, 0, 0), 12)];
    let (ip, prefix) = pick_tun_subnet(&used).unwrap();
    assert_eq!((ip, prefix), (Ipv4Addr::new(10, 200, 0, 0), 30));
    let busy: Vec<_> = (19..=31).map(|b| (Ipv4Addr::new(172, b, 0, 1), 24)).chain([(Ipv4Addr::new(10, 0, 0, 0), 8)]).collect();
    assert_eq!(pick_tun_subnet(&busy), Some((Ipv4Addr::new(192, 168, 250, 0), 30)));
}

#[cfg(windows)]
#[test]
fn live_scan_is_fast() {
    let t = std::time::Instant::now();
    for _ in 0..10 {
        let _ = vpn_core::netenv::scan(false);
    }
    let per = t.elapsed() / 10;
    println!("scan takes {per:?}");
    assert!(per < std::time::Duration::from_millis(100));
}

#[tokio::test]
async fn registers_1_to_3_vpn_mode_config_is_valid_xray() {
    use vpn_core::xray::config::{Credentials, LocalInbound, TunOptions, tun_config};
    let cores = vpn_core::xray::core::CoreStore::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let (version, bin) = cores.active_binary().unwrap();
    if cfg!(windows) {
        cores.verify_wintun(&version).unwrap();
    }
    let link = "vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.10:443?security=reality&type=xhttp&path=%2Fapi&mode=packet-up&sni=cdn.example.net&pbk=q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM&sid=ab12&fp=chrome#t";
    let p = vpn_core::parse::parse_link(link).unwrap();
    let local = LocalInbound { socks_port: 20900, http_port: 20901, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let cfg = tun_config(&p, &local, &TunOptions::default()).unwrap();
    let tun = &cfg["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-tun").unwrap()["settings"];
    assert_eq!(tun["autoOutboundsInterface"], "auto", "register 1: Xray's own sockets must bind to the physical adapter");
    assert_eq!(tun["autoSystemRoutingTable"][0], if cfg!(target_os = "macos") { "1.0.0.0/8" } else { "0.0.0.0/2" }, "register 5: leave the default route alone, and beat other VPNs' /1 routes");
    assert_eq!(tun["autoSystemWfpBlockLeak"][0], "dns", "register 3: block DNS outside the tunnel");
    let tun_dns = cfg["routing"]["rules"].as_array().unwrap().iter().find(|r| r["inboundTag"] == serde_json::json!(["in-tun"])).unwrap();
    assert_eq!(tun_dns["outboundTag"], "dns-out", "register 2: DNS is answered by Xray, not the packet path");
    assert_eq!(cfg["dns"]["servers"][0]["address"], "tcp://8.8.8.8", "plain DNS over TCP first, which any server that carries TCP passes on");
    assert_eq!(cfg["dns"]["servers"][1]["address"], "https://dns.google/dns-query", "DoH by name, for servers that refuse bare IPs");
    assert_eq!(cfg["dns"]["enableParallelQuery"], true, "both resolvers are asked at once, so one slow resolver does not stall lookups");
    config_check_ok(&bin, &cfg).await;
}

async fn config_check_ok(bin: &std::path::Path, cfg: &serde_json::Value) {
    vpn_core::xray::core::config_check(bin, cfg).await.expect("Xray rejected the VPN-mode config");
}

#[tokio::test]
async fn chaining_through_another_vpn_is_valid_xray() {
    use vpn_core::xray::config::{Credentials, LocalInbound, TunOptions, tun_config};
    let other = adapter("HotspotShield WinTun", "Wintun Tunnel", 53, [100, 127, 255, 253], 30);
    let chain = vpn_core::netenv::chain_adapter(&[adapter("Wi-Fi", "Intel Wi-Fi 6 AX200", 71, [192, 168, 100, 8], 24), other.clone()]).unwrap();
    assert_eq!(chain.name, "HotspotShield WinTun");
    assert!(vpn_core::netenv::chain_adapter(&[other.clone(), adapter("wg0", "WireGuard Tunnel", 53, [10, 66, 0, 2], 32)]).is_none(), "two other VPNs: refuse rather than guess");

    let cores = vpn_core::xray::core::CoreStore::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let (_, bin) = cores.active_binary().unwrap();
    let p = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.10:443?security=tls&type=ws&path=%2Fws&sni=cdn.example.net#t").unwrap();
    let local = LocalInbound { socks_port: 20910, http_port: 20911, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let cfg = tun_config(&p, &local, &TunOptions { block_leaks: false, outbound_interface: Some(chain.name.clone()), ..Default::default() }).unwrap();
    let tun = &cfg["inbounds"].as_array().unwrap().iter().find(|i| i["tag"] == "in-tun").unwrap()["settings"];
    assert_eq!(tun["autoOutboundsInterface"], "HotspotShield WinTun");
    assert_eq!(tun["autoSystemWfpBlockLeak"], serde_json::json!(["misconfigtun"]));
    vpn_core::xray::core::config_check(&bin, &cfg).await.expect("Xray rejected the chained config");
}

#[test]
fn a_vpn_that_is_installed_but_disconnected_is_not_a_conflict() {
    let mut hs = adapter("Local Area Connection", "Hotspot Shield WinTun Adapter", 53, [100, 127, 255, 253], 32);
    hs.up = false;
    assert!(conflicts(&[adapter("Wi-Fi", "Intel Wireless-AC 9560", 71, [192, 168, 1, 20], 24), hs], None).is_empty());
}

#[test]
fn an_idle_vpn_service_is_not_a_conflict_but_a_connected_one_is() {
    let wifi = adapter("Wi-Fi", "Intel Wireless-AC 9560", 71, [192, 168, 1, 20], 24);
    // Mullvad's service running while disconnected: its adapter is up with no address, or a link-local one only.
    let mut bare = adapter("Mullvad", "Mullvad Tunnel", 65, [0, 0, 0, 0], 0);
    bare.ipv4.clear();
    let link_local = adapter("Mullvad", "Mullvad Tunnel", 65, [169, 254, 12, 7], 16);
    for idle in [&bare, &link_local] {
        let list = [wifi.clone(), idle.clone()];
        assert!(conflicts(&list, None).is_empty(), "{idle:?}");
        assert_eq!(vpn_core::netenv::other_vpn(&list), None);
        assert_eq!(vpn_core::netenv::chain_adapter(&list), None);
    }
    let connected = adapter("Mullvad", "Mullvad Tunnel", 65, [10, 64, 12, 7], 32);
    let list = [wifi, connected];
    assert_eq!(conflicts(&list, None).iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Mullvad"]);
    assert_eq!(vpn_core::netenv::other_vpn(&list), Some("Mullvad".into()));
}

#[test]
fn a_vpn_with_only_ipv6_is_listed_but_not_chained_through() {
    let wifi = adapter("Wi-Fi", "Intel Wireless-AC 9560", 71, [192, 168, 1, 20], 24);
    let mut v6 = adapter("Mullvad", "Mullvad Tunnel", 65, [0, 0, 0, 0], 0);
    v6.ipv4.clear();
    v6.ipv6 = vec!["fe80::1".parse().unwrap()];
    assert!(conflicts(&[wifi.clone(), v6.clone()], None).is_empty(), "link-local only is idle");
    v6.ipv6.push("fc00:bbbb:bbbb:bb01::1".parse().unwrap());
    let list = [wifi, v6];
    assert_eq!(conflicts(&list, None).iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Mullvad"]);
    assert_eq!(vpn_core::netenv::other_vpn(&list), None);
    assert_eq!(vpn_core::netenv::chain_adapter(&list), None);
}

#[test]
fn a_connected_vpn_is_named_by_product() {
    let found = conflicts(&[adapter("HotspotShield WinTun", "Wintun Tunnel", 53, [100, 127, 255, 253], 30)], None);
    assert_eq!(found.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Hotspot Shield"]);
}

#[test]
fn tests_bind_to_wifi_only_while_another_vpn_is_connected() {
    let wifi = adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX200", 71, [192, 168, 1, 20], 24);
    let hyperv = adapter("vEthernet (Default Switch)", "Hyper-V Virtual Ethernet Adapter", 6, [172, 20, 112, 1], 20);
    let hs = adapter("HotspotShield WinTun", "Wintun Tunnel", 53, [100, 127, 255, 253], 30);
    assert_eq!(vpn_core::netenv::physical_adapter(&[hyperv.clone(), wifi.clone(), hs]), Some("Wi-Fi".into()));
    assert_eq!(vpn_core::netenv::physical_adapter(&[hyperv, wifi]), None, "no other VPN: nothing to go around");
}

#[test]
fn tests_also_go_around_tunrays_own_vpn_mode() {
    let wifi = adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX200", 71, [192, 168, 1, 20], 24);
    let ours = adapter(OWN_ADAPTER, "Wintun Userspace Tunnel", 53, [172, 19, 0, 1], 30);
    assert_eq!(vpn_core::netenv::physical_adapter(&[wifi, ours]), Some("Wi-Fi".into()));
}

#[test]
fn the_way_out_follows_the_default_route() {
    use vpn_core::netenv::way_out;
    let with = |luid, a: Adapter| Adapter { luid, ..a };
    let lan = with(1, adapter("Ethernet", "Realtek PCIe GbE", 6, [10, 0, 0, 5], 24));
    let wifi = with(2, adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX200", 71, [192, 168, 1, 20], 24));
    let bridge = with(3, adapter("vEthernet (External)", "Hyper-V Virtual Ethernet Adapter", 6, [192, 168, 1, 30], 24));
    let ours = with(4, adapter(OWN_ADAPTER, "Wintun Userspace Tunnel", 53, [172, 19, 0, 1], 30));
    let vpn = with(5, adapter("HotspotShield WinTun", "Wintun Tunnel", 53, [100, 127, 255, 253], 30));
    let all = [lan, wifi, bridge, ours, vpn];
    assert_eq!(way_out(&all, &[(2, 35)]), Some("Wi-Fi".into()), "Ethernet without a route leads nowhere");
    assert_eq!(way_out(&all, &[(4, 0), (5, 1), (2, 35), (1, 281)]), Some("Wi-Fi".into()), "tunnels don't count");
    assert_eq!(way_out(&all, &[(4, 0), (3, 25)]), Some("vEthernet (External)".into()));
    assert_eq!(way_out(&all, &[(4, 0)]), None);
}

#[test]
fn a_tunnel_alone_is_no_network() {
    use vpn_core::netenv::{is_down, no_way_out};
    let wifi = adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX200", 71, [192, 168, 1, 20], 24);
    let ours = adapter(OWN_ADAPTER, "Wintun Userspace Tunnel", 53, [172, 19, 0, 1], 30);
    let vpn = adapter("HotspotShield WinTun", "Wintun Tunnel", 53, [100, 127, 255, 253], 30);
    let (tun, other) = ([172, 19, 0, 1].into(), [100, 127, 255, 253].into());
    let all = [wifi.clone(), ours.clone(), vpn];
    assert!(no_way_out(&all, tun, |_| false) && no_way_out(&all, other, |_| false));
    assert!(!no_way_out(&all, tun, |_| true), "the network under it still leads out");
    assert!(!no_way_out(&all, [192, 168, 1, 20].into(), |_| false), "sent from the real adapter");
    let unplugged = Adapter { up: false, ..wifi.clone() };
    assert!(no_way_out(&[unplugged], [192, 168, 1, 20].into(), |_| false), "an unplugged adapter can keep its route");
    let unplugged = [Adapter { up: false, ..wifi.clone() }, ours.clone()];
    assert!(is_down(&unplugged, "Wi-Fi") && !is_down(&unplugged, OWN_ADAPTER));
    assert!(!is_down(&unplugged, "eth7"), "an adapter not in the list may well work");
    let six = Adapter { ipv6: vec!["2001:db8::5".parse().unwrap()], ..wifi };
    assert!(!no_way_out(&[six, ours], tun, |_| false), "an IPv6-only network");
}

#[test]
fn a_network_key_is_a_salted_hash_that_stays_the_same() {
    use vpn_core::netenv::{key_of, network_id, new_salt};
    let mac = [0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e];
    let salt = new_salt();
    let k = key_of(salt.as_bytes(), "router", &mac);
    assert_eq!(k, key_of(salt.as_bytes(), "router", &mac));
    assert_eq!(k.len(), 24);
    assert!(!k.contains("1a2b3c"), "the address itself isn't in it");
    assert_ne!(k, key_of(salt.as_bytes(), "network", &mac));
    assert_ne!(k, key_of(salt.as_bytes(), "router", &[0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5f]));
    let other = new_salt();
    assert_ne!(salt, other);
    assert_ne!(k, key_of(other.as_bytes(), "router", &mac), "another install's salt gives another key");
    // This PC's own network, read twice.
    assert_eq!(network_id(salt.as_bytes()).map(|n| n.network), network_id(salt.as_bytes()).map(|n| n.network));
}

#[test]
fn windows_says_whether_this_connection_is_metered() {
    // This PC's own connection, read twice. Either answer is fine, as long as asking works.
    assert_eq!(vpn_core::netenv::metered(), vpn_core::netenv::metered());
}
