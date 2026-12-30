// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! How a core start is judged ready or failed. The `vpn_0nn` ids match docs/audit/test-suite.md.
//! Most cases use examples/fake_xray.rs, which acts out a slow, stuck or crashing start on cue.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vpn_core::xray::core::CoreStore;
use vpn_core::xray::process::{CoreEvent, Supervisor, SupervisorOptions, free_ports};

fn fake_xray() -> PathBuf {
    // `cargo test` builds the examples into <profile>/examples. A filtered run (`--test startup`) does not, so
    // docs/audit/run-suite.ps1 builds them first. How deep this test sits below <profile> depends on the cargo version.
    let name = if cfg!(windows) { "examples/fake_xray.exe" } else { "examples/fake_xray" };
    let test = std::env::current_exe().unwrap();
    let bin = test.ancestors().map(|dir| dir.join(name)).find(|bin| bin.exists());
    bin.expect("fake_xray is missing: run `cargo build -p vpn-core --examples` first")
}

fn real_xray() -> Option<PathBuf> {
    match CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")).active_binary() {
        Ok((_, b)) => Some(b),
        Err(e) => {
            eprintln!("skipping: no pinned Xray core ({e:#})");
            None
        }
    }
}

fn fake_config(port: u16, fake: Value) -> Value {
    json!({ "inbounds": [{ "tag": "in-socks", "listen": "127.0.0.1", "port": port, "protocol": "socks" }], "fake": fake })
}

async fn start(bin: PathBuf, config: Value, port: u16) -> (anyhow::Result<Supervisor>, Duration) {
    let t0 = Instant::now();
    let r = Supervisor::start(bin, config, SupervisorOptions { ready_port: Some(port), ..Default::default() }).await;
    (r, t0.elapsed())
}

fn error_text(r: anyhow::Result<Supervisor>) -> String {
    match r {
        Ok(_) => panic!("the start was expected to fail"),
        Err(e) => format!("{e:#}"),
    }
}

/// The reported bug: in VPN mode Xray starts its inbounds one after another in no fixed order, and its TUN setup
/// retries for up to 15 s while Windows readies the adapter. A healthy core must not be failed while it does that.
#[tokio::test]
async fn vpn_001_a_core_still_setting_up_its_tun_is_not_failed_at_8_s() {
    let port = free_ports(1).unwrap()[0];
    let (r, took) = start(fake_xray(), fake_config(port, json!({ "retries": 10, "interval_ms": 1000, "then": "listen" })), port).await;
    match r {
        Ok(s) => s.stop().await,
        Err(e) => panic!("failed after {} ms: {e:#}", took.as_millis()),
    }
}

/// A core that quits while starting: the error carries what it printed, not only its exit code.
#[tokio::test]
async fn vpn_002_a_core_that_exits_says_why() {
    let port = free_ports(1).unwrap()[0];
    let why = "Failed to start: app/proxyman/inbound: failed to listen TCP on 64067 > bind: Only one usage of each socket address is normally permitted.";
    let (r, _) = start(fake_xray(), fake_config(port, json!({ "say": why, "then": "exit" })), port).await;
    let text = error_text(r);
    assert!(text.contains("Xray stopped while starting"), "{text}");
    assert!(text.contains("Only one usage of each socket address"), "Xray's own reason is missing: {text}");
}

/// A core that stays up without listening: the timeout error carries the last thing it printed.
#[tokio::test]
async fn vpn_003_a_stuck_core_shows_its_last_error() {
    let port = free_ports(1).unwrap()[0];
    let why = "2026/12/05 00:00:00.000000 [Error] proxy/tun: unable to set routes > The parameter is incorrect.";
    let (r, took) = start(fake_xray(), fake_config(port, json!({ "say": why, "then": "hang" })), port).await;
    let text = error_text(r);
    assert!(text.contains("did not open port"), "{text}");
    assert!(text.contains("unable to set routes"), "Xray's own error is missing: {text}");
    assert!(took < Duration::from_secs(12), "took {} ms", took.as_millis());
}

/// Waiting on TUN retries has an end even if the core never gives up on its own.
#[tokio::test]
async fn vpn_004_endless_tun_retries_still_end() {
    let port = free_ports(1).unwrap()[0];
    let (r, took) = start(fake_xray(), fake_config(port, json!({ "retries": 60, "interval_ms": 1000, "then": "hang" })), port).await;
    let text = error_text(r);
    assert!(text.contains("did not open port"), "{text}");
    assert!(took < Duration::from_secs(30), "took {} ms", took.as_millis());
}

/// The port picked for Xray was taken by another app before Xray could bind it (the pick releases the port first).
/// The other app answering on that port must not count as Xray being ready.
#[tokio::test]
async fn vpn_005_a_port_held_by_another_app_is_not_taken_for_xray() {
    let Some(bin) = real_xray() else { return };
    let squatter = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = squatter.local_addr().unwrap().port();
    let config = json!({
        "log": { "loglevel": "warning" },
        "inbounds": [{ "tag": "in-socks", "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "auth": "noauth" } }],
        "outbounds": [{ "protocol": "freedom" }],
    });
    let (r, _) = start(bin, config, port).await;
    let text = error_text(r);
    assert!(text.contains("Xray stopped while starting"), "{text}");
    drop(squatter);
}

/// Regression guard: a plain core on a free port starts well inside the limit.
#[tokio::test]
async fn vpn_006_a_normal_core_starts() {
    let Some(bin) = real_xray() else { return };
    let port = free_ports(1).unwrap()[0];
    let config = json!({
        "log": { "loglevel": "warning" },
        "inbounds": [{ "tag": "in-socks", "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "auth": "noauth" } }],
        "outbounds": [{ "protocol": "freedom" }],
    });
    let (r, took) = start(bin, config, port).await;
    match r {
        Ok(s) => s.stop().await,
        Err(e) => panic!("{e:#}"),
    }
    assert!(took < Duration::from_secs(3), "took {} ms", took.as_millis());
}

/// Xray's access log names the sites people visit. It must never be copied into an error message.
#[tokio::test]
async fn vpn_007_access_log_lines_stay_out_of_errors() {
    let port = free_ports(1).unwrap()[0];
    let visit = "2026/12/05 00:00:00.000000 from 127.0.0.1:50000 accepted tcp:private-site.example:443 [in-socks >> proxy]";
    let (r, _) = start(fake_xray(), fake_config(port, json!({ "say": visit, "then": "exit" })), port).await;
    let text = error_text(r);
    assert!(!text.contains("private-site.example"), "{text}");
}

#[cfg(windows)]
/// A core that dies after it was judged ready is restarted by the supervisor, not left dead.
#[tokio::test]
async fn vpn_008_a_core_killed_after_start_is_restarted() {
    let Some(bin) = real_xray() else { return };
    let port = free_ports(1).unwrap()[0];
    let config = json!({
        "log": { "loglevel": "warning" },
        "inbounds": [{ "tag": "in-socks", "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "auth": "noauth" } }],
        "outbounds": [{ "protocol": "freedom" }],
    });
    let (r, _) = start(bin, config, port).await;
    let s = r.unwrap();
    let first = *s.pid.borrow();
    let (kill, args) = if cfg!(windows) { ("taskkill", ["/F", "/PID"].as_slice()) } else { ("kill", ["-9"].as_slice()) };
    let killed = std::process::Command::new(kill).args(args).arg(first.to_string()).output().unwrap();
    assert!(killed.status.success(), "the test could not end Xray");
    let mut pid = s.pid.clone();
    let t0 = Instant::now();
    while (*pid.borrow() == first || !*s.running.borrow()) && t0.elapsed() < Duration::from_secs(10) {
        let _ = tokio::time::timeout(Duration::from_millis(200), pid.changed()).await;
    }
    assert_ne!(*s.pid.borrow(), first, "no new Xray after the first was killed");
    assert!(
        tokio::time::timeout(Duration::from_secs(5), async {
            while tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .is_ok()
    );
    s.stop().await;
}

/// Wintun writes its failures to stderr without Xray's log levels. A TUN that hangs on one must still say so.
#[tokio::test]
async fn vpn_009_wintun_errors_on_stderr_are_kept() {
    let port = free_ports(1).unwrap()[0];
    let why = "Failed to take device installation mutex: Access is denied. (Code 0x00000005)";
    let (r, _) = start(fake_xray(), fake_config(port, json!({ "say_stderr": why, "then": "hang" })), port).await;
    let text = error_text(r);
    assert!(text.contains("did not open port"), "{text}");
    assert!(text.contains("device installation mutex"), "Wintun's error is missing: {text}");
}

/// A marker file for `once_file`, so the first run and the restarts of a fake core can act differently.
fn once_marker(name: &str) -> String {
    let path = std::env::temp_dir().join(format!("tunray-fake-xray-{name}-{}-{}", std::process::id(), free_ports(1).unwrap()[0]));
    let _ = std::fs::remove_file(&path);
    path.to_string_lossy().into_owned()
}

/// Collects the supervisor's events until it gives up or the time runs out.
async fn events_until_gave_up(rx: &mut tokio::sync::broadcast::Receiver<CoreEvent>, limit: Duration) -> Vec<CoreEvent> {
    let mut seen = Vec::new();
    let _ = tokio::time::timeout(limit, async {
        loop {
            match rx.recv().await {
                Ok(CoreEvent::Log(_)) => {}
                Ok(e) => {
                    let done = matches!(e, CoreEvent::GaveUp { .. });
                    seen.push(e);
                    if done {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            }
        }
    })
    .await;
    seen
}

/// Audit risk R7: a restart that never gets its port up must not be reported as Started. Each failed restart counts
/// as another attempt, so the supervisor gives up after max_restarts.
#[tokio::test]
async fn vpn_010_a_restart_that_never_opens_its_port_is_not_started() {
    let port = free_ports(1).unwrap()[0];
    let marker = once_marker("vpn010");
    let config = fake_config(port, json!({ "then": "listen", "listen_ms": 300, "once_file": marker, "after": { "then": "exit" } }));
    let opts = SupervisorOptions { ready_port: Some(port), max_restarts: 2, ..Default::default() };
    let s = Supervisor::start(fake_xray(), config, opts).await.expect("the first start listens");
    let mut rx = s.events.subscribe();
    let seen = events_until_gave_up(&mut rx, Duration::from_secs(30)).await;
    let _ = std::fs::remove_file(&marker);
    assert!(!seen.iter().any(|e| matches!(e, CoreEvent::Started { .. })), "a failed restart was reported as started: {seen:?}");
    let attempts: Vec<(u32, bool)> = seen.iter().filter_map(|e| if let CoreEvent::Exited { attempt, restarting, .. } = e { Some((*attempt, *restarting)) } else { None }).collect();
    assert_eq!(attempts, vec![(1, true), (2, true), (3, false)], "{seen:?}");
    match seen.last() {
        Some(CoreEvent::GaveUp { reason }) => assert!(reason.contains("The last restart failed") && reason.contains("Xray stopped while starting"), "{reason}"),
        other => panic!("no GaveUp: {other:?}"),
    }
    assert!(!*s.running.borrow());
    s.stop().await;
}

/// A restart that opens its port late reports Started only once the port is Xray's, and the core counts as running.
#[tokio::test]
async fn vpn_011_a_restart_reports_started_only_once_its_port_is_up() {
    let port = free_ports(1).unwrap()[0];
    let marker = once_marker("vpn011");
    // The first core crashes after 300 ms. Its restart waits 1.5 s before it listens, and then stays up.
    let config = fake_config(port, json!({ "then": "listen", "listen_ms": 300, "once_file": marker, "after": { "delay_ms": 1500, "listen_ms": null } }));
    let s = Supervisor::start(fake_xray(), config, SupervisorOptions { ready_port: Some(port), ..Default::default() }).await.expect("the first start listens");
    let first = *s.pid.borrow();
    let mut rx = s.events.subscribe();
    let started = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            match rx.recv().await {
                Ok(CoreEvent::Started { pid }) => return pid,
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(e) => panic!("{e}"),
            }
        }
    })
    .await
    .expect("the restart was never reported");
    let _ = std::fs::remove_file(&marker);
    assert_ne!(started, first);
    assert!(*s.running.borrow());
    // The port must answer at the moment Started arrives, not some time later.
    let probe = tokio::time::timeout(Duration::from_millis(500), tokio::net::TcpStream::connect(("127.0.0.1", port))).await;
    assert!(matches!(probe, Ok(Ok(_))), "Started went out before the port was open");
    s.stop().await;
}
