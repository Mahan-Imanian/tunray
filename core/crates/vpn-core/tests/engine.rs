// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vpn_core::connect::{self, SwitchOutcome};
use vpn_core::model::Profile;
use vpn_core::parse::parse_link;
use vpn_core::tester::{self, CancellationToken, Outcome, TestOptions};
use vpn_core::xray::config::{Credentials, LocalInbound, connect_config, test_config};
use vpn_core::xray::core::{CoreStore, config_check, sha256_file};
use vpn_core::xray::process::{Supervisor, SupervisorOptions, free_ports, spawn, wait_port};

const UUID: &str = "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10";
const PBK: &str = "q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM";

fn cores_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")
}

fn xray() -> Option<PathBuf> {
    let store = CoreStore::new(cores_dir());
    match store.active_binary() {
        Ok((_, b)) => Some(b),
        Err(e) => {
            eprintln!("skipping: no pinned Xray core ({e:#})");
            None
        }
    }
}

async fn probe_server() -> u16 {
    let v4 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = v4.local_addr().unwrap().port();
    for l in [Some(v4), tokio::net::TcpListener::bind(("::1", port)).await.ok()].into_iter().flatten() {
        serve_204(l);
    }
    port
}

fn serve_204(l: tokio::net::TcpListener) {
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let _ = s.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            });
        }
    });
}

async fn local_vless_server(bin: &std::path::Path) -> (tokio::process::Child, Profile) {
    let port = free_ports(1).unwrap()[0];
    let cfg = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" }, "streamSettings": { "network": "raw", "security": "none" } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let child = spawn(bin, &cfg).await.unwrap();
    wait_port(port, Duration::from_secs(8)).await.unwrap();
    let profile = parse_link(&format!("vless://{UUID}@127.0.0.1:{port}?type=tcp&security=none&encryption=none#local-test")).unwrap();
    (child, profile)
}

fn dead_profile() -> Profile {
    let port = free_ports(1).unwrap()[0];
    parse_link(&format!("vless://{UUID}@127.0.0.1:{port}?type=tcp&security=none#dead")).unwrap()
}

#[tokio::test]
async fn register_9_generated_configs_pass_xray_validation() {
    let Some(bin) = xray() else { return };
    let links = [
        format!("vless://{UUID}@203.0.113.10:443?type=tcp&security=reality&pbk={PBK}&sid=ab12&sni=www.example.com&fp=chrome&flow=xtls-rprx-vision#reality-vision"),
        format!("vless://{UUID}@203.0.113.11:443?type=xhttp&path=%2Fapi&mode=auto&security=reality&pbk={PBK}&sni=cdn.example.net#reality-xhttp"),
        format!("vless://{UUID}@203.0.113.12:443?type=grpc&serviceName=svc&security=tls&sni=g.example.com&fp=chrome#grpc-tls"),
        "trojan://secret@203.0.113.13:443?sni=t.example.com&type=ws&path=%2Fws#trojan-ws".to_string(),
        "ss://YWVzLTI1Ni1nY206cHc@203.0.113.14:8388#ss".to_string(),
    ];
    for l in links {
        let p = parse_link(&l).unwrap();
        let local = LocalInbound { socks_port: 10900, http_port: 10901, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
        let cfg = connect_config(&p, &local).unwrap();
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
    }
}

#[test]
fn register_13_local_inbounds_require_auth_and_loopback() {
    let p = parse_link(&format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example#x")).unwrap();
    let local = LocalInbound { socks_port: 10900, http_port: 10901, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let cfg = connect_config(&p, &local).unwrap();
    for ib in cfg["inbounds"].as_array().unwrap() {
        assert_eq!(ib["listen"], "127.0.0.1");
        assert!(!ib["settings"]["accounts"].as_array().unwrap().is_empty(), "inbound {} has no credentials", ib["tag"]);
    }
    assert_eq!(cfg["inbounds"][0]["settings"]["auth"], "password");
    let plan = test_config(&[p], &[20000], &local.creds);
    assert_eq!(plan.config["inbounds"][0]["settings"]["auth"], "password");
}

#[tokio::test]
async fn register_13_socks_without_credentials_is_refused() {
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = probe_server().await;
    let session = connect::open(&bin, &profile, &format!("http://localhost:{probe}/"), None).await.unwrap();
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", session.local.socks_port)).await.unwrap();
    s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
    let mut reply = [0u8; 2];
    s.read_exact(&mut reply).await.unwrap();
    assert_eq!(reply, [0x05, 0xFF], "SOCKS accepted a client with no credentials");
    session.stop().await;
}

#[tokio::test]
async fn register_11_dead_server_never_reports_connected() {
    let Some(bin) = xray() else { return };
    let probe = probe_server().await;
    let r = connect::open(&bin, &dead_profile(), &format!("http://localhost:{probe}/"), None).await;
    assert!(r.is_err(), "a dead server produced a session");
}

#[tokio::test]
async fn register_12_switch_to_dead_server_keeps_current_tunnel() {
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &profile, &probe, None).await.unwrap();
    match connect::switch(&bin, session, &dead_profile(), &probe).await {
        SwitchOutcome::KeptCurrent { current, .. } => {
            connect::verify_through(&current.socks_url(), &probe, Duration::from_secs(5)).await.expect("current tunnel stopped working");
            current.stop().await;
        }
        SwitchOutcome::Switched(_) | SwitchOutcome::Lost { .. } => panic!("switched to a dead server"),
    }
}

#[tokio::test]
async fn register_8_core_crash_is_restarted() {
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let ports = free_ports(2).unwrap();
    let local = LocalInbound { socks_port: ports[0], http_port: ports[1], creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let cfg = connect_config(&profile, &local).unwrap();
    let sup = Supervisor::start(bin.clone(), cfg, SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await.unwrap();
    let first = *sup.pid.borrow();
    assert!(first > 0);
    let (kill, args) = if cfg!(windows) { ("taskkill", ["/F", "/PID"].as_slice()) } else { ("kill", ["-9"].as_slice()) };
    let killed = std::process::Command::new(kill).args(args).arg(first.to_string()).output().unwrap();
    assert!(killed.status.success(), "the test could not end Xray");
    let mut pid = sup.pid.clone();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            pid.changed().await.unwrap();
            if *pid.borrow() != first && *pid.borrow() != 0 {
                break;
            }
        }
    })
    .await
    .expect("Xray was not restarted after a crash");
    wait_port(local.socks_port, Duration::from_secs(8)).await.unwrap();
    let url = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    connect::verify_through(&url, &probe, Duration::from_secs(5)).await.expect("tunnel did not recover");
    sup.stop().await;
}

#[tokio::test]
async fn register_7_bad_core_update_rolls_back() {
    let Some(bin) = xray() else { return };
    let ours = PathBuf::from(bin.file_name().unwrap());
    let tmp = std::env::temp_dir().join(format!("vpn-core-test-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("26.12.31")).unwrap();
    std::fs::copy(&bin, tmp.join("26.12.31").join(&ours)).unwrap();
    let store = CoreStore::new(&tmp);
    let broken = PathBuf::from(if cfg!(windows) { r"C:\Windows\System32\where.exe" } else { "/usr/bin/true" });
    store.stage("99.0.0", &broken, &sha256_file(&broken).unwrap()).unwrap();
    let r = store.activate("99.0.0", |bin| async move { vpn_core::xray::core::version_of(&bin).await.map(|_| ()) }).await;
    assert!(r.is_err(), "a broken core was activated");
    assert_eq!(store.state().unwrap().active, "26.12.31");
    std::fs::write(tmp.join("26.12.31").join(&ours), b"tampered").unwrap();
    assert!(store.active_binary().is_err(), "a tampered core passed verification");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn real_delay_test_reports_working_and_dead_servers() {
    let Some(bin) = xray() else { return };
    let (_server, good) = local_vless_server(&bin).await;
    let dead = dead_profile();
    let probe = format!("http://localhost:{}/", probe_server().await);
    // An obfuscation Xray has no mask for is still reported as not supported.
    let hy2 = parse_link("hy2://pass@203.0.113.16:8443?sni=hy.example.com&obfs=unknown-mask&obfs-password=x#hy2").unwrap();
    let opts = TestOptions { probe_url: probe, timeout: Duration::from_secs(4), ..Default::default() };
    let mut seen = 0;
    let results = tester::real_delay_all(&bin, &[good.clone(), dead.clone(), hy2.clone()], &opts, &CancellationToken::new(), |_| seen += 1).await.unwrap();
    assert_eq!(seen, 3);
    let get = |id: &str| results.iter().find(|r| r.id == id).unwrap().outcome.clone();
    assert!(matches!(get(&good.id), Outcome::Ok { .. }), "{:?}", get(&good.id));
    assert!(matches!(get(&dead.id), Outcome::Failed { .. }), "{:?}", get(&dead.id));
    assert!(matches!(get(&hy2.id), Outcome::Unsupported { .. }));
}

#[tokio::test]
async fn an_eager_test_gives_silent_servers_one_time_limit_together() {
    let Some(bin) = xray() else { return };
    let (_server, good) = local_vless_server(&bin).await;
    // Takes connections and never says a word.
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let mute: Vec<_> = (0..12).map(|i| parse_link(&format!("vless://b831381d-6324-4d53-ad4f-8cda48b30811@127.0.0.1:{port}?type=tcp&security=tls&sni=a{i}.example.com#{i}")).unwrap()).collect();
    let list: Vec<_> = mute.iter().cloned().chain([good.clone()]).collect();
    // A few at a time: the last server is reached only if the silent ones give up their places.
    let opts = TestOptions { concurrency: 4, probe_url: format!("http://localhost:{}/", probe_server().await), eager: true, ..Default::default() };
    let start = std::time::Instant::now();
    let results = tester::real_delay_all(&bin, &list, &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    assert!(start.elapsed() < Duration::from_secs(16), "{:?}", start.elapsed());
    assert_eq!(results.len(), 13);
    for r in &results {
        assert_eq!(matches!(r.outcome, Outcome::Ok { .. }), r.id == good.id, "{r:?}");
    }
}

#[tokio::test]
async fn a_server_xray_refuses_does_not_stop_the_rest_of_the_test() {
    let Some(bin) = xray() else { return };
    let (_server, good) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    // Xray refuses plain VLESS to a public address.
    let refused = parse_link(&format!("vless://{UUID}@203.0.113.20:80?security=none&type=tcp#plain")).unwrap();
    let opts = TestOptions { probe_url: probe, timeout: Duration::from_secs(4), ..Default::default() };
    let mut seen = 0;
    let results = tester::real_delay_all(&bin, &[refused.clone(), good.clone()], &opts, &CancellationToken::new(), |_| seen += 1).await.unwrap();
    assert_eq!(seen, 2);
    let get = |id: &str| results.iter().find(|r| r.id == id).unwrap().outcome.clone();
    assert!(matches!(get(&good.id), Outcome::Ok { .. }), "{:?}", get(&good.id));
    match get(&refused.id) {
        Outcome::Failed { reason } => assert!(reason.contains("prohibited"), "{reason}"),
        o => panic!("{o:?}"),
    }
}

#[tokio::test]
async fn configs_that_go_around_another_vpn_are_valid_xray() {
    let Some(bin) = xray() else { return };
    let p = parse_link(&format!("vless://{UUID}@203.0.113.30:443?security=reality&sni=example.com&pbk={PBK}&sid=ab&type=tcp#r")).unwrap();
    let plan = vpn_core::xray::config::test_config_via(std::slice::from_ref(&p), &[20500], &Credentials::random(), Some("Wi-Fi"), &Default::default());
    assert_eq!(plan.config["outbounds"][0]["streamSettings"]["sockopt"]["interface"], "Wi-Fi");
    config_check(&bin, &plan.config).await.expect("Xray rejected the test config with an interface");
    let local = LocalInbound { socks_port: 20501, http_port: 20502, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let tuning = vpn_core::xray::config::Tuning { interface: Some("Wi-Fi".into()), ..Default::default() };
    let cfg = vpn_core::xray::config::connect_config_tuned(&p, &local, &vpn_core::routing::Routing::default(), &tuning).unwrap();
    assert_eq!(cfg["outbounds"][0]["streamSettings"]["sockopt"]["interface"], "Wi-Fi");
    config_check(&bin, &cfg).await.expect("Xray rejected the connect config with an interface");
}

#[tokio::test]
async fn hysteria2_links_make_valid_xray_configs() {
    let Some(bin) = xray() else { return };
    for link in ["hy2://secret@203.0.113.50:443?sni=hy.example.com&insecure=1#plain", "hysteria2://secret@203.0.113.51:8443?sni=hy.example.com&obfs=salamander&obfs-password=mask#obfs"] {
        let p = parse_link(link).unwrap();
        let local = LocalInbound { socks_port: 20510, http_port: 20511, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
        let cfg = connect_config(&p, &local).unwrap();
        assert_eq!(cfg["outbounds"][0]["protocol"], "hysteria");
        assert_eq!(cfg["outbounds"][0]["streamSettings"]["network"], "hysteria");
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
    }
}

#[tokio::test]
async fn rules_change_on_a_live_connection_without_a_restart() {
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &profile, &probe, None).await.unwrap();
    let pid = *session.supervisor.pid.borrow();
    let block = vpn_core::routing::Routing {
        rules: vec![vpn_core::routing::Rule { id: "r".into(), matcher: "domain:localhost".into(), action: vpn_core::routing::Action::Block, enabled: true, preset: None }],
        ..Default::default()
    };
    let t = std::time::Instant::now();
    session.set_routing(&block).await.unwrap();
    eprintln!("rules applied in {} ms", t.elapsed().as_millis());
    assert!(connect::verify_through(&session.socks_url(), &probe, Duration::from_secs(3)).await.is_err(), "the block rule didn't apply");
    session.set_routing(&vpn_core::routing::Routing::default()).await.unwrap();
    connect::verify_through(&session.socks_url(), &probe, Duration::from_secs(3)).await.unwrap();
    assert_eq!(*session.supervisor.pid.borrow(), pid, "the core restarted");
    // A restart after a crash keeps the latest rules.
    assert_eq!(session.supervisor.rules().len(), 1);
    session.stop().await;
}

#[tokio::test]
async fn the_config_in_front_of_openvpn_passes_xray_validation() {
    use vpn_core::xray::config::{Ctl, TunOptions, tun_config};
    let Some(bin) = xray() else { return };
    let p = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", None).unwrap().profile;
    let local = LocalInbound::loopback(10900, 10901, Credentials::random());
    let opts =
        TunOptions { proxy_interface: Some("TunRay OpenVPN".into()), outbound_interface: Some("Wi-Fi".into()), ctl: Some(Ctl { port: 10902, creds: Credentials::random() }), ..Default::default() };
    let cfg = tun_config(&p, &local, &opts).unwrap();
    assert_eq!(cfg["outbounds"][0]["protocol"], "freedom");
    assert_eq!(cfg["outbounds"][0]["streamSettings"]["sockopt"]["interface"], "TunRay OpenVPN");
    assert_eq!(cfg["dns"]["queryStrategy"], "UseIPv4");
    assert_eq!(cfg["outbounds"][0]["settings"]["domainStrategy"], "UseIPv4");
    let addrs: Vec<&str> = cfg["dns"]["servers"].as_array().unwrap().iter().map(|s| s["address"].as_str().unwrap()).collect();
    assert_eq!(addrs, vpn_core::xray::config::FRONTED_DNS);
    assert!(cfg["api"]["listen"].is_null(), "the API never listens by itself");
    assert_eq!(cfg["routing"]["rules"][0], vpn_core::xray::config::ctl_rule());
    config_check(&bin, &cfg).await.unwrap();
}

/// VPN mode with a server given by name. Windows can never look up `srv.invalid`, so each connection only works when
/// Xray dials the address pinned before the adapter came up. The TUN inbound is left out: it needs administrator
/// rights, and the dial to the server doesn't depend on it.
#[tokio::test]
async fn vpn_mode_dials_a_named_server_by_its_pinned_address() {
    use vpn_core::xray::config::{TunOptions, tun_config};
    let Some(bin) = xray() else { return };
    let port = free_ports(1).unwrap()[0];
    let allow = json!([{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]);
    let servers = [
        (
            json!({ "listen": "127.0.0.1", "port": port, "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" } }),
            format!("vless://{UUID}@srv.invalid:{port}?type=tcp&security=none&encryption=none#v"),
        ),
        (json!({ "listen": "127.0.0.1", "port": port, "protocol": "shadowsocks", "settings": { "method": "aes-128-gcm", "password": "pinned-test" } }), {
            use base64::Engine;
            format!("ss://{}@srv.invalid:{port}#s", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("aes-128-gcm:pinned-test"))
        }),
        (json!({ "listen": "127.0.0.1", "port": port, "protocol": "vmess", "settings": { "clients": [{ "id": UUID }] } }), {
            use base64::Engine;
            let v = json!({ "v": "2", "ps": "m", "add": "srv.invalid", "port": port.to_string(), "id": UUID, "aid": "0", "net": "tcp", "type": "none", "tls": "" });
            format!("vmess://{}", base64::engine::general_purpose::STANDARD.encode(v.to_string()))
        }),
    ];
    let probe = format!("http://127.0.0.1:{}/", probe_server().await);
    for (inbound, link) in servers {
        let server = spawn(&bin, &json!({ "log": { "loglevel": "error" }, "inbounds": [inbound], "outbounds": allow })).await.unwrap();
        wait_port(port, Duration::from_secs(8)).await.unwrap();
        let p = parse_link(&link).unwrap();
        let ports = free_ports(2).unwrap();
        let local = LocalInbound::loopback(ports[0], ports[1], Credentials::random());
        for (ips, works) in [(vec![], false), (vec!["127.0.0.1".parse().unwrap(), "::1".parse().unwrap()], true)] {
            let mut cfg = tun_config(&p, &local, &TunOptions { server_ips: ips, ..Default::default() }).unwrap();
            config_check(&bin, &cfg).await.unwrap();
            cfg["inbounds"].as_array_mut().unwrap().retain(|i| i["tag"] != "in-tun");
            cfg["routing"]["rules"] = json!([]);
            let s = Supervisor::start(bin.clone(), cfg, SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await.unwrap();
            let url = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
            let r = connect::verify_through(&url, &probe, Duration::from_secs(4)).await;
            s.stop().await;
            assert_eq!(r.is_ok(), works, "{link} with pinned addresses {works}: {r:?}");
        }
        drop(server);
    }
}

#[tokio::test]
async fn pinned_wireguard_and_hysteria2_configs_pass_xray_validation() {
    use vpn_core::xray::config::{TunOptions, tun_config};
    let Some(bin) = xray() else { return };
    let local = LocalInbound::loopback(10910, 10911, Credentials::random());
    let pins = TunOptions { server_ips: vec!["203.0.113.9".parse().unwrap()], ..Default::default() };
    for link in [
        "wireguard://YNQCDwSh2T%2BhsZZShJ%2BuWb6Ytd9Ywl6LTcG4ULpQMlE%3D@wg.example.net:51820?publickey=bmXOC%2BF1FxEMF9dyiK2H5%2F1SUtzH0JuVo51h2wPfgyo%3D&address=10.0.0.2%2F32#wg",
        "hysteria2://secret@hy.example.net:8443?sni=hy.example.net#hy",
    ] {
        let p = parse_link(link).unwrap();
        let cfg = tun_config(&p, &local, &pins).unwrap();
        assert_eq!(cfg["dns"]["hosts"][p.address.as_str()], json!(["203.0.113.9"]), "{link}");
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{link}: {e:#}"));
    }
}

/// A local download server: every request gets `size` bytes in 64 KB pieces, `gap` apart.
async fn download_server(size: u64, gap: Duration) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://127.0.0.1:{}/down?bytes={{bytes}}", l.local_addr().unwrap().port());
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf).await;
                if s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n").as_bytes()).await.is_err() {
                    return;
                }
                let piece = vec![1u8; 64 * 1024];
                let mut left = size;
                while left > 0 {
                    let n = left.min(piece.len() as u64) as usize;
                    if s.write_all(&piece[..n]).await.is_err() {
                        return;
                    }
                    left -= n as u64;
                    if !gap.is_zero() {
                        tokio::time::sleep(gap).await;
                    }
                }
            });
        }
    });
    url
}

#[tokio::test]
async fn speed_test_measures_each_server_once_in_order() {
    let Some(bin) = xray() else { return };
    let (_a, first) = local_vless_server(&bin).await;
    let (_b, second) = local_vless_server(&bin).await;
    let dead = dead_profile();
    let url = download_server(50_000_000, Duration::ZERO).await;
    let opts = tester::SpeedOptions { url, max_bytes: 2_000_000, max_time: Duration::from_secs(10), ..Default::default() };
    let mut seen = Vec::new();
    let results = tester::speed_all(&bin, &[first.clone(), dead.clone(), second.clone()], &opts, &CancellationToken::new(), |r| seen.push(r.id.clone())).await.unwrap();
    assert_eq!(seen, vec![first.id.clone(), dead.id.clone(), second.id.clone()]);
    assert_eq!(results.len(), 3);
    for r in [&results[0], &results[2]] {
        match r.outcome {
            tester::SpeedOutcome::Ok { bytes, bytes_per_sec, .. } => {
                assert!((2_000_000..3_000_000).contains(&bytes), "{bytes}");
                assert!(bytes_per_sec > 0);
            }
            ref o => panic!("{o:?}"),
        }
    }
    assert!(matches!(results[1].outcome, tester::SpeedOutcome::Failed { .. }), "{:?}", results[1].outcome);
}

#[tokio::test]
async fn cancel_stops_a_speed_test() {
    let Some(bin) = xray() else { return };
    let (_a, first) = local_vless_server(&bin).await;
    let (_b, second) = local_vless_server(&bin).await;
    // About 640 KB a second, so 10 MB would take far longer than the test waits.
    let url = download_server(10_000_000, Duration::from_millis(100)).await;
    let opts = tester::SpeedOptions { url, max_bytes: 10_000_000, max_time: Duration::from_secs(30), ..Default::default() };
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        stop.cancel();
    });
    let started = std::time::Instant::now();
    let results = tester::speed_all(&bin, &[first, second], &opts, &cancel, |_| {}).await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    assert!(results.iter().all(|r| r.outcome == tester::SpeedOutcome::Cancelled), "{results:?}");
}

/// A self-signed certificate from Xray itself, as the inline lines its config takes, and the certificate's SHA-256.
fn self_signed(bin: &std::path::Path) -> (serde_json::Value, String) {
    use base64::Engine;
    let out = std::process::Command::new(bin).args(["tls", "cert", "--domain=tunray.test", "--expire=48h"]).output().unwrap();
    let cert: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let body: String = cert["certificate"].as_array().unwrap().iter().filter_map(|l| l.as_str()).filter(|l| !l.starts_with("-----")).collect();
    let der = base64::engine::general_purpose::STANDARD.decode(body).unwrap();
    (json!({ "certificate": cert["certificate"], "key": cert["key"] }), hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&der)))
}

async fn local_tls_server(bin: &std::path::Path, cert: &serde_json::Value) -> (tokio::process::Child, Profile) {
    let port = free_ports(1).unwrap()[0];
    let cfg = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" },
                       "streamSettings": { "network": "raw", "security": "tls", "tlsSettings": { "certificates": [cert] } } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let child = spawn(bin, &cfg).await.unwrap();
    wait_port(port, Duration::from_secs(8)).await.unwrap();
    let profile = parse_link(&format!("vless://{UUID}@127.0.0.1:{port}?type=tcp&security=tls&sni=tunray.test&allowInsecure=1&encryption=none#self-signed")).unwrap();
    (child, profile)
}

#[tokio::test]
async fn a_self_signed_server_works_once_its_certificate_is_pinned() {
    let Some(bin) = xray() else { return };
    let (cert, want) = self_signed(&bin);
    let (_server, mut p) = local_tls_server(&bin, &cert).await;
    assert!(vpn_core::certpin::can_pin(&p));
    let probe = format!("http://localhost:{}/", probe_server().await);
    let opts = TestOptions { probe_url: probe, timeout: Duration::from_secs(4), ..Default::default() };
    let r = tester::real_delay_all(&bin, std::slice::from_ref(&p), &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    assert!(matches!(r[0].outcome, Outcome::Failed { .. }), "an unpinned self-signed server passed: {:?}", r[0].outcome);
    let got = vpn_core::certpin::fetch_sha256(&p, Duration::from_secs(5)).await.unwrap();
    assert_eq!(got, want);
    p.extra.insert("pcs".into(), got);
    assert!(!vpn_core::certpin::can_pin(&p));
    let r = tester::real_delay_all(&bin, std::slice::from_ref(&p), &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    assert!(matches!(r[0].outcome, Outcome::Ok { .. }), "{:?}", r[0].outcome);
    // The same server with its TLS hello split into small pieces: Xray's fragment mask on the real connection.
    let split =
        vpn_core::antifilter::Shaping { fragment: Some(vpn_core::antifilter::Fragment { packets: "tlshello".into(), length: (5, 20), delay: (1, 2) }), fingerprint: "chrome".into(), ff: false };
    let opts = TestOptions { shaping: split, ..opts };
    let r = tester::real_delay_all(&bin, std::slice::from_ref(&p), &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    assert!(matches!(r[0].outcome, Outcome::Ok { .. }), "the fragmented hello didn't get through: {:?}", r[0].outcome);
    // F&F on the same real connection: Go's own TLS with its cipher list, and its second split. Its first split opens
    // with an empty TLS record, which Cloudflare takes but a Go TLS server like this one refuses, so that one is
    // checked by Xray's config test below instead.
    let mut ff = vpn_core::antifilter::with_shaping(&p, &vpn_core::antifilter::Shaping { ff: true, ..Default::default() });
    let second = serde_json::json!({ "tcp": [vpn_core::antifilter::ff_masks()[1].clone()] }).to_string();
    ff.extra.insert("fm".into(), second);
    let opts = TestOptions { shaping: Default::default(), ..opts };
    let r = tester::real_delay_all(&bin, std::slice::from_ref(&ff), &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    assert!(matches!(r[0].outcome, Outcome::Ok { .. }), "F&F didn't get through: {:?}", r[0].outcome);
}

#[tokio::test]
async fn fragment_and_port_hopping_configs_pass_xray_validation() {
    let Some(bin) = xray() else { return };
    let tuning = vpn_core::xray::config::Tuning { shaping: vpn_core::antifilter::Shaping { fragment: Some(Default::default()), fingerprint: "chrome".into(), ff: false }, ..Default::default() };
    let links = [
        format!("vless://{UUID}@203.0.113.60:443?type=tcp&security=reality&pbk={PBK}&sid=ab12&sni=www.example.com&flow=xtls-rprx-vision#reality"),
        format!("vless://{UUID}@203.0.113.61:443?type=ws&path=%2Fw&security=tls&sni=a.example.com#ws"),
        format!("vless://{UUID}@203.0.113.62:443?type=xhttp&path=%2Fx&security=tls&sni=a.example.com#xhttp"),
        "hy2://pw@203.0.113.63:443,20000-30000?sni=hy.example.com&hop-interval=10-20#hop".to_string(),
        "hy2://pw@203.0.113.64:20000-20100?sni=hy.example.com&obfs=salamander&obfs-password=m#hop-obfs".to_string(),
    ];
    for l in links {
        let p = parse_link(&l).unwrap();
        let local = LocalInbound { socks_port: 20520, http_port: 20521, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
        let cfg = vpn_core::xray::config::connect_config_tuned(&p, &local, &vpn_core::routing::Routing::default(), &tuning).unwrap();
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
        let tun = vpn_core::xray::config::TunOptions { fragment: Some(Default::default()), ..Default::default() };
        let cfg = vpn_core::xray::config::tun_config(&p, &local, &tun).unwrap();
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("VPN mode {}: {e:#}", p.name));
    }
}

#[tokio::test]
async fn ff_and_pattn_link_fields_pass_xray_validation() {
    let Some(bin) = xray() else { return };
    let ff = vpn_core::antifilter::Shaping { ff: true, fragment: Some(Default::default()), fingerprint: "chrome".into() };
    let tuning = vpn_core::xray::config::Tuning { shaping: ff.clone(), ..Default::default() };
    let fm = "%7B%22tcp%22%3A%5B%7B%22type%22%3A%22fragment%22%2C%22settings%22%3A%7B%22packets%22%3A%22tlshello%22%2C%22lengths%22%3A%5B%226%22%2C%2232%22%2C%221%22%5D%2C%22delays%22%3A%5B%220%22%5D%7D%7D%5D%7D";
    let cs = "TLS_AES_128_GCM_SHA256%3ATLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
    let links = [
        format!("vless://{UUID}@203.0.113.70:443?type=ws&path=%2Fw&security=tls&sni=a.example.com&alpn=http%2F1.1#ws"),
        format!("vless://{UUID}@203.0.113.71:443?type=xhttp&path=%2Fx&security=tls&sni=a.example.com&alpn=h2%2Chttp%2F1.1#xhttp"),
        format!("trojan://pw@203.0.113.72:443?type=ws&path=%2F&security=tls&sni=a.example.com&fp=unsafe&cs={cs}&fm={fm}&cp=X25519#pattn"),
        format!("vless://{UUID}@203.0.113.73:443?type=tcp&security=reality&pbk={PBK}&sid=ab12&sni=www.example.com&fp=unsafe#reality"),
    ];
    for l in links {
        let p = parse_link(&l).unwrap();
        let local = LocalInbound { socks_port: 20530, http_port: 20531, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
        let cfg = vpn_core::xray::config::connect_config_tuned(&p, &local, &vpn_core::routing::Routing::default(), &tuning).unwrap();
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
        let wire = vpn_core::antifilter::with_shaping(&p, &ff);
        let tun = vpn_core::xray::config::TunOptions { fragment: Some(Default::default()), ..Default::default() };
        let cfg = vpn_core::xray::config::tun_config(&wire, &local, &tun).unwrap();
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("VPN mode {}: {e:#}", p.name));
    }
}

/// Stands in for the port forwarding a Hysteria2 server uses for port hopping: every port of `ports` leads to the one
/// server port, as a firewall rule would. Each client socket and port pair gets its own way to the server, so a hop
/// reaches the server as a new path of the same connection.
async fn hop_forwarder(ports: Vec<std::net::UdpSocket>, server: u16, used: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<u16>>>) {
    use std::sync::Arc;
    for front in ports {
        front.set_nonblocking(true).unwrap();
        let port = front.local_addr().unwrap().port();
        let front = Arc::new(tokio::net::UdpSocket::from_std(front).unwrap());
        let used = used.clone();
        tokio::spawn(async move {
            let mut ways: std::collections::HashMap<std::net::SocketAddr, Arc<tokio::net::UdpSocket>> = Default::default();
            let mut buf = vec![0u8; 65536];
            loop {
                let Ok((n, from)) = front.recv_from(&mut buf).await else { return };
                used.lock().unwrap().insert(port);
                let way = match ways.get(&from) {
                    Some(w) => w.clone(),
                    None => {
                        let w = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
                        w.connect(("127.0.0.1", server)).await.unwrap();
                        let (back, w2) = (front.clone(), w.clone());
                        tokio::spawn(async move {
                            let mut b = vec![0u8; 65536];
                            while let Ok(n) = w2.recv(&mut b).await {
                                let _ = back.send_to(&b[..n], from).await;
                            }
                        });
                        ways.insert(from, w.clone());
                        w
                    }
                };
                let _ = way.send(&buf[..n]).await;
            }
        });
    }
}

#[tokio::test]
async fn hysteria2_hops_between_ports_and_keeps_working() {
    let Some(bin) = xray() else { return };
    let (cert, sha) = self_signed(&bin);
    let server_port = free_ports(1).unwrap()[0];
    let server = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": server_port, "protocol": "hysteria", "settings": { "version": 2, "clients": [{ "auth": "pw" }] },
                       "streamSettings": { "network": "hysteria", "hysteriaSettings": { "version": 2 }, "security": "tls", "tlsSettings": { "alpn": ["h3"], "certificates": [cert] },
                                       "finalmask": { "udp": [{ "type": "salamander", "settings": { "password": "mask1234" } }] } } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let _server = spawn(&bin, &server).await.unwrap();
    // Four ports in front of it. Only these are in the link, so every answer went through a hopped port.
    // All open at once, so no port comes up twice.
    let sockets: Vec<_> = (0..4).map(|_| std::net::UdpSocket::bind("127.0.0.1:0").unwrap()).collect();
    let fronts: Vec<u16> = sockets.iter().map(|s| s.local_addr().unwrap().port()).collect();
    let used = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
    hop_forwarder(sockets, server_port, used.clone()).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let list = fronts.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let p = parse_link(&format!("hy2://pw@127.0.0.1:{list}?sni=tunray.test&pcs={sha}&obfs=salamander&obfs-password=mask1234&hop-interval=5#hop")).unwrap();
    assert_eq!(p.port, fronts[0]);
    let probe = format!("http://localhost:{}/", probe_server().await);
    let creds = Credentials::random();
    let port = free_ports(1).unwrap()[0];
    let plan = test_config(std::slice::from_ref(&p), &[port], &creds);
    assert_eq!(plan.config["outbounds"][0]["streamSettings"]["finalmask"]["udp"][1]["type"], "udphop");
    let mut client = spawn(&bin, &plan.config).await.unwrap();
    wait_port(port, Duration::from_secs(8)).await.unwrap();
    let proxy = reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)).unwrap();
    let http = reqwest::Client::builder().proxy(proxy).timeout(Duration::from_secs(4)).build().unwrap();
    // The server may still be starting while the other tests load the PC, so the first answer gets a few tries.
    let answers = async |tries: u32| {
        for _ in 0..tries {
            if matches!(tester::measure_delay(&http, &probe).await, Ok(Ok(_))) {
                return true;
            }
        }
        false
    };
    assert!(answers(4).await, "no answer before the first hop");
    // Every 5 s the connection moves to a new socket and a random port of the list. Wait until it has used a second
    // port, which takes one hop three times in four.
    let deadline = std::time::Instant::now() + Duration::from_secs(40);
    while used.lock().unwrap().len() < 2 && std::time::Instant::now() < deadline {
        let _ = tester::measure_delay(&http, &probe).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert!(used.lock().unwrap().len() >= 2, "the client never hopped to another port");
    assert!(answers(2).await, "no answer after a hop");
    let _ = client.kill().await;
}

async fn local_proxy_server(bin: &std::path::Path, protocol: &str) -> (tokio::process::Child, u16) {
    let port = free_ports(1).unwrap()[0];
    let settings = if protocol == "socks" {
        json!({ "auth": "password", "accounts": [{ "user": "alice", "pass": "s3cret" }], "udp": true })
    } else {
        json!({ "accounts": [{ "user": "alice", "pass": "s3cret" }] })
    };
    let cfg = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": protocol, "settings": settings }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let child = spawn(bin, &cfg).await.unwrap();
    wait_port(port, Duration::from_secs(8)).await.unwrap();
    (child, port)
}

#[tokio::test]
async fn socks_and_http_servers_pass_a_real_delay_test() {
    let Some(bin) = xray() else { return };
    let (_socks, sp) = local_proxy_server(&bin, "socks").await;
    let (_http, hp) = local_proxy_server(&bin, "http").await;
    let socks = parse_link(&format!("socks://YWxpY2U6czNjcmV0@127.0.0.1:{sp}#local-socks")).unwrap();
    let wrong = parse_link(&format!("socks5://alice:wrong@127.0.0.1:{sp}#wrong-password")).unwrap();
    let text = format!("proxies:\n  - {{name: local-http, type: http, server: 127.0.0.1, port: {hp}, username: alice, password: s3cret}}\n");
    let http = vpn_core::parse::import_text(&text).profiles.remove(0);
    let probe = format!("http://localhost:{}/", probe_server().await);
    let opts = TestOptions { probe_url: probe, timeout: Duration::from_secs(4), ..Default::default() };
    let results = tester::real_delay_all(&bin, &[socks.clone(), http.clone(), wrong.clone()], &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    let get = |id: &str| results.iter().find(|r| r.id == id).unwrap().outcome.clone();
    assert!(matches!(get(&socks.id), Outcome::Ok { .. }), "{:?}", get(&socks.id));
    assert!(matches!(get(&http.id), Outcome::Ok { .. }), "{:?}", get(&http.id));
    assert!(matches!(get(&wrong.id), Outcome::Failed { .. }), "{:?}", get(&wrong.id));
}

#[tokio::test]
async fn socks_and_http_configs_pass_xray_validation() {
    let Some(bin) = xray() else { return };
    let text = "proxies:\n  - {name: h, type: http, server: proxy.example.com, port: 443, username: u, password: p, tls: true, sni: proxy.example.com}\n  - {name: o, type: http, server: 203.0.113.70, port: 3128}\n";
    let mut servers = vpn_core::parse::import_text(text).profiles;
    servers.push(parse_link("socks://203.0.113.71:1080#open").unwrap());
    servers.push(parse_link("socks5://u:p@203.0.113.72:1080#auth").unwrap());
    assert_eq!(servers.len(), 4);
    for p in &servers {
        let local = LocalInbound { socks_port: 20520, http_port: 20521, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
        let tuning = vpn_core::xray::config::Tuning { mux: true, ..Default::default() };
        let cfg = vpn_core::xray::config::connect_config_tuned(p, &local, &vpn_core::routing::Routing::default(), &tuning).unwrap();
        assert!(cfg["outbounds"][0]["settings"].get("multiplex").is_none(), "{}: no mux for proxies", p.name);
        config_check(&bin, &cfg).await.unwrap_or_else(|e| panic!("{}: {e:#}", p.name));
    }
}

#[tokio::test]
async fn live_traffic_counts_a_download_and_its_counters_stay_on_loopback() {
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &profile, &probe, None).await.unwrap();
    let port = session.metrics_port.expect("a live connection has traffic counters");
    assert_eq!(session.supervisor.metrics_port(), Some(port), "the service finds the port the same way");
    let before = session.traffic().await.unwrap();
    // By name, so it goes through the server as a site would. The connection sends loopback addresses straight out.
    let url = download_server(2_000_000, Duration::ZERO).await.replace("{bytes}", "2000000").replace("127.0.0.1", "localhost");
    let http = reqwest::Client::builder().proxy(reqwest::Proxy::all(session.socks_url()).unwrap()).timeout(Duration::from_secs(10)).build().unwrap();
    let body = http.get(&url).send().await.unwrap().bytes().await.unwrap();
    assert_eq!(body.len(), 2_000_000);
    let after = session.traffic().await.unwrap();
    assert!(after.down - before.down >= 2_000_000, "downlink grew by {} bytes", after.down - before.down);
    assert!(after.up > before.up);
    // Reachable on loopback, and not on this PC's own network address. The UDP socket only picks a route, it sends nothing.
    let udp = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
    if udp.connect("192.0.2.1:9").is_ok()
        && let Ok(addr) = udp.local_addr()
        && !addr.ip().is_loopback()
        && !addr.ip().is_unspecified()
    {
        let outside = tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect((addr.ip(), port))).await;
        assert!(!matches!(outside, Ok(Ok(_))), "the counters answered on {}", addr.ip());
    }
    session.stop().await;
}

/// A running core moves to another server while a download runs through it, and then to other local ports. Since 26.12.22
/// Xray closes the connections of a port that goes away, so a download only survives the first.
#[tokio::test]
async fn a_running_core_changes_server_without_dropping_a_download() {
    use vpn_core::xray::config::Tuning;
    let Some(bin) = xray() else { return };
    let (_first, a) = local_vless_server(&bin).await;
    let (mut second, b) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &a, &probe, None).await.unwrap();
    let pid = *session.supervisor.pid.borrow();
    let core = session.handle();

    let url = download_server(200_000, Duration::from_secs(2)).await.replace("{bytes}", "200000").replace("127.0.0.1", "localhost");
    let http = reqwest::Client::builder().proxy(reqwest::Proxy::all(session.socks_url()).unwrap()).timeout(Duration::from_secs(20)).build().unwrap();
    let download = tokio::spawn(async move { http.get(&url).send().await?.bytes().await.map(|b| b.len()) });
    tokio::time::sleep(Duration::from_millis(400)).await;
    connect::swap(&core, &a, &b, &session.local, &Tuning::default()).await.unwrap();
    assert_eq!(download.await.unwrap().unwrap(), 200_000, "the download broke");

    let free = vpn_core::xray::process::free_ports(3).unwrap();
    let local = LocalInbound { system_port: Some(free[2]), ..LocalInbound::loopback(free[0], free[1], Credentials::random()) };
    let t = std::time::Instant::now();
    connect::swap(&core, &b, &b, &local, &Tuning::default()).await.unwrap();
    eprintln!("server and ports changed in {} ms", t.elapsed().as_millis());
    let via = |l: &LocalInbound| format!("socks5h://{}:{}@127.0.0.1:{}", l.creds.user, l.creds.pass, l.socks_port);
    connect::verify_through(&via(&local), &probe, Duration::from_secs(3)).await.unwrap();
    connect::verify_through(&format!("http://127.0.0.1:{}", free[2]), &probe, Duration::from_secs(3)).await.unwrap();
    assert!(connect::verify_through(&session.socks_url(), &probe, Duration::from_secs(2)).await.is_err(), "the old port is still open");
    assert_eq!(*session.supervisor.pid.borrow(), pid, "the core restarted");

    // Rules still apply to the server the core moved to.
    let block = vpn_core::routing::Routing {
        rules: vec![vpn_core::routing::Rule { id: "r".into(), matcher: "domain:localhost".into(), action: vpn_core::routing::Action::Block, enabled: true, preset: None }],
        ..Default::default()
    };
    core.set_rules(vpn_core::xray::config::proxy_rules(&block)).await.unwrap();
    assert!(connect::verify_through(&via(&local), &probe, Duration::from_secs(3)).await.is_err(), "the block rule didn't apply");
    core.set_rules(vpn_core::xray::config::proxy_rules(&Default::default())).await.unwrap();
    connect::verify_through(&via(&local), &probe, Duration::from_secs(3)).await.unwrap();

    // A server that's only being tried carries nothing but what comes in through the one port.
    let staged = core.stage(vpn_core::xray::config::proxy_outbound(&a, &Tuning::default()).unwrap()).await.unwrap();
    core.try_staged(&staged, "in-http").await.unwrap();
    let _ = second.kill().await;
    connect::verify_through(&format!("http://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.http_port), &probe, Duration::from_secs(3)).await.unwrap();
    assert!(connect::verify_through(&via(&local), &probe, Duration::from_secs(2)).await.is_err(), "the live server is gone, so nothing else can answer");
    core.go_live(staged).await.unwrap();
    connect::verify_through(&via(&local), &probe, Duration::from_secs(3)).await.unwrap();

    // What a restart after a crash would run.
    let cfg = core.config();
    assert_eq!(cfg["outbounds"][0], vpn_core::xray::config::proxy_outbound(&a, &Tuning::default()).unwrap());
    assert!(cfg["inbounds"].as_array().unwrap().iter().any(|i| i["port"] == free[0]));
    session.stop().await;
}

/// The server a core moved away from stays while a download still runs through it, and goes once it's quiet.
#[tokio::test]
async fn an_old_server_goes_once_nothing_runs_through_it() {
    use vpn_core::xray::config::Tuning;
    let Some(bin) = xray() else { return };
    let (_first, a) = local_vless_server(&bin).await;
    let (_second, b) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &a, &probe, None).await.unwrap();
    let core = session.handle();
    // A piece every ten seconds, so it is quiet in between.
    let url = download_server(200_000, Duration::from_secs(10)).await.replace("{bytes}", "200000").replace("127.0.0.1", "localhost");
    let http = reqwest::Client::builder().proxy(reqwest::Proxy::all(session.socks_url()).unwrap()).timeout(Duration::from_secs(20)).build().unwrap();
    let download = tokio::spawn(async move { http.get(&url).send().await?.bytes().await.map(|b| b.len()) });
    tokio::time::sleep(Duration::from_millis(400)).await;
    connect::swap(&core, &a, &b, &session.local, &Tuning::default()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!download.is_finished(), "the old server went at once");
    core.retire("proxy", Duration::from_millis(100)).await;
    assert!(tokio::time::timeout(Duration::from_secs(3), download).await.expect("the old server is still there").unwrap().is_err());
    connect::verify_through(&session.socks_url(), &probe, Duration::from_secs(3)).await.unwrap();
    session.stop().await;
}

/// The port that leads to a core's API takes only its own password, and is no way to the internet.
#[tokio::test]
async fn the_control_port_is_no_proxy_and_needs_its_password() {
    use vpn_core::xray::config::Ctl;
    let Some(bin) = xray() else { return };
    let (_server, profile) = local_vless_server(&bin).await;
    let probe = format!("http://localhost:{}/", probe_server().await);
    let session = connect::open(&bin, &profile, &probe, None).await.unwrap();
    let ctl = Ctl::of(&session.handle().config()).unwrap();
    let url = |c: &Credentials| format!("http://{}:{}@127.0.0.1:{}", c.user, c.pass, ctl.port);
    assert!(connect::verify_through(&url(&ctl.creds), &probe, Duration::from_secs(2)).await.is_err(), "it works as a proxy");
    let wrong = Ctl { port: ctl.port, creds: Credentials::random() };
    assert!(vpn_core::xray::api::set_rules(&bin, &wrong, &[]).await.is_err(), "a wrong password got in");
    // Not through the apps' own port either.
    let http = reqwest::Client::builder().proxy(reqwest::Proxy::all(session.socks_url()).unwrap()).timeout(Duration::from_secs(2)).build().unwrap();
    assert!(http.get("http://192.0.2.54:1/").send().await.is_err());
    session.set_routing(&Default::default()).await.unwrap();
    session.stop().await;
}

#[tokio::test]
async fn mkcp_servers_carry_traffic_with_their_seed_and_header() {
    let Some(bin) = xray() else { return };
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let cfg = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" },
                       "streamSettings": { "network": "kcp", "finalmask": { "udp": [{ "type": "mkcp-legacy", "settings": { "value": "s33d" } }, { "type": "mkcp-legacy", "settings": { "header": "srtp" } }] } } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let _server = spawn(&bin, &cfg).await.unwrap();
    tokio::time::sleep(Duration::from_millis(800)).await;
    let link = |q: &str, name: &str| parse_link(&format!("vless://{UUID}@127.0.0.1:{port}?type=kcp&security=none{q}#{name}")).unwrap();
    let (right, wrong) = (link("&seed=s33d&headerType=srtp", "right"), link("&seed=other&headerType=srtp", "wrong"));
    let opts = TestOptions { probe_url: format!("http://localhost:{}/", probe_server().await), timeout: Duration::from_secs(5), ..Default::default() };
    let r = tester::real_delay_all(&bin, &[right.clone(), wrong.clone()], &opts, &CancellationToken::new(), |_| {}).await.unwrap();
    let get = |id: &str| r.iter().find(|r| r.id == id).unwrap().outcome.clone();
    assert!(matches!(get(&right.id), Outcome::Ok { .. }), "{:?}", get(&right.id));
    assert!(!matches!(get(&wrong.id), Outcome::Ok { .. }), "the seed must matter: {:?}", get(&wrong.id));
}

/// A tunnel through name lookups, both ends on this computer: the "resolver" is the server itself.
#[tokio::test]
async fn a_server_over_dns_carries_a_request() {
    let Some(bin) = xray() else { return };
    let at = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let domains = json!([{ "names": ["t.example"], "types": [16], "edns0": 1232 }]);
    let cfg = json!({
        "log": { "loglevel": "warning" },
        "inbounds": [{ "listen": "127.0.0.1", "port": at.port(), "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" },
            "streamSettings": { "network": "kcp", "security": "none", "finalmask": { "udp": [{ "type": "xdns", "settings": { "domains": domains } }] } } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8", "::1/128"] }] } }]
    });
    let _server = spawn(&bin, &cfg).await.unwrap();
    let mut p = parse_link(&format!("vless://{UUID}@127.0.0.1:{}?type=kcp#dns", at.port())).unwrap();
    // A second resolver that never answers, as on a filtered network.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let addrs = json!([silent.local_addr().unwrap().to_string(), at.to_string()]);
    p.extra.insert("fm".into(), json!({ "udp": [{ "type": "xdns", "settings": { "domains": domains, "resolvers": [{ "addrs": addrs }] } }] }).to_string());
    assert!(vpn_core::dns_route::server::is(&p));
    let t = std::time::Instant::now();
    let session = connect::open(&bin, &p, &format!("http://localhost:{}/", probe_server().await), None).await.unwrap();
    println!("connected over DNS in {} ms, first answer after {} ms", t.elapsed().as_millis(), session.verified_ms);
    session.stop().await;
}
