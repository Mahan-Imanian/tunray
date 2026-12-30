// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! How long a test of a mixed list takes, with servers on this PC only.

use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use tokio::net::TcpListener;

use super::failover_test::server;
use super::{Daemon, LastResult, TestKind};

const TIMEOUT: u64 = 3;

/// A daemon with these servers, tested without VPN mode, and its folder.
async fn daemon(tag: &str, list: &[vpn_core::Profile]) -> (std::sync::Arc<Daemon>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tunray-test-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cores = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cores");
    let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(cores));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = false;
        inner.settings.check_flow = false;
        inner.settings.test_timeout_secs = TIMEOUT;
        inner.settings.probe_url = "http://probe.test/generate_204".into();
        inner.settings.speed_url = "http://probe.test/file".into();
        inner.profiles = list.to_vec();
    }
    (daemon, dir)
}

/// Waits until `done` holds, and says how long that took.
async fn until(daemon: &Daemon, done: impl Fn(&super::Inner) -> bool) -> Duration {
    let start = Instant::now();
    while !done(&*daemon.inner.lock().await) {
        assert!(start.elapsed() < Duration::from_secs(60), "it never happened");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    start.elapsed()
}

fn works(inner: &super::Inner, id: &str) -> bool {
    matches!(inner.results.get(id).and_then(|r| r.real.as_ref()), Some(LastResult::Ok { .. }))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_group_is_tested_beside_the_first() {
    // More than are tested at once, and none ever answers.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let mut list: Vec<_> =
        (0..150).map(|i| vpn_core::parse::parse_link(&format!("vless://b831381d-6324-4d53-ad4f-8cda48b30811@127.0.0.1:{port}?type=tcp&security=tls&sni=b{i}.example.com#{i}")).unwrap()).collect();
    let first: Vec<String> = list.iter().map(|p| p.id.clone()).collect();
    let mut second = Vec::new();
    for i in 0..5 {
        let (p, _) = server(&format!("good{i}"), "second", 20).await;
        second.push(p.id.clone());
        list.push(p);
    }
    let (daemon, dir) = daemon("groups", &list).await;
    daemon.test(Some(first), TestKind::Real, None).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    daemon.test(Some(second.clone()), TestKind::Real, None).await.unwrap();
    let took = until(&daemon, |i| second.iter().all(|id| works(i, id))).await;
    {
        let inner = daemon.inner.lock().await;
        let t = inner.testing.as_ref().expect("the first group is still being tested");
        assert_eq!(t.total, 155);
        assert!(t.waiting.len() > 20, "{}", t.waiting.len());
        eprintln!("the second group took {took:?} with {} of the first still waiting", t.waiting.len());
    }
    assert!(took < Duration::from_secs(4), "{took:?}");
    // A server that is done can be tested again while the rest of the run goes on.
    daemon.test(Some(second[..1].to_vec()), TestKind::Real, None).await.unwrap();
    assert_eq!(daemon.inner.lock().await.testing.as_ref().unwrap().total, 156);
    daemon.cancel_test().await;
    until(&daemon, |i| i.testing.is_none()).await;
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_speed_test_makes_way_for_a_delay_test_and_goes_on_after_it() {
    let (slow_a, _a) = server("a", "g", 3000).await;
    let (slow_b, _b) = server("b", "g", 3000).await;
    let (good, _c) = server("good", "h", 20).await;
    let (daemon, dir) = daemon("pause", &[slow_a.clone(), slow_b.clone(), good.clone()]).await;
    let mut events = daemon.events.subscribe();
    daemon.test(Some(vec![slow_a.id.clone(), slow_b.id.clone()]), TestKind::Speed, None).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    daemon.test(Some(vec![good.id.clone()]), TestKind::Real, None).await.unwrap();
    let took = until(&daemon, |i| works(i, &good.id)).await;
    assert!(took < Duration::from_secs(4), "{took:?}");
    until(&daemon, |i| i.testing.is_none()).await;
    let inner = daemon.inner.lock().await;
    assert!([&slow_a, &slow_b].iter().all(|p| inner.results.get(&p.id).is_some_and(|r| r.speed.is_some())), "the speed test went on");
    drop(inner);
    let mut ended = Vec::new();
    while let Ok(e) = events.try_recv() {
        if let vpn_ipc::Event::TestFinished { kind, cancelled, .. } = e {
            ended.push((kind, cancelled));
        }
    }
    assert_eq!(ended, [(TestKind::Real, false), (TestKind::Speed, false)]);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn dead_servers_do_not_hold_up_a_test() {
    let (good, _up) = server("good", "g", 20).await;
    // Takes connections and never says a word, like a server behind a filter.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let dead =
        |port: u16, i: usize| vpn_core::parse::parse_link(&format!("vless://b831381d-6324-4d53-ad4f-8cda48b30811@127.0.0.1:{port}?type=tcp&security=tls&sni=a{i}.example.com#{port}-{i}")).unwrap();
    let mut list: Vec<_> = (0..30).map(|i| dead(port, i)).chain((0..30).map(|i| dead(closed, i))).collect();
    list.push(good.clone());

    let (daemon, dir) = daemon("speed", &list).await;
    let start = Instant::now();
    daemon.test(None, TestKind::Real, None).await.unwrap();
    let mut first_good = None;
    loop {
        let inner = daemon.inner.lock().await;
        if first_good.is_none() && matches!(inner.results.get(&good.id).and_then(|r| r.real.as_ref()), Some(LastResult::Ok { .. })) {
            first_good = Some(start.elapsed());
        }
        if inner.testing.is_none() {
            break;
        }
        drop(inner);
        assert!(start.elapsed() < Duration::from_secs(300), "the test never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let took = start.elapsed();
    eprintln!("61 servers, 1 of them good: good one after {first_good:?}, all after {took:?}");
    let inner = daemon.inner.lock().await;
    for p in &list {
        let ok = matches!(inner.results.get(&p.id).and_then(|r| r.real.as_ref()), Some(LastResult::Ok { .. }));
        assert_eq!(ok, p.id == good.id, "{}", p.name);
    }
    assert_eq!(daemon.unsaved_failures.load(SeqCst), 0);
    assert!(first_good.unwrap() < Duration::from_secs(3), "the good server waited for the dead ones: {first_good:?}");
    assert!(took < Duration::from_secs(TIMEOUT * 5), "{took:?}");
    drop(inner);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run waits for its groups and takes the daemon's lock when one joins or ends. A group in line for that lock then
/// has to go on, or the whole engine stands still.
#[tokio::test(flavor = "multi_thread")]
async fn groups_that_join_while_the_daemon_is_busy_do_not_freeze_it() {
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let list: Vec<_> = (0..60).map(|i| vpn_core::parse::parse_link(&format!("vless://b831381d-6324-4d53-ad4f-8cda48b30811@127.0.0.1:{closed}?type=tcp#{i}")).unwrap()).collect();
    let (daemon, dir) = daemon("busy", &list).await;
    daemon.test(None, TestKind::Real, None).await.unwrap();
    let start = Instant::now();
    loop {
        let inner = tokio::time::timeout(Duration::from_secs(10), daemon.inner.lock()).await.expect("the daemon froze");
        let Some(joined) = inner.testing.as_ref().map(|t| t.joined.clone()) else { break };
        // Long enough for the group to get in line.
        tokio::time::sleep(Duration::from_millis(5)).await;
        joined.notify_one();
        drop(inner);
        tokio::task::yield_now().await;
        assert!(start.elapsed() < Duration::from_secs(60), "the test never ended");
    }
    let inner = daemon.inner.lock().await;
    assert!(list.iter().all(|p| !works(&inner, &p.id)));
    drop(inner);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}
