// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Servers with an entry server of their own, against a relay on this PC. The way to a server around its entry counts
//! every connection.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use vpn_core::antifilter::Step;
use vpn_core::chain;
use vpn_core::model::Profile;
use vpn_ipc::{ConnPhase, Event, LastResult, TestKind};

use super::Daemon;
use super::failover_test::{connected, server};

struct Lab {
    p: Profile,
    entry: Profile,
    /// Whether the server answers without its entry.
    direct: Arc<AtomicBool>,
    dialled: Arc<AtomicUsize>,
    carried: Arc<AtomicUsize>,
}

async fn pipe(mut c: TcpStream, port: u16) {
    if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)).await {
        let _ = tokio::io::copy_bidirectional(&mut c, &mut s).await;
    }
}

/// A server behind a filter, and a SOCKS server that gets past it.
async fn lab(direct: bool) -> Lab {
    let (behind, _) = server("far", "mine", 10).await;
    let inner = behind.port;
    let (direct, dialled, carried) = (Arc::new(AtomicBool::new(direct)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let filter = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = filter.local_addr().unwrap().port();
    let (open, count) = (direct.clone(), dialled.clone());
    tokio::spawn(async move {
        while let Ok((c, _)) = filter.accept().await {
            count.fetch_add(1, SeqCst);
            if open.load(SeqCst) {
                let open = open.clone();
                tokio::spawn(async move {
                    // Blocked in the middle too.
                    let blocked = async {
                        while open.load(SeqCst) {
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }
                    };
                    tokio::select! { () = pipe(c, inner) => {}, () = blocked => {} }
                });
            }
        }
    });
    let relay = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut entry = behind.clone();
    (entry.name, entry.group, entry.port) = ("entry".into(), "relays".into(), relay.local_addr().unwrap().port());
    entry.id = entry.compute_id();
    let count = carried.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = relay.accept().await {
            let count = count.clone();
            tokio::spawn(async move {
                let mut b = [0u8; 512];
                if c.read(&mut b).await.unwrap_or(0) == 0 || c.write_all(&[5, 0]).await.is_err() {
                    return;
                }
                let n = c.read(&mut b).await.unwrap_or(0);
                if n < 4 || c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.is_err() {
                    return;
                }
                if b[n - 2..n] == port.to_be_bytes() {
                    count.fetch_add(1, SeqCst);
                    pipe(c, inner).await;
                }
            });
        }
    });
    let mut p = behind;
    p.port = port;
    p.id = p.compute_id();
    Lab { p, entry, direct, dialled, carried }
}

async fn way(d: &Daemon, p: &Profile) -> (Option<Step>, bool) {
    let step = d.inner.lock().await.results.get(&p.id).and_then(|r| r.split);
    (step, d.snapshot().await.servers.iter().find(|s| s.id == p.id).unwrap().through_entry)
}

async fn tested(d: &Arc<Daemon>, p: &Profile, kind: TestKind) -> Option<LastResult> {
    d.test(Some(vec![p.id.clone()]), kind.clone(), None).await.unwrap();
    let t = Instant::now();
    while d.inner.lock().await.testing.is_some() {
        assert!(t.elapsed() < Duration::from_secs(60), "the test never ended");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    d.inner.lock().await.results.get(&p.id).and_then(|r| if kind == TestKind::Ping { r.ping.clone() } else { r.real.clone() })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_entry_is_used_only_when_the_server_doesnt_connect_directly() {
    let (live, _) = server("live", "g", 20).await;
    let l = lab(false).await;
    let (daemon, dir) = connected("entry-spare", &[&live, &l.p, &l.entry]).await;
    daemon.set_entry(vec![l.p.id.clone()], l.entry.id.clone(), false).await.unwrap();
    assert!(daemon.connect_wait(l.p.id.clone(), false).await);
    assert!(l.dialled.load(SeqCst) > 0, "directly comes first");
    assert!(l.carried.load(SeqCst) > 0);
    assert_eq!(way(&daemon, &l.p).await, (Some(Step::Entry), true));
    // A test finds it needs the entry too, also with the ways past a filter off.
    daemon.disconnect().await.unwrap();
    daemon.inner.lock().await.settings.try_splits = false;
    daemon.inner.lock().await.results.clear();
    assert!(matches!(tested(&daemon, &l.p, TestKind::Real).await, Some(LastResult::Ok { .. })));
    assert_eq!(way(&daemon, &l.p).await, (Some(Step::Entry), true));
    // It answers directly again, so the next test drops the entry.
    l.direct.store(true, SeqCst);
    assert!(matches!(tested(&daemon, &l.p, TestKind::Real).await, Some(LastResult::Ok { .. })));
    assert_eq!(way(&daemon, &l.p).await, (None, false));
    let before = l.carried.load(SeqCst);
    assert!(daemon.connect_wait(l.p.id.clone(), false).await);
    assert_eq!(l.carried.load(SeqCst), before);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_server_moves_to_its_entry() {
    let l = lab(true).await;
    let (daemon, dir) = connected("entry-live", &[&l.p, &l.entry]).await;
    {
        let mut inner = daemon.inner.lock().await;
        chain::set_own(&mut inner.profiles[0], Some(&chain::Own { id: l.entry.id.clone(), always: false }));
    }
    l.direct.store(false, SeqCst);
    daemon.failover("in a test", true).await;
    assert_eq!(daemon.live_profile().await.map(|p| (p.id.clone(), chain::entry_of(&p).is_some())), Some((l.p.id.clone(), true)));
    assert_eq!(way(&daemon, &l.p).await, (Some(Step::Entry), true));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_always_uses_its_entry_is_never_dialled_directly() {
    let (live, _) = server("live", "g", 20).await;
    let l = lab(true).await;
    let (daemon, dir) = connected("entry-always", &[&live, &l.p, &l.entry]).await;
    daemon.set_entry(vec![l.p.id.clone()], l.entry.id.clone(), true).await.unwrap();
    assert!(matches!(tested(&daemon, &l.p, TestKind::Real).await, Some(LastResult::Ok { .. })));
    tested(&daemon, &l.p, TestKind::Ping).await;
    tested(&daemon, &l.p, TestKind::Speed).await;
    assert!(daemon.connect_wait(l.p.id.clone(), false).await);
    daemon.failover("in a test", true).await;
    assert!(way(&daemon, &l.p).await.1);
    assert!(daemon.direct_test(Some(l.p.id.clone()), Some(1)).await.is_err());

    // Without its entry it says so and stays off.
    daemon.disconnect().await.unwrap();
    let mut events = daemon.events.subscribe();
    daemon.remove(vec![l.entry.id.clone()]).await.unwrap();
    let mut said = false;
    while let Ok(e) = events.try_recv() {
        said |= matches!(&e, Event::Notice { kind: Some(k), amount: Some(1), server: Some(s), .. } if k == "entry_gone" && s == "entry");
    }
    assert!(said);
    let view = daemon.snapshot().await.servers.into_iter().find(|s| s.id == l.p.id).unwrap();
    assert!(view.entry.unwrap().gone && !view.through_entry);
    let e = daemon.connect(l.p.id.clone(), false).await.unwrap_err().to_string();
    assert_eq!(super::cause_of(&e), Some("entry_gone"));
    match tested(&daemon, &l.p, TestKind::Real).await {
        Some(LastResult::Failed { reason }) => assert_eq!(super::cause_of(&reason), Some("entry_gone")),
        r => panic!("{r:?}"),
    }
    tested(&daemon, &l.p, TestKind::Ping).await;
    assert_eq!(daemon.snapshot().await.conn.phase, ConnPhase::Off);
    assert_eq!(l.dialled.load(SeqCst), 0, "it was dialled around its entry");
    // The person decides to go without.
    daemon.set_entry(vec![l.p.id.clone()], String::new(), false).await.unwrap();
    assert!(daemon.connect_wait(l.p.id.clone(), false).await);
    assert!(l.dialled.load(SeqCst) > 0);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn always_moves_a_live_connection_at_once() {
    let l = lab(true).await;
    let (daemon, dir) = connected("entry-now", &[&l.p, &l.entry]).await;
    daemon.set_entry(vec![l.p.id.clone()], l.entry.id.clone(), true).await.unwrap();
    let t = Instant::now();
    while !daemon.live_profile().await.is_some_and(|p| chain::entry_of(&p).is_some()) {
        assert!(t.elapsed() < Duration::from_secs(20), "it stayed on the direct connection");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn entries_that_cant_work_are_refused() {
    let (live, _) = server("live", "g", 20).await;
    let (a, b) = (lab(true).await, lab(true).await);
    let (daemon, dir) = connected("entry-refused", &[&live, &a.p, &a.entry, &b.p]).await;
    let set = async |p: &Profile, e: &str| daemon.set_entry(vec![p.id.clone()], e.into(), false).await;
    assert!(set(&a.p, "missing").await.is_err());
    assert!(set(&a.p, &a.p.id).await.is_err());
    set(&a.p, &a.entry.id).await.unwrap();
    assert!(set(&b.p, &a.p.id).await.is_err(), "an entry with an entry");
    assert!(set(&a.entry, &b.p.id).await.is_err(), "an entry can't get one");
    daemon.inner.lock().await.subs.push(crate::subs::Subscription::new("s1".into(), b.p.group.clone(), "https://sub.example/x".into()));
    assert!(set(&b.p, &a.entry.id).await.is_err(), "a subscription's server");
    // One that only uses it when needed goes on without it.
    daemon.remove(vec![a.entry.id.clone()]).await.unwrap();
    assert_eq!(daemon.inner.lock().await.profiles.iter().find(|p| p.id == a.p.id).and_then(chain::own), None);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_carries_the_live_one_gets_no_entry() {
    let l = lab(true).await;
    let (other, _) = server("other", "g", 20).await;
    let (daemon, dir) = connected("entry-carrier", &[&l.p, &l.entry, &other]).await;
    daemon.inner.lock().await.session.as_mut().unwrap().profile = chain::attach(&l.p, &l.entry);
    let e = daemon.set_entry(vec![l.entry.id.clone()], other.id.clone(), true).await.unwrap_err();
    assert!(e.to_string().contains("entry server itself"), "{e}");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn other_settings_reach_the_live_server_when_the_warp_country_changes_too() {
    let (live, _) = server("live", "g", 20).await;
    let (daemon, dir) = connected("warp-settings", &[&live]).await;
    let port = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    let mut next = daemon.settings().await;
    next["warp_country"] = "DE".into();
    next["socks_port"] = port.into();
    daemon.set_settings(next).await.unwrap();
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok(), "the live connection kept its old port");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}
