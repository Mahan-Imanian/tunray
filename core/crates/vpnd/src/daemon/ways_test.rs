// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Connects through a filter on this PC that blocks a real Xray server by its TLS name.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use vpn_core::antifilter::Step;
use vpn_core::model::Profile;
use vpn_ipc::{ConnPhase, Event, StartStage};

use super::Daemon;
use super::failover_test::{connected, server};

const UUID: &str = "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10";

/// What the filter does to a connection it doesn't like.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    /// Answers in the server's place with plain HTTP.
    Answers,
    /// Nothing at all.
    Stays,
}

struct Blocked {
    p: Profile,
    /// Blocks every connection, not only those that show the name whole.
    all: Arc<AtomicBool>,
    _xray: tokio::process::Child,
}

/// An Xray server over TLS, which answers every request itself, behind a filter that reads the first piece only.
async fn blocked(name: &str, group: &str, does: Does) -> Blocked {
    // Longer than any piece the split makes, so a split name never shows whole.
    let sni = format!("{}.{}.{}.blocked.test", "a".repeat(60), "b".repeat(60), "c".repeat(60));
    let site = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let to = site.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = site.accept().await {
            tokio::spawn(async move {
                let mut b = [0u8; 4096];
                while c.read(&mut b).await.unwrap_or(0) > 0 {
                    let _ = c.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n").await;
                }
            });
        }
    });
    let bin = vpn_core::xray::core::CoreStore::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../cores")).active_binary().unwrap().1;
    let mut make = tokio::process::Command::new(&bin);
    make.args(["tls", "cert", "--domain=blocked.test", "--expire=48h"]);
    vpn_core::xray::process::hide_window(&mut make);
    let made = make.output().await.unwrap();
    let cert: serde_json::Value = serde_json::from_slice(&made.stdout).unwrap();
    let port = vpn_core::xray::process::free_ports(1).unwrap()[0];
    let cfg = json!({
        "log": { "loglevel": "error" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": "vless", "settings": { "clients": [{ "id": UUID }], "decryption": "none" },
                       "streamSettings": { "network": "raw", "security": "tls", "tlsSettings": { "certificates": [{ "certificate": cert["certificate"], "key": cert["key"] }] } } }],
        "outbounds": [{ "protocol": "freedom", "settings": { "redirect": to.to_string(), "finalRules": [{ "action": "allow", "ip": ["127.0.0.0/8"] }] } }]
    });
    let xray = vpn_core::xray::process::spawn(&bin, &cfg).await.unwrap();
    vpn_core::xray::process::wait_port(port, Duration::from_secs(8)).await.unwrap();

    let filter = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = filter.local_addr().unwrap().port();
    let link = |port: u16| vpn_core::parse::parse_link(&format!("vless://{UUID}@127.0.0.1:{port}?type=tcp&security=tls&sni={sni}&encryption=none#{name}")).unwrap();
    let pin = vpn_core::certpin::fetch_sha256(&link(port), Duration::from_secs(5)).await.unwrap();
    let mut p = link(at);
    p.extra.insert("pcs".into(), pin);
    p.group = group.into();
    let all = Arc::new(AtomicBool::new(false));
    let every = all.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = filter.accept().await {
            let (every, sni) = (every.clone(), sni.clone());
            tokio::spawn(async move {
                let mut b = vec![0u8; 16 * 1024];
                let n = c.read(&mut b).await.unwrap_or(0);
                if every.load(SeqCst) || b[..n].windows(sni.len()).any(|w| w == sni.as_bytes()) {
                    match does {
                        Does::Answers => drop(c.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://192.0.2.1:80\r\nContent-Length: 0\r\n\r\n").await),
                        Does::Stays => std::future::pending().await,
                    }
                    return;
                }
                let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)).await else { return };
                if s.write_all(&b[..n]).await.is_ok() {
                    let _ = tokio::io::copy_bidirectional(&mut c, &mut s).await;
                }
            });
        }
    });
    Blocked { p, all, _xray: xray }
}

async fn on(d: &Daemon) -> Option<String> {
    d.live_profile().await.map(|p| p.name)
}

async fn kept(d: &Daemon, p: &Profile) -> Option<Step> {
    d.inner.lock().await.results.get(&p.id).and_then(|r| r.split)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_server_blocked_by_name_connects_at_the_first_try() {
    let (live, _) = server("live", "g", 20).await;
    let b = blocked("blocked", "g", Does::Answers).await;
    let (daemon, dir) = connected("ways", &[&live, &b.p]).await;
    // First as a switch, then from off.
    for from_off in [false, true] {
        if from_off {
            daemon.disconnect().await.unwrap();
            daemon.inner.lock().await.results.remove(&b.p.id);
        }
        let mut events = daemon.events.subscribe();
        let t = Instant::now();
        assert!(daemon.connect_wait(b.p.id.clone(), false).await, "from off: {from_off}");
        eprintln!("blocked by name, from off {from_off}: {} ms", t.elapsed().as_millis());
        assert_eq!(on(&daemon).await.as_deref(), Some("blocked"));
        assert_eq!(kept(&daemon, &b.p).await, Some(Step::Split));
        while let Ok(e) = events.try_recv() {
            assert!(!matches!(&e, Event::Notice { kind: Some(k), .. } if k.ends_with("_failed")), "{e:?}");
        }
        if !from_off {
            assert!(daemon.connect_wait(live.id.clone(), false).await);
        }
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn vpn_mode_starts_the_way_that_works() {
    let (live, _) = server("live", "g", 20).await;
    let b = blocked("blocked", "g", Does::Answers).await;
    let (daemon, dir) = connected("ways-vpn", &[&live, &b.p]).await;
    daemon.disconnect().await.unwrap();
    let starts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let list = starts.clone();
    *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
        vpn_svc::proto::Request::Start { profile, .. } => {
            let split = profile.extra.contains_key("fm");
            list.lock().unwrap().push(split);
            if split { Ok(json!({ "verified_ms": 5 })) } else { Err(anyhow::anyhow!("The server did not answer through Xray")) }
        }
        vpn_svc::proto::Request::Hello => Ok(json!({ "version": vpn_svc::proto::PROTOCOL_VERSION, "build": "test", "elevated": true })),
        _ => Ok(json!({})),
    })));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = true;
        inner.vpn_service = "ready";
        // Its lookups would need the internet.
        inner.settings.probe_url = "http://192.0.2.1/generate_204".into();
    }
    assert!(daemon.connect_wait(b.p.id.clone(), false).await);
    assert_eq!(*starts.lock().unwrap(), [false, true]);
    assert_eq!(kept(&daemon, &b.p).await, Some(Step::Split));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stand_in_blocked_by_name_is_used_too() {
    let (dead, up) = server("dead", "g", 20).await;
    let b = blocked("blocked", "g", Does::Answers).await;
    let (daemon, dir) = connected("ways-next", &[&dead, &b.p]).await;
    daemon.disconnect().await.unwrap();
    daemon.inner.lock().await.results.clear();
    up.store(false, SeqCst);
    daemon.connect_auto(dead.id.clone()).await.unwrap();
    let t = Instant::now();
    while on(&daemon).await.is_none() && t.elapsed() < Duration::from_secs(45) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(on(&daemon).await.as_deref(), Some("blocked"));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_no_way_reaches_fails_once_and_says_so() {
    let (live, _) = server("live", "g", 20).await;
    let b = blocked("blocked", "g", Does::Answers).await;
    b.all.store(true, SeqCst);
    let (daemon, dir) = connected("ways-none", &[&live, &b.p]).await;
    daemon.disconnect().await.unwrap();
    daemon.inner.lock().await.settings.probe_url = "http://192.0.2.1/generate_204".into();
    for tries in [true, false] {
        daemon.inner.lock().await.settings.try_splits = tries;
        let mut events = daemon.events.subscribe();
        assert!(!daemon.connect_wait(b.p.id.clone(), false).await);
        let said = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Ok(Event::Notice { kind: Some(k), tried_ways, diagnosis, .. }) = events.recv().await
                    && k == "connect_failed"
                {
                    return (tried_ways, diagnosis);
                }
            }
        });
        let (tried, diagnosis) = said.await.expect("no notice");
        assert_eq!(tried, tries);
        // Without internet the check says offline, and with it the plain HTTP reply gives the filter away.
        if diagnosis.as_deref() != Some("offline") {
            assert_eq!(diagnosis.as_deref() == Some("name_blocked"), tries, "{diagnosis:?}");
        }
        assert_eq!(kept(&daemon, &b.p).await, None);
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_ends_the_tries() {
    let (live, _) = server("live", "g", 20).await;
    let b = blocked("blocked", "g", Does::Stays).await;
    let (daemon, dir) = connected("ways-cancel", &[&live, &b.p]).await;
    daemon.disconnect().await.unwrap();
    // The split must not win before the disconnect.
    b.all.store(true, SeqCst);
    daemon.connect(b.p.id.clone(), false).await.unwrap();
    let t = Instant::now();
    while daemon.snapshot().await.conn.stage != Some(StartStage::PastFilter) {
        assert!(t.elapsed() < Duration::from_secs(20), "it never tried the ways");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    b.all.store(false, SeqCst);
    let t = Instant::now();
    daemon.disconnect().await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(1));
    tokio::time::sleep(Duration::from_secs(3)).await;
    let conn = daemon.snapshot().await.conn;
    assert_eq!((conn.phase, conn.stage), (ConnPhase::Off, None));
    assert_eq!(kept(&daemon, &b.p).await, None);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}
