// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
#![cfg(any(windows, target_os = "linux", target_os = "android"))]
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

    assert!(swappable(&p) && !swappable(&marked), "two outbounds can't be swapped in place");
    assert!(!vpn_core::antifilter::with_shaping(&marked, &shaping).extra.contains_key("fm"));
    let pinned = vpn_core::decoy::pin(&marked, "203.0.113.7".parse().unwrap());
    assert!(vpn_core::decoy::marked(&pinned) && pinned.address == "203.0.113.7");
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
