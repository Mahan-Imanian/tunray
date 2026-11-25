//! Live VPN-mode test, run elevated and hidden. A dead-man switch ends it on its own: the test stops
//! when the heartbeat file goes stale (the caller only refreshes it while the internet works through
//! the tunnel), when `control` says "stop" or "crash", or at the time limit. Afterwards it restores
//! the journal as a fresh start would and checks that nothing is left behind.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use vpn_core::journal::{Journal, SystemOps, WindowsOps};
use vpn_core::model::Profile;
use vpn_core::netenv;
use vpn_core::xray::config::{Credentials, LocalInbound, TunOptions, tun_config};
use vpn_core::xray::core::CoreStore;
use vpn_core::xray::process;

const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(60);

fn route_lines() -> Vec<String> {
    let out = std::process::Command::new("route").arg("print").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    // Interface metrics and the interface list change on their own; keep only route rows.
    out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| l.starts_with(|c: char| c.is_ascii_digit() || c == ':') && l.split(' ').count() >= 4).collect()
}

fn physical(adapters: &[netenv::Adapter]) -> Vec<netenv::Adapter> {
    adapters.iter().filter(|a| a.up && (a.if_type == 71 || a.if_type == 6) && !netenv::is_tunnel(a)).cloned().collect()
}

fn age(path: &Path) -> Duration {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).unwrap_or(Duration::MAX)
}

/// Never fails silently: the window is hidden, so any error goes into the report.
pub async fn run(cores: &CoreStore, p: &Profile, minutes: u64, dir: &Path, allow_chain: bool) -> Result<()> {
    if let Err(e) = run_inner(cores, p, minutes, dir, allow_chain).await {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("report.json"), serde_json::to_vec_pretty(&json!({ "server": p.name, "result": format!("error: {e:#}") }))?);
        let _ = std::fs::write(dir.join("status"), "done");
    }
    Ok(())
}

async fn run_inner(cores: &CoreStore, p: &Profile, minutes: u64, dir: &Path, allow_chain: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let log_path = dir.join("log.txt");
    let log = |m: &str| {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = writeln!(f, "{} {m}", SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
        }
    };
    let status = |s: &str| {
        let _ = std::fs::write(dir.join("status"), s);
    };
    let mut report = serde_json::Map::new();
    let finish = |report: &serde_json::Map<String, Value>| {
        let _ = std::fs::write(dir.join("report.json"), serde_json::to_vec_pretty(report).unwrap_or_default());
    };
    status("starting");
    report.insert("server".into(), json!(p.name));

    if !netenv::is_elevated() {
        report.insert("result".into(), json!("refused: not running as administrator"));
        finish(&report);
        status("done");
        return Ok(());
    }
    let (version, bin) = cores.active_binary()?;
    cores.verify_wintun(&version)?;
    let adapters = netenv::adapters()?;
    let blocking = netenv::scan(false).into_iter().filter(|c| c.blocks_tun).count();
    let chain = if blocking > 0 {
        match netenv::chain_adapter(&adapters).filter(|_| allow_chain) {
            Some(a) => Some(a),
            None => {
                report.insert("result".into(), json!("refused: another VPN is active (pass --chain to try chaining through it)"));
                finish(&report);
                status("done");
                return Ok(());
            }
        }
    } else {
        None
    };
    report.insert("chained_through".into(), json!(chain.as_ref().map(|a| a.name.clone())));
    let mut phys = physical(&adapters);
    phys.extend(chain.clone());
    let used: Vec<_> = adapters.iter().flat_map(|a| a.ipv4.clone()).collect();
    let subnet = netenv::pick_tun_subnet(&used).context("no free subnet")?;
    let routes_before = route_lines();

    let ops = WindowsOps;
    let journal = Journal::new(vpn_core::paths::data_dir().join("vpn.journal.json"));
    let mut whs_before = Vec::new();
    for a in &phys {
        for v6 in [false, true] {
            if let Ok(v) = ops.weak_host_send(a.luid, v6) {
                journal.remember_weak_host_send(&ops, a.luid, v6)?;
                whs_before.push((a.luid, v6, v));
            }
        }
    }
    report.insert("physical_adapters".into(), json!(phys.iter().map(|a| a.name.clone()).collect::<Vec<_>>()));
    report.insert("subnet".into(), json!(format!("{}/{}", subnet.0, subnet.1)));

    let ports = process::free_ports(2)?;
    let local = LocalInbound { socks_port: ports[0], http_port: ports[1], creds: Credentials::random(), system_port: None, allow_lan: false, auth: true };
    let cfg = tun_config(p, &local, &TunOptions { subnet, block_leaks: chain.is_none(), outbound_interface: chain.as_ref().map(|a| a.name.clone()), ..Default::default() })?;
    let _ = std::fs::write(dir.join("heartbeat"), b"start");
    let started = Instant::now();
    let mut child = process::spawn(&bin, &cfg).await?;
    for pipe in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
        .into_iter()
        .flatten()
    {
        let path = log_path.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                    let _ = writeln!(f, "xray: {l}");
                }
            }
        });
    }

    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    let probe = match process::wait_port(local.socks_port, Duration::from_secs(10)).await {
        Ok(()) => vpn_core::connect::verify_through(&socks, vpn_core::tester::DEFAULT_PROBE, Duration::from_secs(8)).await.map_err(|e| format!("{e:#}")),
        Err(e) => Err(format!("{e:#}")),
    };
    report.insert("server_probe_ms".into(), json!(probe.clone().ok()));
    if let Err(e) = &probe {
        report.insert("server_probe_error".into(), json!(e));
    }

    let mut tun_up = None;
    for _ in 0..30 {
        if let Some(a) = netenv::adapters().unwrap_or_default().into_iter().find(|a| a.name == netenv::OWN_ADAPTER && a.up) {
            tun_up = Some(a);
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    report.insert("tun_adapter_up".into(), json!(tun_up.is_some()));
    report.insert("routes_added".into(), json!(route_lines().into_iter().filter(|l| !routes_before.contains(l)).collect::<Vec<_>>()));
    log(&format!("running; tun up: {}", tun_up.is_some()));
    status(if tun_up.is_some() && probe.is_ok() { "running" } else { "degraded" });

    let limit = Duration::from_secs(minutes * 60);
    let reason = loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if let Ok(Some(code)) = child.try_wait() {
            break format!("xray exited ({code})");
        }
        let control = std::fs::read_to_string(dir.join("control")).unwrap_or_default();
        match control.trim() {
            "stop" => break "stopped on request".into(),
            "crash" => break "crash simulated".into(),
            _ => {}
        }
        if started.elapsed() > Duration::from_secs(20) && age(&dir.join("heartbeat")) > HEARTBEAT_TIMEOUT {
            break "heartbeat lost: internet through the tunnel stopped, so the test ended itself".into();
        }
        if started.elapsed() > limit {
            break "time limit reached".into();
        }
    };
    log(&format!("ending: {reason}"));
    status("stopping");
    // Killing Xray is the hard case: it can't run its own clean-up, so the journal has to.
    let _ = child.kill().await;
    report.insert("ended_because".into(), json!(reason));
    report.insert("ran_seconds".into(), json!(started.elapsed().as_secs()));
    tokio::time::sleep(Duration::from_secs(2)).await;

    let whs_mid: Vec<_> = whs_before.iter().map(|(l, v6, _)| ops.weak_host_send(*l, *v6).ok()).collect();
    let restored = journal.restore(&ops)?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let after = netenv::adapters().unwrap_or_default();
    let whs_ok = whs_before.iter().all(|(l, v6, v)| ops.weak_host_send(*l, *v6).ok() == Some(*v));
    let routes_after = route_lines();
    report.insert("weak_host_send_after_kill".into(), json!(whs_mid));
    report.insert("journal_restored".into(), json!(restored.len()));
    report.insert("weak_host_send_restored".into(), json!(whs_ok));
    report.insert("tun_adapter_gone".into(), json!(!after.iter().any(|a| a.name == netenv::OWN_ADAPTER && a.up)));
    report.insert("routes_left_behind".into(), json!(routes_after.iter().filter(|l| !routes_before.contains(l)).collect::<Vec<_>>()));
    report.insert("routes_missing".into(), json!(routes_before.iter().filter(|l| !routes_after.contains(l)).collect::<Vec<_>>()));
    report.insert("physical_still_up".into(), json!(phys.iter().all(|p| after.iter().any(|a| a.luid == p.luid && a.up))));
    finish(&report);
    status("done");
    Ok(())
}
