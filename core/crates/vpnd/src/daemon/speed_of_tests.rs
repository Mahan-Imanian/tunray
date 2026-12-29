// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! How long a test of a mixed list takes, with servers on this PC only.

use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use tokio::net::TcpListener;

use super::failover_test::server;
use super::{Daemon, LastResult, TestKind};

const TIMEOUT: u64 = 3;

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
    let dead = |port: u16, i: usize| vpn_core::parse::parse_link(&format!("vless://b831381d-6324-4d53-ad4f-8cda48b30811@127.0.0.1:{port}?type=tcp&security=tls&sni=a{i}.example.com#{port}-{i}")).unwrap();
    let mut list: Vec<_> = (0..30).map(|i| dead(port, i)).chain((0..30).map(|i| dead(closed, i))).collect();
    list.push(good.clone());

    let dir = std::env::temp_dir().join(format!("tunray-test-speed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cores = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cores");
    let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(cores));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = false;
        inner.settings.check_flow = false;
        inner.settings.test_timeout_secs = TIMEOUT;
        inner.settings.probe_url = "http://probe.test/generate_204".into();
        inner.profiles = list.clone();
    }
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
