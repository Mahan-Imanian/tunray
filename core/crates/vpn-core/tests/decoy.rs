// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
#![cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
//! The decoy against a filter that blocks by name. Needs a Linux VM or WSL that runs `decoy_lab/up.sh` as root:
//! `DECOY_LAB=<its address> DECOY_CERT=<the printed hash> cargo test --test decoy -- --ignored --nocapture`.
//! On Linux and Android, `DECOY_XRAY` names the Xray to use, and `decoy_lab/beside.sh` runs the lab next to the test.

use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use vpn_core::antifilter::{Shaping, Step};
use vpn_core::tester::{Outcome, TestOptions, real_delay_all};

/// The relay lives as long as the runtime it starts in, and each test has its own.
fn start() {
    static RUNTIME: std::sync::LazyLock<tokio::runtime::Runtime> = std::sync::LazyLock::new(|| tokio::runtime::Runtime::new().unwrap());
    let _in = RUNTIME.enter();
    vpn_core::decoy::start();
}

fn xray() -> std::path::PathBuf {
    let store = || vpn_core::xray::core::CoreStore::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../cores")).active_binary().unwrap().1;
    std::env::var_os("DECOY_XRAY").map_or_else(store, Into::into)
}

// Only root has a relay on macOS.
#[cfg_attr(target_os = "macos", ignore = "needs root")]
#[test]
fn a_marked_server_goes_through_the_relay_with_its_hello_whole() {
    use vpn_core::xray::config::*;
    start();
    let relay = vpn_core::decoy::relay().expect("the system reports on its connections");
    let p = vpn_core::parse::parse_link("trojan://pw@cdn.example:443?sni=real.example&type=ws&host=real.example#t").unwrap();
    let marked = Step::Decoy.apply(&p);
    let check = |cfg: &serde_json::Value, tag: &str, adapter: &str| {
        let out = cfg["outbounds"].as_array().unwrap();
        let find = |tag: &str| out.iter().find(|o| o["tag"] == tag).unwrap_or_else(|| panic!("no {tag}"));
        let sockopt = &find(tag)["streamSettings"]["sockopt"];
        assert_eq!(sockopt["dialerProxy"], format!("{tag}-via"));
        assert!(sockopt.get("interface").is_none(), "the relay binds to the adapter instead");
        assert!(find(tag)["streamSettings"].get("finalmask").is_none(), "the relay needs the hello whole");
        let server = &find(&format!("{tag}-via"))["settings"]["servers"][0];
        assert_eq!((&server["port"], &server["users"][0]["user"]), (&relay.port.into(), &adapter.into()));
    };
    let shaping = Shaping { fragment: Some(Default::default()), ff: true, ..Default::default() };
    check(&test_config_via(std::slice::from_ref(&marked), &[20600], &Credentials::random(), Some("Wi-Fi"), &shaping).config, "o0", "Wi-Fi");
    let local = LocalInbound::loopback(20601, 20602, Credentials::random());
    let tuning = Tuning { shaping: shaping.clone(), ..Default::default() };
    check(&connect_config_tuned(&marked, &local, &Default::default(), &tuning).unwrap(), "proxy", "-");
    check(&tun_config(&marked, &local, &TunOptions { fragment: shaping.fragment.clone(), ..Default::default() }).unwrap(), "proxy", vpn_core::decoy::REAL_ADAPTER);

    // A WARP server set to a decoy, on its own and as an entry.
    let keys = vpn_core::warp::Keys { private_key: "a".into(), public_key: "b".into(), address: vec!["172.16.0.2/32".into()], reserved: vec![] };
    let warp = vpn_core::warp::profile(&keys, "WARP", &vpn_core::warp::Options { http2: true, decoy: true, ..Default::default() });
    let behind = vpn_core::chain::attach(&p, &warp);
    assert!(vpn_core::decoy::needed(&warp) && vpn_core::decoy::needed(&behind) && !vpn_core::decoy::needed(&p));
    for (server, tag) in [(&warp, "proxy"), (&behind, "proxy-via")] {
        check(&connect_config_tuned(server, &local, &Default::default(), &tuning).unwrap(), tag, "-");
        check(&tun_config(server, &local, &TunOptions::default()).unwrap(), tag, vpn_core::decoy::REAL_ADAPTER);
    }

    assert!(swappable(&p) && !swappable(&marked), "two outbounds can't be swapped in place");
    assert!(!vpn_core::antifilter::with_shaping(&marked, &shaping).extra.contains_key("fm"));
    assert!(Step::ladder(&warp, &Shaping::default()).is_empty(), "it has its decoy already");
    let pinned = vpn_core::decoy::pin(&marked, "203.0.113.7".parse().unwrap());
    assert!(vpn_core::decoy::marked(&pinned) && pinned.address == "203.0.113.7");
}

/// WARP's outbound against the filter. The lab isn't WARP, so nothing connects: server.py prints what the filter saw
/// and that a hello got through behind it.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn warp_sends_its_hello_behind_the_decoy() {
    let lab = std::env::var("DECOY_LAB").unwrap();
    let bin = vpn_core::xray::core::CoreStore::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../cores")).active_binary().unwrap().1;
    start();
    use base64::Engine;
    let (private, public) = vpn_core::warp::new_key().unwrap();
    let text = |k: &[u8]| base64::engine::general_purpose::STANDARD.encode(k);
    let keys = vpn_core::warp::Keys { private_key: text(&private), public_key: text(&public), address: vec!["172.16.0.2/32".into()], reserved: vec![] };
    for decoy in [false, true] {
        let o = vpn_core::warp::Options { http2: true, sni: "blocked.test".into(), decoy, address: lab.clone(), ..Default::default() };
        let mut p = vpn_core::warp::profile(&keys, "WARP", &o);
        p.port = 4443;
        println!("decoy {decoy}: {:?}", vpn_core::connect::prove(&bin, &p, "http://probe.test/generate_204", &Default::default()).await.map_err(|e| format!("{e:#}")));
    }
}

/// The short hello of WARP's sign-up against the filter. The lab answers it with VLESS, so past TLS it's no HTTP.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn a_short_hello_gets_through() {
    let lab: std::net::IpAddr = std::env::var("DECOY_LAB").unwrap().parse().unwrap();
    start();
    let relay = vpn_core::decoy::relay().unwrap();
    let to = || reqwest::Client::builder().danger_accept_invalid_certs(true).timeout(Duration::from_secs(8)).resolve("blocked.test", (lab, 4443).into());
    let get = async |c: reqwest::ClientBuilder| format!("{:?}", c.build().unwrap().get("https://blocked.test:4443/").send().await.unwrap_err());
    println!("as it is: {}", get(to().no_proxy()).await);
    let through = get(to().proxy(reqwest::Proxy::all(format!("socks5://-:{}@127.0.0.1:{}", relay.pass, relay.port)).unwrap())).await;
    println!("decoy: {through}");
    assert!(through.contains("Parse"), "it got an answer inside TLS");
}

/// A real site answers the real hello after the decoy. Needs the internet, and root on macOS. A site that got the decoy
/// too would answer that one, which the relay takes for a failure.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn a_real_site_answers_behind_the_decoy() {
    start();
    let relay = vpn_core::decoy::relay().expect("a relay");
    let proxy = reqwest::Proxy::all(format!("socks5h://-:{}@127.0.0.1:{}", relay.pass, relay.port)).unwrap();
    let c = reqwest::Client::builder().proxy(proxy).timeout(Duration::from_secs(20)).build().unwrap();
    for site in ["https://github.com/", "https://www.wikipedia.org/"] {
        let started = Instant::now();
        let got = c.get(site).send().await.map(|r| r.status());
        println!("{site}: {got:?} in {:?}", started.elapsed());
        assert!(got.is_ok(), "{site}");
    }
}

/// Asks Cloudflare for WARP keys.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn warp_gives_keys_behind_the_decoy() {
    start();
    let started = Instant::now();
    let keys = vpn_core::warp::register_decoy(false).await.map(|_| "keys");
    println!("{keys:?} in {:?}", started.elapsed());
    keys.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn a_blocked_server_answers_through_the_decoy() {
    let (lab, cert) = (std::env::var("DECOY_LAB").unwrap(), std::env::var("DECOY_CERT").unwrap());
    let bin = xray();
    let at = |port: u16| {
        let link = format!("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@{lab}:{port}?type=tcp&security=tls&sni=blocked.test&fp=chrome&pcs={cert}&encryption=none#lab");
        vpn_core::parse::parse_link(&link).unwrap()
    };
    let plain = at(4443);
    start();
    assert_eq!(Step::ladder(&plain, &Shaping::default()), [Step::Split, Step::Ff, Step::Decoy]);
    let opts = TestOptions { probe_url: "http://probe.test/generate_204".into(), timeout: Duration::from_secs(8), ..Default::default() };
    let run = |p: vpn_core::Profile| {
        let (bin, opts) = (bin.clone(), opts.clone());
        async move {
            let started = Instant::now();
            let mut got = None;
            real_delay_all(&bin, &[p], &opts, &CancellationToken::new(), |r| got = Some(r.outcome.clone())).await.unwrap();
            (got.unwrap(), started.elapsed())
        }
    };
    let (as_is, _) = run(plain.clone()).await;
    println!("as it is: {as_is:?}");
    assert!(matches!(as_is, Outcome::Failed { .. }));
    for step in [Step::Split, Step::Ff] {
        println!("{step:?}: {:?}", run(step.apply(&plain)).await);
    }
    for n in 1..=5 {
        let (decoy, took) = run(Step::Decoy.apply(&plain)).await;
        println!("decoy {n}: {decoy:?} in {took:?}");
        assert!(matches!(decoy, Outcome::Ok { .. }));
    }
    for (port, what) in [(4444, "a second hello"), (4445, "a decoy that got there")] {
        let (decoy, took) = run(Step::Decoy.apply(&at(port))).await;
        println!("{what}: {decoy:?} in {took:?}");
        assert!(matches!(decoy, Outcome::Ok { .. }), "{what}");
    }
    // With the splits on in the settings, the relay still gets the hello whole.
    let shaped = TestOptions { shaping: Shaping { fragment: Some(Default::default()), ff: true, ..Default::default() }, ..opts };
    let mut got = None;
    real_delay_all(&bin, &[Step::Decoy.apply(&plain)], &shaped, &CancellationToken::new(), |r| got = Some(r.outcome.clone())).await.unwrap();
    assert!(matches!(got, Some(Outcome::Ok { .. })), "{got:?}");
}
