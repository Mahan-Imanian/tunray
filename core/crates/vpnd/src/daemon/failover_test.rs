// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! A real failover between SOCKS servers on this PC, which answer every request themselves, so it needs no internet.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vpn_core::model::Profile;

use super::{Daemon, LastResult};

/// A SOCKS server that answers each request with an empty 204 after `delay`, until `up` turns false.
async fn server(name: &str, group: &str, delay: u64) -> (Profile, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let up = Arc::new(AtomicBool::new(true));
    let on = up.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = listener.accept().await {
            let on = on.clone();
            tokio::spawn(async move {
                let mut b = [0u8; 4096];
                if c.read(&mut b).await.unwrap_or(0) == 0 || c.write_all(&[5, 0]).await.is_err() {
                    return;
                }
                if c.read(&mut b).await.unwrap_or(0) == 0 || c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.is_err() {
                    return;
                }
                while c.read(&mut b).await.unwrap_or(0) > 0 {
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    if !on.load(SeqCst) {
                        std::future::pending::<()>().await;
                    }
                    if c.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n").await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    let mut p = vpn_core::parse::parse_link(&format!("socks://127.0.0.1:{port}#{name}")).unwrap();
    p.group = group.into();
    (p, up)
}

async fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_server_is_replaced_from_its_group_first() {
    let (live, live_up) = server("live", "g", 20).await;
    let (near, near_up) = server("near", "g", 400).await;
    let (away, _) = server("away", "h", 5).await;
    let dir = std::env::temp_dir().join(format!("tunray-failover-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cores = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cores");
    let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(cores));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = false;
        inner.settings.auto_switch = true;
        inner.settings.probe_url = "http://probe.test/generate_204".into();
        (inner.settings.socks_port, inner.settings.http_port) = (free_port().await, free_port().await);
        for (p, ms) in [(&live, Some(7)), (&near, None), (&away, Some(6))] {
            inner.results.entry(p.id.clone()).or_default().real = Some(ms.map_or(LastResult::Failed { reason: "It didn't answer in time".into() }, |ms| LastResult::Ok { ms }));
            inner.profiles.push(p.clone());
        }
    }
    assert!(daemon.connect_wait(live.id.clone(), true).await);
    let conn = daemon.snapshot().await.conn;
    assert_eq!((conn.live_id.as_deref(), conn.verified_ms), (Some(live.id.as_str()), Some(7)), "the same ping as in the list");

    live_up.store(false, SeqCst);
    daemon.after_miss("in the test", true).await;
    assert_eq!(daemon.live_profile().await.map(|p| p.name).as_deref(), Some("near"), "its group goes first, though its last test failed and another one is faster");

    near_up.store(false, SeqCst);
    daemon.after_miss("in the test", true).await;
    assert_eq!(daemon.live_profile().await.map(|p| p.name).as_deref(), Some("away"), "nothing in the group answers");

    // Once the group answers again, two checks in a row bring the connection back to it.
    for (up, back) in [(false, "away"), (true, "away"), (true, "near")] {
        near_up.store(up, SeqCst);
        daemon.look_home_now().await;
        assert_eq!(daemon.live_profile().await.map(|p| p.name).as_deref(), Some(back));
    }
    daemon.look_home_now().await;
    assert_eq!(daemon.live_profile().await.map(|p| p.name).as_deref(), Some("near"), "nothing left to go back to");

    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}
