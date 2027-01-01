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
pub(super) async fn server(name: &str, group: &str, delay: u64) -> (Profile, Arc<AtomicBool>) {
    server_in(name, group, delay, "").await
}

/// The same, in the country `loc`: it answers Cloudflare's address check with it.
async fn server_in(name: &str, group: &str, delay: u64, loc: &'static str) -> (Profile, Arc<AtomicBool>) {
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
                loop {
                    let n = c.read(&mut b).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    let asks_country = b[..n].windows(5).any(|w| w == b"trace");
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    if !on.load(SeqCst) {
                        std::future::pending::<()>().await;
                    }
                    let answer = if asks_country && !loc.is_empty() {
                        let body = format!("ip=192.0.2.1\nloc={loc}\nwarp=off\n");
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len())
                    } else {
                        "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n".to_string()
                    };
                    if c.write_all(answer.as_bytes()).await.is_err() {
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

async fn on(d: &Daemon) -> Option<String> {
    d.live_profile().await.map(|p| p.name)
}

async fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_server_is_replaced_by_the_fastest_of_its_group() {
    let (live, live_up) = server("live", "g", 20).await;
    let (slow, slow_up) = server("slow", "g", 700).await;
    let (fast, fast_up) = server("fast", "g", 120).await;
    let (mid, mid_up) = server("mid", "g", 350).await;
    let mut slower = Vec::new();
    for i in 1..=3 {
        slower.push(server(&format!("s{i}"), "g", 900).await);
    }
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
        // The last results put the fastest server of the group last, behind six others, so only testing the whole
        // group finds it.
        let mut last = vec![(&live, Some(7)), (&slow, Some(5)), (&fast, None), (&mid, Some(9)), (&away, Some(6))];
        last.extend(slower.iter().zip(1..).map(|((p, _), ms)| (p, Some(ms))));
        for (p, ms) in last {
            inner.results.entry(p.id.clone()).or_default().real = Some(ms.map_or(LastResult::Failed { reason: "It didn't answer in time".into() }, |ms| LastResult::Ok { ms }));
            inner.profiles.push(p.clone());
        }
    }
    assert!(daemon.connect_wait(live.id.clone(), true).await);
    let conn = daemon.snapshot().await.conn;
    assert_eq!((conn.live_id.as_deref(), conn.verified_ms), (Some(live.id.as_str()), Some(7)), "the same ping as in the list");

    live_up.store(false, SeqCst);
    let t = std::time::Instant::now();
    daemon.after_miss("in the test", true).await;
    eprintln!("dead live server to the fastest of its group: {} ms", t.elapsed().as_millis());
    assert_eq!(on(&daemon).await.as_deref(), Some("fast"), "the fastest of the group, though its last test failed");

    // Another group's server answers faster, but one of the group still answers.
    for up in [&fast_up, &mid_up].into_iter().chain(slower.iter().map(|(_, up)| up)) {
        up.store(false, SeqCst);
    }
    let t = std::time::Instant::now();
    daemon.after_miss("in the test", true).await;
    eprintln!("dead server to the last one of its group: {} ms", t.elapsed().as_millis());
    assert_eq!(on(&daemon).await.as_deref(), Some("slow"), "the group goes first while any of it answers");

    slow_up.store(false, SeqCst);
    let t = std::time::Instant::now();
    daemon.after_miss("in the test", true).await;
    eprintln!("dead group to another group: {} ms", t.elapsed().as_millis());
    assert_eq!(on(&daemon).await.as_deref(), Some("away"), "nothing in the group answers");

    // Once the group answers again, two checks in a row bring the connection back to it.
    let (s1, s1_up) = &slower[0];
    for (up, back) in [(false, "away"), (true, "away"), (true, s1.name.as_str())] {
        s1_up.store(up, SeqCst);
        daemon.look_home_now().await;
        assert_eq!(on(&daemon).await.as_deref(), Some(back));
    }
    daemon.look_home_now().await;
    assert_eq!(on(&daemon).await.as_deref(), Some("s1"), "nothing left to go back to");

    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A connected daemon with automatic recovery on, whose servers all worked in their last test.
pub(super) async fn connected(tag: &str, servers: &[&Profile]) -> (Arc<Daemon>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tunray-failover-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cores = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cores");
    let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(cores));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = false;
        inner.settings.auto_switch = true;
        inner.settings.probe_url = "http://probe.test/generate_204".into();
        (inner.settings.socks_port, inner.settings.http_port) = (free_port().await, free_port().await);
        for (p, ms) in servers.iter().zip(10..) {
            inner.results.entry(p.id.clone()).or_default().real = Some(LastResult::Ok { ms });
            inner.profiles.push((*p).clone());
        }
    }
    assert!(daemon.connect_wait(servers[0].id.clone(), true).await);
    (daemon, dir)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_short_dropout_of_the_whole_group_stays_in_the_group() {
    let (live, live_up) = server("live", "g", 20).await;
    let (b, b_up) = server("b", "g", 40).await;
    let (warp, _) = server("warp", "WARP", 5).await;
    let (daemon, dir) = connected("dropout", &[&live, &b, &warp]).await;
    live_up.store(false, SeqCst);
    b_up.store(false, SeqCst);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(6500)).await;
        b_up.store(true, SeqCst);
    });
    let t = std::time::Instant::now();
    daemon.after_miss("in the test", true).await;
    eprintln!("a 6.5 s dropout of the group: {} ms", t.elapsed().as_millis());
    assert_eq!(on(&daemon).await.as_deref(), Some("b"), "WARP answered all along, but the group came back");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_change_stays_in_the_group_too() {
    let mut group = Vec::new();
    for i in 0..5 {
        group.push(server(&format!("g{i}"), "g", 30).await);
    }
    let (warp, _) = server("warp", "WARP", 5).await;
    let mut all: Vec<&Profile> = group.iter().map(|(p, _)| p).collect();
    all.push(&warp);
    let (daemon, dir) = connected("network", &all).await;
    for (_, up) in &group[..4] {
        up.store(false, SeqCst);
    }
    daemon.recover_connection("after the network changed").await;
    assert_eq!(on(&daemon).await.as_deref(), Some("g4"), "the last server of the group still works");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_change_right_after_connecting_keeps_the_connection() {
    let (live, up) = server("live", "g", 20).await;
    let (daemon, dir) = connected("moved", &[&live]).await;
    up.store(false, SeqCst);
    for moves in [true, false] {
        let (socks, probe) = {
            let inner = daemon.inner.lock().await;
            (inner.session.as_ref().unwrap().socks_url(), inner.settings.probe_url.clone())
        };
        let check = daemon.check_unverified(live.clone(), socks, probe, None, daemon.conn_gen.load(SeqCst));
        tokio::join!(check, async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            daemon.net_moves.fetch_add(moves as u64, SeqCst);
        });
        assert_eq!(on(&daemon).await.is_some(), moves, "a miss ends it only on the network it started on");
        let inner = daemon.inner.lock().await;
        assert_eq!(matches!(inner.results[&live.id].real, Some(LastResult::Ok { .. })), moves);
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_for_warp_keys_through_a_silent_server_can_be_cancelled() {
    let (silent, up) = server("silent", "g", 20).await;
    let (daemon, dir) = connected("keys", &[&silent]).await;
    daemon.disconnect().await.unwrap();
    up.store(false, SeqCst);
    daemon.inner.lock().await.results.get_mut(&silent.id).unwrap().tested_at = Some(super::now_ms());
    let t = std::time::Instant::now();
    assert!(tokio::time::timeout(Duration::from_secs(2), daemon.keys_through_servers(true)).await.is_err(), "it waits for the server until it's cancelled");
    assert!(t.elapsed() < Duration::from_secs(4));
    assert!(on(&daemon).await.is_none(), "it connects nothing");
    assert_eq!(daemon.inner.lock().await.profiles.len(), 1);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_first_connect_moves_on_only_when_tunray_chose_the_server() {
    use crate::diagnose::Diagnosis;
    let (dead, dead_up) = server("dead", "g", 5).await;
    let (fast, _) = server("fast", "g", 20).await;
    let (slow, _) = server("slow", "g", 600).await;
    dead_up.store(false, SeqCst);
    let (daemon, dir) = connected("first", &[&fast, &dead, &slow]).await;
    daemon.disconnect().await.unwrap();
    let asked = || daemon.conn_gen.load(SeqCst);
    let failed = async || matches!(daemon.inner.lock().await.results[&dead.id].real, Some(LastResult::Failed { .. }));
    let why = || "It didn't answer in time".to_string();

    let moved = async || {
        for _ in 0..100 {
            if on(&daemon).await.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        on(&daemon).await
    };

    daemon.unplugged.store(true, SeqCst);
    daemon.settle_failed_connect(&dead, why(), Diagnosis::Offline, true, asked()).await;
    assert!(!failed().await, "without internet the server isn't to blame");
    assert_eq!(on(&daemon).await, None);
    daemon.unplugged.store(false, SeqCst);
    tokio::time::sleep(Duration::from_millis(100)).await;
    daemon.settle_failed_connect(&dead, why(), Diagnosis::Offline, true, asked()).await;
    assert!(!failed().await);
    assert_eq!(moved().await.as_deref(), Some("fast"), "a filter can stop the check too");
    daemon.disconnect().await.unwrap();
    daemon.settle_failed_connect(&dead, why(), Diagnosis::Server, false, asked()).await;
    assert!(failed().await);
    assert_eq!(on(&daemon).await, None, "a server the user picked isn't replaced");
    daemon.settle_failed_connect(&dead, why(), Diagnosis::Filtered, true, asked() - 1).await;
    assert_eq!(on(&daemon).await, None, "the user did something else meanwhile");
    daemon.settle_failed_connect(&dead, why(), Diagnosis::Filtered, true, asked()).await;
    assert_eq!(moved().await.as_deref(), Some("fast"));
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_never_ends_in_a_country_the_rules_leave_out() {
    let (live, live_up) = server_in("live", "g", 20, "DE").await;
    // The fastest one is in the user's own country, whatever its name says.
    let (own, _) = server_in("🇩🇪 fake", "g", 5, "IR").await;
    let (nl, nl_up) = server_in("nl", "h", 200, "NL").await;
    let (daemon, dir) = connected("rules", &[&live, &own, &nl]).await;
    daemon.inner.lock().await.settings.switching.home = Some("IR".into());

    live_up.store(false, SeqCst);
    daemon.after_miss("in the test", true).await;
    assert_eq!(on(&daemon).await.as_deref(), Some("nl"), "another group's server, since the faster one shows the user's own country");
    let snap = daemon.snapshot().await;
    let own_view = snap.servers.iter().find(|s| s.id == own.id).unwrap();
    assert_eq!((own_view.country.as_deref(), own_view.by_hand), (Some("IR"), true));

    // Now only the user's own country answers, so the connection stays where it is.
    nl_up.store(false, SeqCst);
    daemon.after_miss("in the test", true).await;
    assert_eq!(on(&daemon).await.as_deref(), Some("nl"));
    assert_eq!(daemon.left_out.load(SeqCst), 1);

    // The user can still pick it, and with the rule off a recovery uses it.
    daemon.inner.lock().await.settings.switching.avoid_home = false;
    daemon.after_miss("in the test", true).await;
    assert_eq!(on(&daemon).await.as_deref(), Some("🇩🇪 fake"));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_tunray_picked_is_left_when_its_country_is_wrong() {
    let (live, _) = server_in("live", "g", 20, "IR").await;
    let (fr, _) = server_in("fr", "g", 30, "FR").await;
    let (de, _) = server_in("de", "h", 90, "DE").await;
    let (daemon, dir) = connected("leave", &[&live, &fr, &de]).await;
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.switching.countries = "only".into();
        inner.settings.switching.country_list = vec!["DE".into()];
    }
    // The group alone gets 10 s to answer.
    let settled = async || {
        for _ in 0..300 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if !daemon.recovering.load(SeqCst) {
                break;
            }
        }
        on(&daemon).await
    };
    daemon.country_seen(&live.id, "IR").await;
    assert_eq!(settled().await.as_deref(), Some("live"), "the user picked it");
    daemon.note_auto(None, &live.id);
    daemon.country_seen(&live.id, "IR").await;
    assert_eq!(settled().await.as_deref(), Some("de"));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A phone's test of these servers, run here.
const LIMIT: Duration = Duration::from_secs(8);

async fn test_as_a_phone(daemon: &Arc<Daemon>, list: &[Profile], cancel: &vpn_core::tester::CancellationToken, limit: Duration, ladder: bool) -> usize {
    let opts = vpn_core::tester::TestOptions { probe_url: "http://probe.test/generate_204".into(), timeout: limit, ..Default::default() };
    let bin = daemon.cores.active_binary().map(|(_, b)| b);
    let way = super::Way { opts: &opts, bin: &bin, cancel, around: false, fresh: true, ladder, knocks: true };
    let (ok, failed) = daemon.test_in_waves(list, &way).await;
    assert!(failed.is_none(), "{failed:?}");
    ok
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_servers_dont_hold_up_the_ones_that_answer() {
    let (live, _) = server("live", "g", 20).await;
    let (quick, _) = server("quick", "g", 20).await;
    let (dead, dead_up) = server("dead", "g", 20).await;
    dead_up.store(false, SeqCst);
    let mut list = vec![quick.clone(), dead.clone()];
    // Nothing is ever at these addresses.
    for i in 1..40 {
        list.push(vpn_core::parse::parse_link(&format!("socks://192.0.2.{i}:9#silent{i}")).unwrap());
    }
    let (daemon, dir) = connected("reach", &[&live]).await;
    daemon.disconnect().await.unwrap();
    let t = std::time::Instant::now();
    let (me, id) = (daemon.clone(), quick.id.clone());
    let first = tokio::spawn(async move {
        while !me.inner.lock().await.results.get(&id).is_some_and(|r| matches!(r.real, Some(LastResult::Ok { .. }))) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        t.elapsed()
    });
    let cancel = vpn_core::tester::CancellationToken::new();
    assert_eq!(test_as_a_phone(&daemon, &list, &cancel, LIMIT, false).await, 1);
    let (first, all) = (first.await.unwrap(), t.elapsed());
    eprintln!("first answer after {first:?}, all after {all:?}");
    assert!(first < all / 2, "the first answer took {first:?} of {all:?}");
    let inner = daemon.inner.lock().await;
    for p in &list {
        let real = inner.results.get(&p.id).and_then(|r| r.real.clone());
        assert_eq!(matches!(real, Some(LastResult::Ok { .. })), p.id == quick.id, "{}: {real:?}", p.name);
        assert!(real.is_some(), "{} has a result", p.name);
    }
    drop(inner);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn splits_are_tried_beside_the_test() {
    let (live, _) = server("live", "g", 20).await;
    // Takes the connection and never says a word, so only the time limit ends a try.
    let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = mute.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut kept = Vec::new();
        while let Ok((c, _)) = mute.accept().await {
            kept.push(c);
        }
    });
    let silent = vpn_core::parse::parse_link(&format!("vless://00000000-0000-4000-8000-000000000001@127.0.0.1:{port}?security=tls&sni=example.com&type=tcp#mute")).unwrap();
    assert!(!vpn_core::antifilter::Step::ladder(&silent, &Default::default()).is_empty());
    let (daemon, dir) = connected("splits", &[&live]).await;
    daemon.disconnect().await.unwrap();
    let t = std::time::Instant::now();
    let list = [silent, live];
    assert_eq!(test_as_a_phone(&daemon, &list, &Default::default(), LIMIT, true).await, 1);
    assert!(t.elapsed() < LIMIT + Duration::from_secs(3), "it took {:?} with a limit of {LIMIT:?}", t.elapsed());
    assert!(matches!(daemon.inner.lock().await.results.get(&list[0].id).and_then(|r| r.real.clone()), Some(LastResult::Failed { .. })));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_test_goes_on_while_results_pour_in() {
    let (live, _) = server("live", "g", 20).await;
    let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let silent = |port: u16, i: usize| vpn_core::parse::parse_link(&format!("vless://00000000-0000-4000-8000-000000000001@127.0.0.1:{port}?security=tls&sni=example.com&type=tcp#mute{i}")).unwrap();
    let mut list = vec![silent(mute.local_addr().unwrap().port(), 0)];
    // Ports nobody listens on: they are all told apart in one go.
    let mut free = Vec::new();
    for _ in 0..200 {
        free.push(TcpListener::bind("127.0.0.1:0").await.unwrap());
    }
    list.extend(free.iter().enumerate().map(|(i, l)| silent(l.local_addr().unwrap().port(), i + 1)));
    drop(free);
    let (daemon, dir) = connected("pour", &[&live]).await;
    daemon.disconnect().await.unwrap();
    // Everything else that wants the state while a test runs.
    let busy = daemon.clone();
    let others = tokio::spawn(async move {
        loop {
            let held = busy.inner.lock().await;
            tokio::time::sleep(Duration::from_millis(5)).await;
            drop(held);
        }
    });
    let cancel = Default::default();
    let over = tokio::time::timeout(Duration::from_secs(40), test_as_a_phone(&daemon, &list, &cancel, Duration::from_secs(4), true)).await;
    others.abort();
    assert_eq!(over, Ok(0), "the test hung");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_network_fails_no_server() {
    let (good, up) = server("good", "g", 20).await;
    let (gone, down) = server("gone", "g", 20).await;
    let (daemon, dir) = connected("offline", &[&good, &gone]).await;
    daemon.disconnect().await.unwrap();
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.test_timeout_secs = 2;
        inner.settings.remove_failed_after_test = true;
        for p in [&good, &gone] {
            inner.results.entry(p.id.clone()).or_default().real = Some(LastResult::Ok { ms: 20 });
        }
    }
    let works = async |id: &str| matches!(daemon.inner.lock().await.results.get(id).and_then(|r| r.real.clone()), Some(LastResult::Ok { .. }));
    let test = async || {
        let mut events = daemon.events.subscribe();
        daemon.test(None, super::TestKind::Real, None).await.unwrap();
        let mut said = None;
        loop {
            match tokio::time::timeout(Duration::from_secs(40), events.recv()).await.expect("the test hung") {
                Ok(vpn_ipc::Event::Notice { kind: Some(k), diagnosis, amount, .. }) if k == "tests_blocked" => said = Some((diagnosis, amount)),
                Ok(vpn_ipc::Event::TestFinished { .. }) => return said,
                _ => {}
            }
        }
    };
    down.store(false, SeqCst);
    up.store(false, SeqCst);
    // It comes back before the servers have failed.
    daemon.unplugged.store(true, SeqCst);
    let back = daemon.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        back.unplugged.store(false, SeqCst);
    });
    let said = test().await;
    assert!(works(&good.id).await && works(&gone.id).await, "a server failed for the network's fault");
    assert_eq!(said, Some((Some("offline".into()), Some(2))));
    // With the network there, a dead server fails as before.
    daemon.offline_at.store(0, SeqCst);
    up.store(true, SeqCst);
    assert_eq!(test().await, None);
    assert!(works(&good.id).await && !works(&gone.id).await);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_keeps_servers_whose_failure_is_told_late() {
    let (live, _) = server("live", "g", 20).await;
    let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = mute.local_addr().unwrap().port();
    let silent = vpn_core::parse::parse_link(&format!("vless://00000000-0000-4000-8000-000000000001@127.0.0.1:{port}?security=tls&sni=example.com&type=tcp#mute")).unwrap();
    let (daemon, dir) = connected("late", &[&live, &silent]).await;
    daemon.disconnect().await.unwrap();
    // Leaves only what was noted during a try to tell that the network was gone.
    daemon.inner.lock().await.settings.test_timeout_secs = 0;
    let limit = Duration::from_secs(4);
    let list = [silent.clone()];
    for (unplugged, saved) in [(true, false), (false, true)] {
        for closed in [true, false] {
            {
                let mut inner = daemon.inner.lock().await;
                inner.results.remove(&silent.id);
                inner.testing = Some(super::Testing::new(super::TestKind::Real, [silent.id.clone()], 1));
            }
            daemon.offline_at.store(0, SeqCst);
            daemon.unplugged.store(unplugged, SeqCst);
            let _line = daemon.watch_line();
            let back = daemon.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(600)).await;
                back.unplugged.store(false, SeqCst);
            });
            let cancel = Default::default();
            if closed {
                let opts = vpn_core::tester::TestOptions { probe_url: "http://probe.test/generate_204".into(), timeout: limit, ..Default::default() };
                let bin = daemon.cores.active_binary().map(|(_, b)| b);
                let way = super::Way { opts: &opts, bin: &bin, cancel: &cancel, around: false, fresh: true, ladder: true, knocks: true };
                assert_eq!(daemon.test_hidden(vec![(silent.clone(), "closed".into())], &opts, &way).await, 0);
            } else {
                assert_eq!(test_as_a_phone(&daemon, &list, &cancel, limit, true).await, 0);
            }
            let inner = daemon.inner.lock().await;
            assert_eq!(inner.results.get(&silent.id).is_some_and(|r| r.real.is_some()), saved, "unplugged: {unplugged}, closed port: {closed}");
        }
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_test_ends_at_once() {
    let mut list = Vec::new();
    for i in 0..4 {
        let (p, up) = server(&format!("dead{i}"), "g", 20).await;
        up.store(false, SeqCst);
        list.push(p);
    }
    let (live, _) = server("live", "g", 20).await;
    let (daemon, dir) = connected("stop", &[&live]).await;
    daemon.disconnect().await.unwrap();
    let cancel = vpn_core::tester::CancellationToken::new();
    let stop = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        stop.cancel();
    });
    let t = std::time::Instant::now();
    assert_eq!(test_as_a_phone(&daemon, &list, &cancel, LIMIT, false).await, 0);
    assert!(t.elapsed() < Duration::from_millis(2500), "it went on for {:?}", t.elapsed());
    assert!(list.iter().all(|p| !daemon.inner.try_lock().unwrap().results.contains_key(&p.id)), "a stopped test says nothing about a server");
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

// A router that loses its internet keeps this computer's network up, so the servers tested after that fail as if dead.
#[tokio::test(flavor = "multi_thread")]
async fn no_server_is_removed_when_the_good_ones_stop_answering_too() {
    let (good, up) = server("good", "g", 20).await;
    let (gone, down) = server("gone", "g", 20).await;
    let (daemon, dir) = connected("router", &[&good, &gone]).await;
    daemon.disconnect().await.unwrap();
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.test_timeout_secs = 2;
        inner.settings.remove_failed_after_test = true;
    }
    down.store(false, SeqCst);
    for (drops, left) in [(true, 2), (false, 1)] {
        up.store(true, SeqCst);
        let mut events = daemon.events.subscribe();
        daemon.test(None, super::TestKind::Real, None).await.unwrap();
        let removed = loop {
            match tokio::time::timeout(Duration::from_secs(40), events.recv()).await.expect("the test hung") {
                Ok(vpn_ipc::Event::TestResult { id, .. }) if id == good.id && drops => up.store(false, SeqCst),
                Ok(vpn_ipc::Event::TestFinished { removed, .. }) => break removed,
                _ => {}
            }
        };
        assert_eq!((removed, daemon.inner.lock().await.profiles.len()), (2 - left, left), "drops: {drops}");
    }
    assert!(daemon.inner.lock().await.profiles.iter().any(|p| p.id == good.id));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

// The internet behind the router can be back before the test ends, so one failure isn't enough to remove a server.
#[tokio::test(flavor = "multi_thread")]
async fn only_servers_that_fail_twice_are_removed() {
    let (good, _) = server("good", "g", 20).await;
    let (blip, blip_up) = server("blip", "g", 20).await;
    let (dead, dead_up) = server("dead", "g", 20).await;
    let (daemon, dir) = connected("twice", &[&good, &blip, &dead]).await;
    daemon.disconnect().await.unwrap();
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.test_timeout_secs = 2;
        inner.settings.remove_failed_after_test = true;
    }
    dead_up.store(false, SeqCst);
    // The first time, the cable is out during the second round, so its failures aren't saved and don't count.
    for (cable_out, left) in [(true, 3), (false, 2)] {
        blip_up.store(false, SeqCst);
        let mut events = daemon.events.subscribe();
        daemon.test(None, super::TestKind::Real, None).await.unwrap();
        let mut failed = 0;
        let (ok, total, removed) = loop {
            match tokio::time::timeout(Duration::from_secs(60), events.recv()).await.expect("the test hung") {
                Ok(vpn_ipc::Event::TestResult { result: LastResult::Failed { .. }, .. }) => {
                    failed += 1;
                    if failed == 2 {
                        blip_up.store(true, SeqCst);
                        daemon.unplugged.store(cable_out, SeqCst);
                    }
                }
                Ok(vpn_ipc::Event::TestFinished { ok, total, removed, .. }) => break (ok, total, removed),
                _ => {}
            }
        };
        daemon.unplugged.store(false, SeqCst);
        daemon.offline_at.store(0, SeqCst);
        assert_eq!((ok, total, removed), (2, 3, 3 - left), "cable out: {cable_out}");
        let inner = daemon.inner.lock().await;
        assert_eq!(inner.profiles.len(), left);
        assert!(matches!(inner.results[&blip.id].real, Some(LastResult::Ok { .. })));
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

// The internet behind the router can go twice in one test and be back before it ends.
#[tokio::test(flavor = "multi_thread")]
async fn no_server_is_removed_when_the_internet_goes_during_the_second_try() {
    let (good, good_up) = server("good", "g", 20).await;
    let (blip, blip_up) = server("blip", "g", 20).await;
    let (daemon, dir) = connected("again", &[&good, &blip]).await;
    daemon.disconnect().await.unwrap();
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.test_timeout_secs = 3;
        inner.settings.remove_failed_after_test = true;
    }
    blip_up.store(false, SeqCst);
    let mut events = daemon.events.subscribe();
    daemon.test(None, super::TestKind::Real, None).await.unwrap();
    let mut outage = None;
    let removed = loop {
        match tokio::time::timeout(Duration::from_secs(40), events.recv()).await.expect("the test hung") {
            Ok(vpn_ipc::Event::TestResult { result: LastResult::Failed { .. }, .. }) if outage.is_none() => {
                let up = good_up.clone();
                outage = Some(tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    up.store(false, SeqCst);
                    tokio::time::sleep(Duration::from_millis(1800)).await;
                    up.store(true, SeqCst);
                }));
            }
            Ok(vpn_ipc::Event::TestFinished { removed, .. }) => break removed,
            _ => {}
        }
    };
    assert!(good_up.load(SeqCst), "the test ended during the outage");
    assert_eq!((removed, daemon.inner.lock().await.profiles.len()), (0, 2));
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_during_a_recovery_is_the_last_word() {
    let (live, live_up) = server("live", "g", 20).await;
    let (daemon, dir) = connected("stopped", &[&live]).await;
    // First while it looks for a server, then while it checks the network after giving up.
    for late in [false, true] {
        assert!(daemon.connect_wait(live.id.clone(), true).await);
        let mut events = daemon.events.subscribe();
        live_up.store(false, SeqCst);
        let me = daemon.clone();
        let recovery = tokio::spawn(async move { me.recover_connection("in the test").await });
        if late {
            recovery.await.unwrap();
            daemon.disconnect().await.unwrap();
        } else {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            daemon.disconnect().await.unwrap();
            live_up.store(true, SeqCst);
            recovery.await.unwrap();
        }
        // The direct check takes 4 s at most.
        tokio::time::sleep(Duration::from_secs(5)).await;
        while let Ok(e) = events.try_recv() {
            assert!(!matches!(&e, vpn_ipc::Event::Notice { kind: Some(k), .. } if k == "server_down"), "late: {late}, {e:?}");
        }
        assert_eq!(on(&daemon).await, None, "late: {late}");
        assert_eq!(daemon.inner.lock().await.phase, super::ConnPhase::Off);
        live_up.store(true, SeqCst);
    }
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_whose_core_keeps_stopping_comes_back_and_waits_longer_each_time() {
    let (live, _) = server("live", "g", 20).await;
    let (daemon, dir) = connected("crashes", &[&live]).await;
    let gave_up = async || {
        let core = daemon.inner.lock().await.session.as_ref().unwrap().handle();
        daemon.core_gave_up(&core, "Xray stopped 6 times in 60 s".into()).await;
        assert_eq!(on(&daemon).await, None);
    };
    gave_up().await;
    assert!(daemon.snapshot().await.conn.retrying && !daemon.is_idle().await);
    assert!(comes_on(&daemon, 9).await);
    assert!(!daemon.snapshot().await.conn.retrying);
    // It stopped again soon after, so the next wait is 10 s.
    gave_up().await;
    assert!(!comes_on(&daemon, 8).await);
    assert!(comes_on(&daemon, 9).await);
    // A disconnect ends the tries, and the setting turns them off.
    gave_up().await;
    daemon.disconnect().await.unwrap();
    assert!(!daemon.snapshot().await.conn.retrying);
    assert!(!comes_on(&daemon, 5).await);
    assert!(daemon.connect_wait(live.id.clone(), false).await);
    daemon.inner.lock().await.settings.auto_switch = false;
    gave_up().await;
    assert!(!daemon.snapshot().await.conn.retrying && !comes_on(&daemon, 5).await);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_stopped_again_and_again_starts_with_waits() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, _) = lost_vpn("stopped", &live, &up, true).await;
    ok.store(true, SeqCst);
    up.store(true, SeqCst);
    assert!(comes_on(&daemon, 60).await);
    tokio::time::sleep(Duration::from_secs(2)).await;
    // Something ends the session in the service, and the block with it. True when it's asked for again at once.
    let stop = async || {
        daemon.set_blocked(false);
        daemon.on_svc_event(vpn_svc::proto::Event::Status { status: Default::default() }).await;
        let queued = daemon.inner.lock().await.queued.take();
        // Only the running app works through the queue, so this does its part.
        if let Some(id) = queued.clone() {
            daemon.connect(id, false).await.unwrap();
        }
        queued.is_some()
    };
    for n in 1..=3 {
        assert!(stop().await, "stop {n}");
        assert!(comes_on(&daemon, 10).await, "stop {n}");
    }
    assert!(!stop().await);
    let conn = daemon.snapshot().await.conn;
    assert!(conn.retrying && !conn.blocked);
    assert!(comes_on(&daemon, 40).await);
    // The retry watches a new start for 15 s before it ends.
    tokio::time::sleep(Duration::from_secs(17)).await;
    daemon.patience().lasted = Some(Duration::from_secs(10));
    assert!(stop().await, "after a connection that lasted");
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_check_that_fails_in_a_network_change_isnt_the_servers_fault() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, _) = lost_vpn("moved", &live, &up, false).await;
    for moved in [true, false] {
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await);
        // The retries that brought it back have to be over.
        tokio::time::sleep(Duration::from_secs(17)).await;
        daemon.inner.lock().await.results.entry(live.id.clone()).or_default().real = Some(LastResult::Ok { ms: 5 });
        if moved {
            daemon.net_moves.fetch_add(1, SeqCst);
        }
        let error = Some(format!("{}: the server did not answer through Xray", vpn_svc::proto::QUICK_CHECK_FAILED));
        daemon.on_svc_event(vpn_svc::proto::Event::Status { status: vpn_svc::proto::Status { error, ..Default::default() } }).await;
        let real = daemon.inner.lock().await.results[&live.id].real.clone();
        assert_eq!(matches!(real, Some(LastResult::Ok { .. })), moved, "{real:?}");
        assert!(daemon.snapshot().await.conn.retrying, "moved: {moved}");
    }
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_block_holds_while_a_stopped_session_waits() {
    use vpn_svc::proto::{HOLD_BLOCK_VERSION, Request};
    for (tag, version, refuses) in [("holds", HOLD_BLOCK_VERSION, false), ("old-service", HOLD_BLOCK_VERSION - 1, false), ("refused", HOLD_BLOCK_VERSION, true)] {
        let held = version >= HOLD_BLOCK_VERSION && !refuses;
        let (live, up) = server("live", "g", 5).await;
        let (daemon, dir, ok, _) = lost_vpn(tag, &live, &up, true).await;
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await);
        tokio::time::sleep(Duration::from_secs(2)).await;
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (list, works) = (asked.clone(), ok.clone());
        *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
            Request::Start { .. } if works.load(SeqCst) => Ok(serde_json::json!({ "verified_ms": 5 })),
            Request::Start { .. } => Err(anyhow::anyhow!("The server did not answer through Xray")),
            Request::Hello => Ok(serde_json::json!({ "version": version, "build": "test", "elevated": true })),
            Request::SetKillSwitch { kill_switch } => {
                list.lock().unwrap().push(if kill_switch.is_some() { "block" } else { "lift" });
                if refuses { Err(anyhow::anyhow!("Another VPN is on")) } else { Ok(serde_json::json!({ "blocking": true })) }
            }
            Request::Stop => {
                list.lock().unwrap().push("stop");
                Ok(serde_json::json!({ "blocking": false }))
            }
            _ => Ok(serde_json::json!({})),
        })));
        let stop = async || {
            for _ in 0..3 {
                daemon.starts_at_once();
            }
            ok.store(false, SeqCst);
            up.store(false, SeqCst);
            daemon.set_blocked(false);
            asked.lock().unwrap().clear();
            daemon.on_svc_event(vpn_svc::proto::Event::Status { status: Default::default() }).await;
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        stop().await;
        let conn = daemon.snapshot().await.conn;
        assert_eq!((conn.blocked, conn.retrying), (held, !held), "{tag}");
        assert_eq!(asked.lock().unwrap().as_slice(), if version < HOLD_BLOCK_VERSION { &[][..] } else { &["block"] }, "{tag}");
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await, "{tag}");
        // The retry watches a new start for 15 s before it ends.
        tokio::time::sleep(Duration::from_secs(17)).await;
        stop().await;
        daemon.disconnect().await.unwrap();
        assert!(!daemon.snapshot().await.conn.blocked, "{tag}");
        assert_eq!(asked.lock().unwrap().last(), Some(&"stop"), "{tag}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Another engine on the same folder, after one that ended without a word. The service answers Status with `status`,
/// and the requests that change something are listed.
async fn next_engine(dir: &std::path::Path, server: &Profile, kill: bool, status: vpn_svc::proto::Status) -> (Arc<Daemon>, Arc<std::sync::Mutex<Vec<&'static str>>>) {
    use vpn_svc::proto::Request;
    let cores = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cores");
    let daemon = Daemon::new(dir.to_path_buf(), vpn_core::xray::core::CoreStore::new(cores));
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let list = asked.clone();
    *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
        Request::Hello => Ok(serde_json::json!({ "version": vpn_svc::proto::PROTOCOL_VERSION, "build": "test", "elevated": true })),
        Request::Status => Ok(serde_json::to_value(&status).unwrap()),
        Request::Start { .. } => {
            list.lock().unwrap().push("start");
            Ok(serde_json::json!({ "verified_ms": 5 }))
        }
        Request::SetKillSwitch { kill_switch: Some(_) } => {
            list.lock().unwrap().push("block");
            Ok(serde_json::json!({ "blocking": true }))
        }
        Request::Hold => {
            list.lock().unwrap().push("hold");
            Ok(serde_json::json!({ "blocking": true }))
        }
        Request::Stop => {
            list.lock().unwrap().push("stop");
            Ok(serde_json::json!({ "blocking": false }))
        }
        _ => Ok(serde_json::json!({})),
    })));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = true;
        inner.settings.kill_switch = kill;
        inner.settings.auto_switch = false;
        inner.settings.connect_on_launch = "off".into();
        inner.settings.probe_url = "http://probe.test/generate_204".into();
        inner.profiles = vec![server.clone()];
    }
    daemon.start_up().await;
    (daemon, asked)
}

/// Next to another VPN the service refuses a start with the kill switch on, and leaves the session it has alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_start_keeps_the_session_the_service_still_runs() {
    use vpn_svc::proto::{KILL_SWITCH_OTHER_VPN, PROTOCOL_VERSION, Request};
    let (live, up) = server("live", "g", 5).await;
    let (other, _) = server("other", "h", 5).await;
    let (daemon, dir) = connected("refused", &[&live, &other]).await;
    daemon.disconnect().await.unwrap();
    let (refuses, runs, asked) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(std::sync::Mutex::new(Vec::new())));
    let (no, on_now, list) = (refuses.clone(), runs.clone(), asked.clone());
    *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
        Request::Hello => Ok(serde_json::json!({ "version": PROTOCOL_VERSION, "build": "test", "elevated": true })),
        Request::Status => Ok(serde_json::json!({ "phase": "running", "running": on_now.load(SeqCst) })),
        Request::Start { .. } if no.load(SeqCst) => Err(anyhow::anyhow!("{KILL_SWITCH_OTHER_VPN} (WireGuard)")),
        Request::Start { .. } => {
            on_now.store(true, SeqCst);
            Ok(serde_json::json!({ "verified_ms": 5 }))
        }
        Request::SwapServer { .. } => Err(anyhow::anyhow!("not here")),
        Request::SetKillSwitch { kill_switch: None } => {
            list.lock().unwrap().push("unblock");
            Ok(serde_json::json!({}))
        }
        Request::Hold => {
            on_now.store(false, SeqCst);
            Ok(serde_json::json!({ "blocking": true }))
        }
        Request::Stop => {
            on_now.store(false, SeqCst);
            list.lock().unwrap().push("stop");
            Ok(serde_json::json!({}))
        }
        _ => Ok(serde_json::json!({})),
    })));
    {
        let mut inner = daemon.inner.lock().await;
        (inner.settings.vpn_mode, inner.settings.kill_switch, inner.settings.auto_switch) = (true, true, false);
        inner.vpn_service = "ready";
    }
    assert!(daemon.connect_wait(live.id.clone(), true).await);
    refuses.store(true, SeqCst);
    up.store(false, SeqCst);
    let mut events = daemon.events.subscribe();
    for _ in 0..3 {
        daemon.recover_connection("after the network changed").await;
        assert_eq!(on(&daemon).await.as_deref(), Some("live"), "the window would say off while the service blocks");
    }
    // The pick of another server is refused too, and the old one stays.
    assert!(!daemon.connect_wait(other.id.clone(), false).await);
    assert_eq!(on(&daemon).await.as_deref(), Some("live"));
    assert!(daemon.vpn_retry().is_none());
    // A silent server is told after a look at the network, which takes a moment.
    let (mut told, end) = (Vec::new(), std::time::Instant::now() + Duration::from_secs(30));
    while !told.iter().any(|(k, _)| k == "server_down") && std::time::Instant::now() < end {
        tokio::time::sleep(Duration::from_secs(1)).await;
        while let Ok(e) = events.try_recv() {
            if let vpn_ipc::Event::Notice { kind: Some(k), kept, .. } = e {
                told.push((k, kept));
            }
        }
    }
    assert_eq!(told.iter().filter(|(k, _)| k == "server_down").count(), 1, "{told:?}");
    assert!(told.contains(&("vpn_failed".into(), Some("live".into()))), "{told:?}");
    // While the other VPN is there, nothing is tried at all. Once it's gone, the connection is checked again.
    let full = [vpn_core::full_vpn::FullVpn { adapter: "wg0".into(), label: None }];
    assert!(!daemon.note_held_up(Some(&full)).await);
    daemon.inner.lock().await.settings.auto_switch = true;
    daemon.recover_connection("after the network changed").await;
    daemon.after_miss("during a routine check", false).await;
    assert!(!std::iter::from_fn(|| events.try_recv().ok()).any(|e| matches!(e, vpn_ipc::Event::Notice { .. })));
    assert!(daemon.note_held_up(Some(&[])).await);
    // Both ways out lift the block.
    let mut settings = serde_json::to_value(daemon.inner.lock().await.settings.clone()).unwrap();
    settings["kill_switch"] = false.into();
    daemon.set_settings(settings).await.unwrap();
    daemon.disconnect().await.unwrap();
    assert_eq!(asked.lock().unwrap().iter().rev().take(2).rev().copied().collect::<Vec<_>>(), ["unblock", "stop"]);
    // A session this engine knows nothing about ends, and the window says that traffic is blocked.
    daemon.inner.lock().await.settings.kill_switch = true;
    runs.store(true, SeqCst);
    assert!(!daemon.connect_wait(live.id.clone(), false).await);
    let conn = daemon.snapshot().await.conn;
    assert!(conn.phase == vpn_ipc::ConnPhase::Off && conn.blocked && !runs.load(SeqCst));
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The service ends a session whose check after going live failed, also while TunRay already looks for another server.
#[tokio::test(flavor = "multi_thread")]
async fn vpn_mode_that_ends_after_going_live_is_always_told() {
    use vpn_svc::proto::{Event, QUICK_CHECK_FAILED, Status};
    let server = vpn_core::parse::parse_link("trojan://pw@192.0.2.1:443#live").unwrap();
    // A fault on this PC, and a server that went silent. Under the block neither needs a look at the network.
    for (error, blocking, kind) in [("VPN adapter did not come up", false, "vpn_failed"), ("no answer", true, "connect_failed")] {
        for (recovers, retries) in [(false, false), (true, false), (true, true)] {
            let dir = std::env::temp_dir().join(format!("tunray-told-{kind}-{recovers}-{retries}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(dir.join("cores")));
            *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(|_| Ok(serde_json::json!({})))));
            {
                let mut inner = daemon.inner.lock().await;
                (inner.settings.vpn_mode, inner.settings.kill_switch, inner.settings.auto_switch) = (true, blocking, false);
                inner.profiles = vec![server.clone()];
                inner.phase = vpn_ipc::ConnPhase::On;
                inner.vpn = Some((server.clone(), 1));
            }
            daemon.recovering.store(recovers, SeqCst);
            if retries {
                *daemon.vpn_retry.lock().unwrap() = Some(Default::default());
            }
            let mut events = daemon.events.subscribe();
            let status = Status { blocking, error: Some(format!("{QUICK_CHECK_FAILED}: {error}")), ..Default::default() };
            daemon.on_svc_event(Event::Status { status }).await;
            assert_eq!(on(&daemon).await, None);
            let told: Vec<String> = std::iter::from_fn(|| events.try_recv().ok())
                .filter_map(|e| match e {
                    vpn_ipc::Event::Notice { kind, .. } => kind,
                    _ => None,
                })
                .collect();
            // The loop that starts VPN mode again has said so already, and each of its tries only goes to the log.
            let expected: &[&str] = if retries { &[] } else { &[kind] };
            assert_eq!(told, expected, "recovers: {recovers}, retries: {retries}");
            drop(daemon);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Waits for the notes about VPN mode to be on disk, then drops the engine without its cleanup.
async fn crash(daemon: Arc<Daemon>) {
    let saves = std::mem::take(&mut *daemon.queued_saves.lock().unwrap());
    futures::future::join_all(saves).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_engine_brings_vpn_mode_back_after_a_crash() {
    use vpn_svc::proto::{Phase, Status};
    let blocking = Status { blocking: true, ..Default::default() };
    for (tag, kill, status) in [
        ("crash-open", false, Status::default()),
        ("crash-switch", true, Status::default()),
        ("crash-blocked", true, blocking),
        ("crash-running", true, Status { running: true, phase: Phase::Running, profile: Some("live".into()), ..Default::default() }),
    ] {
        let (live, up) = server("live", "g", 5).await;
        let (daemon, dir, ok, _) = lost_vpn(tag, &live, &up, true).await;
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await, "{tag}");
        crash(daemon).await;
        let (next, asked) = next_engine(&dir, &live, kill, status).await;
        assert!(comes_on(&next, 30).await, "{tag}");
        assert!(!next.snapshot().await.conn.gave_up, "{tag}");
        assert_eq!(asked.lock().unwrap().as_slice(), ["start"], "{tag}");
        next.disconnect().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_crash_in_the_same_sign_in_brings_vpn_mode_back() {
    for how in ["disconnect", "mode", "quit", "restart"] {
        let (live, up) = server("live", "g", 5).await;
        let (daemon, dir, ok, _) = lost_vpn(&format!("no-crash-{how}"), &live, &up, true).await;
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await, "{how}");
        match how {
            "disconnect" => daemon.disconnect().await.unwrap(),
            "mode" => daemon.set_vpn_mode(false).await.unwrap(),
            "quit" => daemon.cleanup().await,
            _ => {}
        }
        crash(daemon).await;
        let note = dir.join("vpn-on.json");
        let text = std::fs::read_to_string(&note).unwrap();
        if how == "restart" {
            let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
            v["login"] = "another".into();
            std::fs::write(&note, v.to_string()).unwrap();
        } else {
            assert_eq!(text, "null", "{how}");
        }
        let (next, asked) = next_engine(&dir, &live, false, Default::default()).await;
        assert!(!comes_on(&next, 8).await, "{how}");
        assert!(asked.lock().unwrap().is_empty() && !next.snapshot().await.conn.gave_up, "{how}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_keeps_crashing_stays_off() {
    use vpn_svc::proto::{Phase, Status};
    let running = Status { running: true, phase: Phase::Running, profile: Some("live".into()), ..Default::default() };
    for kill in [true, false] {
        let (live, up) = server("live", "g", 5).await;
        let (mut daemon, dir, ok, _) = lost_vpn(if kill { "crashes-blocked" } else { "crashes" }, &live, &up, true).await;
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await);
        for _ in 0..3 {
            crash(daemon).await;
            daemon = next_engine(&dir, &live, kill, running.clone()).await.0;
            assert!(comes_on(&daemon, 30).await);
        }
        // The fourth one, and two after it, which find the block and then a service that has dropped it.
        for (left, does) in [(running.clone(), if kill { "hold" } else { "stop" }), (Status { blocking: kill, ..Default::default() }, ""), (Status::default(), if kill { "block" } else { "" })] {
            crash(daemon).await;
            let (next, asked) = next_engine(&dir, &live, kill, left).await;
            assert!(!comes_on(&next, 6).await);
            let conn = next.snapshot().await.conn;
            assert_eq!((conn.gave_up, conn.blocked), (true, kill));
            assert_eq!(asked.lock().unwrap().join(" "), does);
            daemon = next;
        }
        // The user connects, and all is as before.
        daemon.user_connects().await;
        assert!(daemon.connect_wait(live.id.clone(), false).await);
        daemon.disconnect().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_dropped_link_is_looked_at_quickly_at_first() {
    let (mut at, mut looks) = (Duration::ZERO, Vec::new());
    while at < Duration::from_secs(7) {
        let (wait, limit) = super::link_look(at);
        assert!(limit <= if at < Duration::from_secs(2) { Duration::from_secs(1) } else { super::LINK_ASK });
        at += wait;
        looks.push(at.as_millis());
    }
    assert_eq!(looks, [200, 400, 600, 800, 1000, 1200, 1400, 1600, 1800, 2000, 4000, 6000, 8000]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_that_crashed_and_answers_late_gets_one_start() {
    use vpn_svc::proto::{PROTOCOL_VERSION, Phase, Request, Status};
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, _) = lost_vpn("svc-crash", &live, &up, true).await;
    ok.store(true, SeqCst);
    up.store(true, SeqCst);
    assert!(comes_on(&daemon, 60).await);
    tokio::time::sleep(Duration::from_secs(2)).await;
    daemon.set_blocked(false);
    let spent = daemon.patience().spent();
    // Nothing for three looks, then two while it comes up, then it runs without a session.
    let seen = Arc::new(std::sync::Mutex::new((0, Vec::new())));
    let (list, t0) = (seen.clone(), std::time::Instant::now());
    *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
        Request::Hello => Ok(serde_json::json!({ "version": PROTOCOL_VERSION, "build": "test", "elevated": true })),
        Request::Status => {
            let mut s = list.lock().unwrap();
            s.0 += 1;
            match s.0 {
                1..=3 => Err(anyhow::anyhow!("closed")),
                4..=5 => Ok(serde_json::to_value(Status { phase: Phase::Starting, ..Default::default() }).unwrap()),
                _ => Ok(serde_json::to_value(Status::default()).unwrap()),
            }
        }
        Request::Start { .. } => {
            list.lock().unwrap().1.push(t0.elapsed());
            Ok(serde_json::json!({ "verified_ms": 5 }))
        }
        _ => Ok(serde_json::json!({})),
    })));
    daemon.watch_dropped_link().await;
    // Only the running app works through the queue, so this does its part.
    let queued = daemon.inner.lock().await.queued.take();
    daemon.connect(queued.expect("asked for again at once"), false).await.unwrap();
    assert!(comes_on(&daemon, 10).await);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(on(&daemon).await.is_some());
    let starts = seen.lock().unwrap().1.clone();
    assert_eq!(starts.len(), 1, "{starts:?}");
    assert_eq!(daemon.patience().spent(), spent);
    // It was one of the three immediate restarts, however often the engine looked.
    assert!(daemon.starts_at_once() && daemon.starts_at_once() && !daemon.starts_at_once());
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// An engine that crashed long ago or was updated knows nothing of the block it finds.
#[tokio::test(flavor = "multi_thread")]
async fn a_block_left_behind_can_always_be_lifted() {
    for how in ["disconnect", "switch"] {
        let dir = std::env::temp_dir().join(format!("tunray-failover-left-{how}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (live, _) = server("live", "g", 5).await;
        let (daemon, asked) = next_engine(&dir, &live, true, vpn_svc::proto::Status { blocking: true, ..Default::default() }).await;
        let conn = daemon.snapshot().await.conn;
        assert!(conn.blocked && conn.gave_up, "{how}");
        if how == "disconnect" {
            daemon.disconnect().await.unwrap();
        } else {
            let mut settings = serde_json::to_value(&daemon.inner.lock().await.settings).unwrap();
            settings["kill_switch"] = false.into();
            daemon.set_settings(settings).await.unwrap();
        }
        assert_eq!(asked.lock().unwrap().as_slice(), ["stop"], "{how}");
        assert!(!daemon.snapshot().await.conn.blocked, "{how}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Waits until TunRay stops trying, and gives the kinds of the notices about it.
async fn stops_trying(daemon: &Daemon, events: &mut tokio::sync::broadcast::Receiver<vpn_ipc::Event>, within: u64) -> Vec<String> {
    let end = std::time::Instant::now() + Duration::from_secs(within);
    while !daemon.snapshot().await.conn.gave_up && std::time::Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut kinds = Vec::new();
    while let Ok(e) = events.try_recv() {
        if let vpn_ipc::Event::Notice { kind: Some(k), .. } = e
            && k.starts_with("gave_up")
        {
            kinds.push(k);
        }
    }
    kinds
}

#[tokio::test(flavor = "multi_thread")]
async fn tries_end_with_the_block_still_on() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, starts) = lost_vpn("gives-up-blocked", &live, &up, true).await;
    daemon.patience().limit = Some(Duration::from_secs(6));
    daemon.retry_vpn(true, live.id.clone());
    let mut events = daemon.events.subscribe();
    assert_eq!(stops_trying(&daemon, &mut events, 40).await, ["gave_up_blocked"]);
    let conn = daemon.snapshot().await.conn;
    assert!(conn.gave_up && conn.blocked && !conn.retrying);
    assert!(!daemon.is_idle().await, "the block would end with the engine");
    // Nothing starts by itself any more, though the server is back.
    ok.store(true, SeqCst);
    up.store(true, SeqCst);
    let before = starts.lock().unwrap().len();
    assert!(!comes_on(&daemon, 12).await);
    assert_eq!(starts.lock().unwrap().len(), before);
    daemon.user_connects().await;
    assert!(daemon.connect_wait(live.id.clone(), false).await);
    assert!(!daemon.snapshot().await.conn.gave_up);
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn tries_end_without_a_kill_switch() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, _, _) = lost_vpn("gives-up", &live, &up, false).await;
    daemon.patience().limit = Some(Duration::from_secs(6));
    let mut events = daemon.events.subscribe();
    assert_eq!(stops_trying(&daemon, &mut events, 60).await, ["gave_up"]);
    let conn = daemon.snapshot().await.conn;
    assert!(conn.gave_up && !conn.blocked && !conn.retrying && daemon.is_idle().await);
    daemon.disconnect().await.unwrap();
    assert!(!daemon.snapshot().await.conn.gave_up);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_ends_the_tries_without_a_word() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, _, _) = lost_vpn("ends-quietly", &live, &up, false).await;
    daemon.patience().limit = Some(Duration::from_secs(6));
    let mut events = daemon.events.subscribe();
    daemon.disconnect().await.unwrap();
    assert!(stops_trying(&daemon, &mut events, 10).await.is_empty());
    assert!(!daemon.snapshot().await.conn.gave_up);
    let _ = std::fs::remove_dir_all(&dir);
}

/// VPN mode stays on when its server goes silent, so apps have no internet until TunRay gives up.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_server_isnt_waited_for_without_end() {
    for kill in [true, false] {
        let dir = std::env::temp_dir().join(format!("tunray-failover-silent-{kill}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (live, up) = server("live", "g", 5).await;
        let (daemon, asked) = next_engine(&dir, &live, kill, Default::default()).await;
        assert!(daemon.connect_wait(live.id.clone(), false).await);
        daemon.inner.lock().await.settings.auto_switch = true;
        up.store(false, SeqCst);
        daemon.patience().limit = Some(Duration::from_secs(4));
        let mut events = daemon.events.subscribe();
        daemon.after_miss("during a routine check", false).await;
        assert!(on(&daemon).await.is_some(), "one miss isn't the end");
        let kind = if kill { "gave_up_blocked" } else { "gave_up" };
        assert_eq!(stops_trying(&daemon, &mut events, 30).await, [kind]);
        let conn = daemon.snapshot().await.conn;
        assert!(conn.gave_up && conn.blocked == kill && !conn.retrying);
        assert_eq!(on(&daemon).await, None);
        assert_eq!(asked.lock().unwrap().as_slice(), ["start", if kill { "hold" } else { "stop" }]);
        daemon.disconnect().await.unwrap();
        assert!(!daemon.snapshot().await.conn.blocked, "a disconnect lifts it");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_or_a_disconnect_ends_the_wait_for_a_silent_server() {
    for how in ["answer", "disconnect"] {
        let dir = std::env::temp_dir().join(format!("tunray-failover-silent-{how}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (live, _) = server("live", "g", 5).await;
        let (daemon, _) = next_engine(&dir, &live, true, Default::default()).await;
        assert!(daemon.connect_wait(live.id.clone(), false).await);
        daemon.patience().limit = Some(Duration::from_secs(4));
        daemon.server_is_silent().await;
        daemon.server_is_silent().await;
        if how == "answer" {
            daemon.server_answers();
        } else {
            daemon.disconnect().await.unwrap();
        }
        let mut events = daemon.events.subscribe();
        assert!(stops_trying(&daemon, &mut events, 12).await.is_empty(), "{how}");
        assert_eq!(on(&daemon).await.is_some(), how == "answer");
        daemon.disconnect().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Whether the tries of one outage run out within `secs`.
async fn runs_out(daemon: &Arc<Daemon>, secs: u64) -> bool {
    let out = tokio_util::sync::CancellationToken::new();
    tokio::select! {
        () = daemon.count_tries(&out) => {}
        () = out.cancelled() => {}
        () = tokio::time::sleep(Duration::from_secs(secs)) => {}
    }
    out.is_cancelled()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_good_connection_a_new_network_or_the_user_renews_the_tries() {
    let (live, _) = server("live", "g", 5).await;
    let (daemon, dir) = connected("patience", &[&live]).await;
    daemon.patience().limit = Some(Duration::from_secs(6));
    // The server came on and dropped again in between, which changes nothing.
    assert!(!runs_out(&daemon, 4).await);
    assert!(runs_out(&daemon, 5).await);
    // What the watcher calls after a network change or waking up.
    daemon.renew_patience();
    assert!(!runs_out(&daemon, 4).await);
    daemon.user_connects().await;
    assert!(!runs_out(&daemon, 4).await);
    // Without a network no time passes.
    daemon.unplugged.store(true, SeqCst);
    assert!(!runs_out(&daemon, 8).await);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn tries_after_a_stopping_core_end_too() {
    let (live, live_up) = server("live", "g", 20).await;
    let (daemon, dir) = connected("crashes-end", &[&live]).await;
    daemon.patience().limit = Some(Duration::from_secs(6));
    let mut events = daemon.events.subscribe();
    live_up.store(false, SeqCst);
    let core = daemon.inner.lock().await.session.as_ref().unwrap().handle();
    daemon.core_gave_up(&core, "Xray stopped 6 times in 60 s".into()).await;
    assert_eq!(stops_trying(&daemon, &mut events, 60).await, ["gave_up"]);
    live_up.store(true, SeqCst);
    assert!(!daemon.snapshot().await.conn.retrying && !comes_on(&daemon, 12).await);
    drop(daemon);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A daemon in VPN mode, whose service starts only while `ok`, after the network changed and the restart failed. Also
/// lists the servers started.
async fn lost_vpn(tag: &str, server: &Profile, up: &AtomicBool, kill: bool) -> (Arc<Daemon>, std::path::PathBuf, Arc<AtomicBool>, Arc<std::sync::Mutex<Vec<String>>>) {
    let (daemon, dir) = connected(tag, &[server]).await;
    let (ok, starts) = (Arc::new(AtomicBool::new(true)), Arc::new(std::sync::Mutex::new(Vec::new())));
    let (works, list) = (ok.clone(), starts.clone());
    *daemon.svc.lock().await = Some(Arc::new(crate::vpnsvc::SvcLink::fake(move |req| match req {
        vpn_svc::proto::Request::Start { profile, .. } => {
            list.lock().unwrap().push(profile.id.clone());
            if works.load(SeqCst) { Ok(serde_json::json!({ "verified_ms": 5 })) } else { Err(anyhow::anyhow!("The server did not answer through Xray")) }
        }
        vpn_svc::proto::Request::Hello => Ok(serde_json::json!({ "version": vpn_svc::proto::PROTOCOL_VERSION, "build": "test", "elevated": true })),
        vpn_svc::proto::Request::SwapServer { .. } => Err(anyhow::anyhow!("not here")),
        _ => Ok(serde_json::json!({})),
    })));
    {
        let mut inner = daemon.inner.lock().await;
        inner.settings.vpn_mode = true;
        inner.settings.kill_switch = kill;
        inner.settings.auto_switch = false;
        inner.vpn_service = "ready";
    }
    assert!(daemon.connect_wait(server.id.clone(), true).await);
    assert!(daemon.inner.lock().await.vpn.is_some());
    ok.store(false, SeqCst);
    up.store(false, SeqCst);
    daemon.set_blocked(kill);
    daemon.recover_connection("after the network changed").await;
    assert_eq!(on(&daemon).await, None);
    (daemon, dir, ok, starts)
}

async fn comes_on(daemon: &Daemon, within: u64) -> bool {
    let end = std::time::Instant::now() + Duration::from_secs(within);
    while std::time::Instant::now() < end {
        if on(daemon).await.is_some() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

#[tokio::test(flavor = "multi_thread")]
async fn vpn_mode_comes_back_when_the_internet_returns_late() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, starts) = lost_vpn("late", &live, &up, false).await;
    assert!(!daemon.is_idle().await, "the engine still has to reconnect");
    let before = starts.lock().unwrap().len();
    // A start takes apps offline for a moment, so none runs while the server doesn't answer.
    assert!(!comes_on(&daemon, 5).await);
    assert_eq!(starts.lock().unwrap().len(), before);
    ok.store(true, SeqCst);
    up.store(true, SeqCst);
    assert!(comes_on(&daemon, 40).await, "VPN mode stayed off");
    daemon.disconnect().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_ends_the_vpn_retries() {
    let (live, up) = server("live", "g", 5).await;
    let (daemon, dir, ok, starts) = lost_vpn("ends", &live, &up, false).await;
    let before = starts.lock().unwrap().len();
    assert!(daemon.snapshot().await.conn.retrying && !daemon.is_idle().await);
    daemon.disconnect().await.unwrap();
    assert!(!daemon.snapshot().await.conn.retrying && daemon.is_idle().await);
    ok.store(true, SeqCst);
    up.store(true, SeqCst);
    assert!(!comes_on(&daemon, 16).await);
    assert_eq!(starts.lock().unwrap().len(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

// Connecting to another server, with or without a Disconnect first, leaves no old retry loop in the way of new ones.
#[tokio::test(flavor = "multi_thread")]
async fn new_vpn_retries_start_while_old_ones_still_wait() {
    for (tag, removed, stop, kill) in [("again1", true, true, false), ("again2", false, true, false), ("again3", false, false, false), ("again4", false, true, true)] {
        let (old, old_up) = server("old", "g", 5).await;
        let (new, new_up) = server("new", "g", 5).await;
        let (daemon, dir, ok, starts) = lost_vpn(tag, &old, &old_up, kill).await;
        // Long enough for the old retries to be in one of their longer waits.
        tokio::time::sleep(Duration::from_secs(16)).await;
        if stop {
            daemon.disconnect().await.unwrap();
        }
        daemon.set_blocked(false);
        starts.lock().unwrap().clear();
        ok.store(true, SeqCst);
        daemon.inner.lock().await.profiles.push(new.clone());
        daemon.user_connects().await;
        assert!(daemon.connect_wait(new.id.clone(), true).await);
        if removed {
            daemon.inner.lock().await.profiles.retain(|p| p.id != old.id);
        }
        ok.store(false, SeqCst);
        new_up.store(false, SeqCst);
        daemon.set_blocked(kill);
        daemon.recover_connection("after the network changed").await;
        assert_eq!(on(&daemon).await, None);
        ok.store(true, SeqCst);
        old_up.store(true, SeqCst);
        new_up.store(true, SeqCst);
        let back = comes_on(&daemon, 60).await;
        assert!(back, "VPN mode stayed off, {tag}");
        assert_eq!(daemon.inner.lock().await.vpn.as_ref().map(|(p, _)| p.id.clone()), Some(new.id.clone()), "{tag}");
        assert!(starts.lock().unwrap().iter().all(|id| *id == new.id), "the old server was started again, {tag}");
        daemon.disconnect().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Another program can end the session in the service, which lifts the kill switch's block too.
#[tokio::test(flavor = "multi_thread")]
async fn vpn_mode_comes_back_after_it_ends_by_itself() {
    for (tag, kill) in [("ended1", true), ("ended2", false)] {
        let (live, up) = server("live", "g", 5).await;
        let (daemon, dir, ok, starts) = lost_vpn(tag, &live, &up, kill).await;
        ok.store(true, SeqCst);
        up.store(true, SeqCst);
        assert!(comes_on(&daemon, 60).await);
        daemon.set_blocked(false);
        // The retries that brought it back have to be over.
        tokio::time::sleep(Duration::from_secs(17)).await;
        starts.lock().unwrap().clear();
        daemon.on_svc_event(vpn_svc::proto::Event::Status { status: Default::default() }).await;
        if kill {
            // Asked for at once. Only the running app works through the queue, so this does its part.
            let queued = daemon.inner.lock().await.queued.take();
            assert_eq!(queued.as_ref(), Some(&live.id));
            assert!(!daemon.snapshot().await.conn.retrying);
            daemon.connect(live.id.clone(), false).await.unwrap();
        }
        let end = std::time::Instant::now() + Duration::from_secs(30);
        while starts.lock().unwrap().is_empty() && std::time::Instant::now() < end {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(starts.lock().unwrap().first(), Some(&live.id), "kill switch: {kill}");
        assert!(comes_on(&daemon, 30).await, "kill switch: {kill}");
        daemon.disconnect().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
