// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;
use std::time::Duration;

mod direct;
mod svc;
mod tuntest;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use vpn_core::Profile;
use vpn_core::connect;
use vpn_core::parse::{fetch_subscription, import_text};
use vpn_core::tester::{self, CancellationToken, Outcome, TestOptions};
use vpn_core::xray::core::{CoreStore, version_of};
use vpn_core::xray::process::CoreEvent;

#[derive(Parser)]
#[command(name = "vpnctl", about = "Engine control for TunRay: import, test and connect through Xray")]
struct Cli {
    #[arg(long, global = true, help = "Profile store file")]
    store: Option<PathBuf>,
    #[arg(long, global = true, help = "Folder that holds pinned Xray cores")]
    cores: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    #[command(about = "Import links, a subscription file or a subscription URL")]
    Import {
        source: String,
        #[arg(long, help = "Fetch through this proxy, for example http://127.0.0.1:10808")]
        proxy: Option<String>,
        #[arg(long, help = "Add to the store instead of replacing it")]
        append: bool,
    },
    #[command(about = "List imported servers")]
    List,
    #[command(about = "Test every server: real delay through Xray, or TCP ping")]
    Test {
        #[arg(long)]
        ping: bool,
        #[arg(short = 'j', long, default_value_t = 16)]
        concurrency: usize,
        #[arg(long, default_value_t = 6)]
        timeout: u64,
        #[arg(long, help = "Test address, for example http://bench.test:18080/generate_204")]
        url: Option<String>,
    },
    #[command(about = "Download speed through servers, one at a time")]
    Speed {
        #[arg(help = "Server numbers or names; every server when left out")]
        targets: Vec<String>,
        #[arg(long, default_value_t = 10, help = "Megabytes to download at most")]
        mb: u64,
        #[arg(long, default_value_t = 10, help = "Seconds a download may take")]
        secs: u64,
        #[arg(long, help = "Download address; {bytes} becomes the size")]
        url: Option<String>,
    },
    #[command(about = "Connect to a server by number or name, or `fastest`")]
    Connect {
        target: String,
        #[arg(long, help = "Fixed local SOCKS port (HTTP uses the next one)")]
        port: Option<u16>,
        #[arg(long, help = "Test address used to pick and verify the server")]
        url: Option<String>,
    },
    #[command(about = "Show and verify the pinned Xray core")]
    Core,
    /// Live VPN-mode test, run elevated; ends itself when the heartbeat file in --dir goes stale
    TunTest {
        target: String,
        #[arg(long, default_value_t = 15)]
        minutes: u64,
        #[arg(long)]
        dir: PathBuf,
        /// Chain through another active VPN instead of refusing. Hotspot Shield drops its tunnel when this is tried.
        #[arg(long)]
        chain: bool,
    },
    /// Show network adapters, conflicting VPN or proxy apps, and the subnet TUN would use (read-only)
    Env,
    /// Let apps reach one server outside VPN mode for a few minutes, past the kill switch, to test it on your own line
    DirectTest {
        #[command(subcommand)]
        cmd: direct::DirectCmd,
    },
    /// Talk to the VPN-mode service (vpn-svc) over its pipe
    Svc {
        #[command(subcommand)]
        cmd: svc::SvcCmd,
        /// Trust a pipe owned by the current user (only for `vpn-svc run-console` without admin rights)
        #[arg(long)]
        any_owner: bool,
    },
    #[command(about = "Print the generated Xray config for a server, with secrets masked")]
    Config {
        target: String,
        #[arg(long, help = "Write the full, unmasked config to this file instead of printing it")]
        out: Option<PathBuf>,
        #[arg(long, help = "Generate the VPN-mode (TUN) config and have Xray validate it; nothing is started")]
        tun: bool,
    },
}

fn data_dir() -> PathBuf {
    vpn_core::paths::data_dir()
}

fn load(store: &PathBuf) -> Result<Vec<Profile>> {
    let bytes = std::fs::read(store).with_context(|| format!("no servers yet; run `vpnctl import` first ({})", store.display()))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn save(store: &PathBuf, profiles: &[Profile]) -> Result<()> {
    if let Some(dir) = store.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = store.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(profiles)?)?;
    std::fs::rename(tmp, store)?;
    Ok(())
}

fn pick<'a>(profiles: &'a [Profile], target: &str) -> Result<&'a Profile> {
    if let Ok(n) = target.parse::<usize>() {
        return profiles.get(n.wrapping_sub(1)).with_context(|| format!("there is no server number {n}"));
    }
    let t = target.to_lowercase();
    profiles.iter().find(|p| p.name.to_lowercase() == t).or_else(|| profiles.iter().find(|p| p.name.to_lowercase().contains(&t))).with_context(|| format!("no server matches `{target}`"))
}

fn describe(o: &Outcome) -> String {
    match o {
        Outcome::Ok { ms } => format!("{ms} ms"),
        Outcome::Reachable { ms } => format!("reachable, {ms} ms (not through a tunnel)"),
        Outcome::Failed { reason } => format!("failed: {reason}"),
        Outcome::Unsupported { reason } => format!("skipped: {reason}"),
        Outcome::Cancelled => "cancelled".into(),
    }
}

async fn run_tests(bin: &std::path::Path, profiles: &[Profile], ping: bool, opts: &TestOptions) -> Result<Vec<tester::TestResult>> {
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            eprintln!("\nStopping the test, keeping the results so far…");
            c2.cancel();
        }
    });
    let total = profiles.len();
    let mut done = 0usize;
    let started = std::time::Instant::now();
    let mut progress = |r: &tester::TestResult| {
        done += 1;
        let name = profiles.iter().find(|p| p.id == r.id).map(|p| p.name.as_str()).unwrap_or("?");
        let eta = if done > 1 { (started.elapsed().as_secs_f32() / done as f32 * (total - done) as f32).round() as u32 } else { 0 };
        eprintln!("[{done:>3}/{total}] {name:<32} {}{}", describe(&r.outcome), if done < total && done > 1 { format!("   ~{eta}s left") } else { String::new() });
    };
    if ping { Ok(tester::tcp_ping_all(profiles, opts, &cancel, &mut progress).await) } else { tester::real_delay_all(bin, profiles, opts, &cancel, &mut progress).await }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(std::env::var("VPN_LOG").unwrap_or_else(|_| "warn".into())).with_writer(std::io::stderr).init();
    let cli = Cli::parse();
    let store = cli.store.unwrap_or_else(|| data_dir().join("profiles.json"));
    let cores = CoreStore::new(cli.cores.unwrap_or_else(|| {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
        [exe_dir.join("cores"), exe_dir.join("../../cores"), PathBuf::from("cores")].into_iter().find(|p| p.exists()).unwrap_or_else(|| PathBuf::from("cores"))
    }));

    match cli.cmd {
        Cmd::Import { source, proxy, append } => {
            let text = if source.starts_with("http://") || source.starts_with("https://") {
                fetch_subscription(&source, proxy.as_deref()).await.context("downloading the subscription")?
            } else if std::path::Path::new(&source).exists() {
                std::fs::read_to_string(&source)?
            } else {
                source.clone()
            };
            let report = import_text(&text);
            let mut profiles = if append { load(&store).unwrap_or_default() } else { Vec::new() };
            let before = profiles.len();
            for p in report.profiles {
                if !profiles.iter().any(|x| x.id == p.id) {
                    profiles.push(p);
                }
            }
            save(&store, &profiles)?;
            println!("Imported {} servers ({} duplicates skipped).", profiles.len() - before, report.duplicates);
            for s in &report.skipped {
                println!("  line {}: skipped {}:// link: {}", s.line, s.scheme, s.reason);
            }
        }
        Cmd::List => {
            for (i, p) in load(&store)?.iter().enumerate() {
                println!("{:>3}  {:<34} {:<34} {}", i + 1, p.name, p.summary(), p.id);
            }
        }
        Cmd::Test { ping, concurrency, timeout, url } => {
            let profiles = load(&store)?;
            let (_, bin) = cores.active_binary()?;
            let mut opts = TestOptions { concurrency, timeout: Duration::from_secs(timeout), ..Default::default() };
            if let Some(url) = url {
                opts.probe_url = url;
            }
            let mut results = run_tests(&bin, &profiles, ping, &opts).await?;
            results.sort_by_key(|r| match r.outcome {
                Outcome::Ok { ms } => ms,
                _ => u32::MAX,
            });
            println!("\n{:<34} {:<30} RESULT", "SERVER", "TYPE");
            for r in &results {
                if let Some(p) = profiles.iter().find(|p| p.id == r.id) {
                    println!("{:<34} {:<30} {}", p.name, p.summary(), describe(&r.outcome));
                }
            }
            let ok = results.iter().filter(|r| matches!(r.outcome, Outcome::Ok { .. })).count();
            println!("\n{ok} of {} servers work.", results.len());
        }
        Cmd::Speed { targets, mb, secs, url } => {
            let all = load(&store)?;
            let profiles: Vec<Profile> = if targets.is_empty() { all.clone() } else { targets.iter().map(|t| pick(&all, t).cloned()).collect::<Result<_>>()? };
            let (_, bin) = cores.active_binary()?;
            let opts = tester::SpeedOptions { url: url.unwrap_or_else(|| tester::DEFAULT_SPEED_URL.into()), max_bytes: mb * 1_000_000, max_time: Duration::from_secs(secs), ..Default::default() };
            let cancel = CancellationToken::new();
            let stop = cancel.clone();
            tokio::spawn(async move {
                if tokio::signal::ctrl_c().await.is_ok() {
                    stop.cancel();
                }
            });
            tester::speed_all(&bin, &profiles, &opts, &cancel, |r| {
                let name = profiles.iter().find(|p| p.id == r.id).map_or("?", |p| p.name.as_str());
                let what = match &r.outcome {
                    tester::SpeedOutcome::Ok { bytes_per_sec, bytes, ms } => format!("{:.1} MB/s ({:.1} MB in {:.1} s)", *bytes_per_sec as f64 / 1e6, *bytes as f64 / 1e6, *ms as f64 / 1000.0),
                    tester::SpeedOutcome::Failed { reason } => format!("failed: {reason}"),
                    tester::SpeedOutcome::Unsupported { reason } => format!("skipped: {reason}"),
                    tester::SpeedOutcome::Cancelled => "cancelled".into(),
                };
                println!("{name:<34} {what}");
            })
            .await?;
        }
        Cmd::Connect { target, port, url } => {
            let profiles = load(&store)?;
            let (_, bin) = cores.active_binary()?;
            let mut opts = TestOptions::default();
            if let Some(url) = url {
                opts.probe_url = url;
            }
            let profile = if target == "fastest" {
                eprintln!("Testing every server to find the fastest…");
                let results = run_tests(&bin, &profiles, false, &opts).await?;
                let best = results.iter().filter_map(|r| if let Outcome::Ok { ms } = r.outcome { Some((ms, &r.id)) } else { None }).min();
                let Some((ms, id)) = best else { bail!("no server passed the test") };
                let p = profiles.iter().find(|p| &p.id == id).context("lost the fastest server")?;
                eprintln!("Fastest: {} at {ms} ms", p.name);
                p.clone()
            } else {
                pick(&profiles, &target)?.clone()
            };
            eprintln!("Connecting to {}…", profile.name);
            let session = connect::open(&bin, &profile, &opts.probe_url, port.map(|p| (p, p + 1))).await?;
            println!("Connected to {} (verified in {} ms).", profile.name, session.verified_ms);
            println!("SOCKS5  {}", session.socks_url());
            println!("HTTP    {}", session.http_url());
            println!("Press Ctrl+C to disconnect.");
            let mut events = session.supervisor.events.subscribe();
            loop {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => break,
                    ev = events.recv() => match ev {
                        Ok(CoreEvent::Exited { code, restarting, attempt }) => eprintln!("Xray stopped (code {code:?}); {}", if restarting { format!("restarting, attempt {attempt}") } else { "not restarting".into() }),
                        Ok(CoreEvent::Started { pid }) => eprintln!("Xray running (pid {pid})"),
                        Ok(CoreEvent::GaveUp { reason }) => { eprintln!("Disconnected: {reason}"); break }
                        Ok(CoreEvent::Log(l)) => tracing::debug!("{l}"),
                        Err(_) => {}
                    }
                }
            }
            session.stop().await;
            println!("Disconnected.");
        }
        Cmd::Config { target, out, tun } => {
            let profiles = load(&store)?;
            let p = pick(&profiles, &target)?;
            let local =
                vpn_core::xray::config::LocalInbound { socks_port: 10900, http_port: 10901, creds: vpn_core::xray::config::Credentials::random(), system_port: None, allow_lan: false, auth: true };
            let mut cfg = if tun {
                let used: Vec<_> = vpn_core::netenv::adapters()?.into_iter().flat_map(|a| a.ipv4).collect();
                let subnet = vpn_core::netenv::pick_tun_subnet(&used).context("no free subnet for VPN mode")?;
                let cfg = vpn_core::xray::config::tun_config(p, &local, &vpn_core::xray::config::TunOptions { subnet, ..Default::default() })?;
                let (_, bin) = cores.active_binary()?;
                cores.verify_wintun(&cores.state()?.active)?;
                match vpn_core::xray::core::config_check(&bin, &cfg).await {
                    Ok(()) => eprintln!("Xray accepted the VPN-mode config (subnet {}/{}). Nothing was started.", subnet.0, subnet.1),
                    Err(e) => eprintln!("Xray rejected the VPN-mode config: {e:#}"),
                }
                cfg
            } else {
                vpn_core::xray::config::connect_config(p, &local)?
            };
            if let Some(path) = out {
                std::fs::write(&path, serde_json::to_vec_pretty(&cfg)?)?;
                println!("Wrote the config for {} to {} (local SOCKS {}, user {}, pass {})", p.name, path.display(), local.socks_port, local.creds.user, local.creds.pass);
            } else {
                vpn_core::xray::config::mask_secrets(&mut cfg);
                println!("{}", serde_json::to_string_pretty(&cfg)?);
            }
        }
        Cmd::TunTest { target, minutes, dir, chain } => {
            let profiles = load(&store)?;
            let p = pick(&profiles, &target)?;
            tuntest::run(&cores, p, minutes, &dir, chain).await?;
        }
        Cmd::DirectTest { cmd } => direct::run(cmd).await?,
        Cmd::Svc { cmd, any_owner } => {
            svc::run(cmd, any_owner, |target| Ok(pick(&load(&store)?, target)?.clone())).await?;
        }
        Cmd::Env => {
            let adapters = vpn_core::netenv::adapters()?;
            println!("Adapters:");
            for a in &adapters {
                let ips: Vec<String> = a.ipv4.iter().map(|(ip, p)| format!("{ip}/{p}")).collect();
                println!(
                    "  {} {} | {} | type {} | {}{}",
                    if a.up { "up  " } else { "down" },
                    a.name,
                    a.description,
                    a.if_type,
                    ips.join(", "),
                    if vpn_core::netenv::is_tunnel(a) { "  <- tunnel" } else { "" }
                );
            }
            let found = vpn_core::netenv::scan(false);
            println!("Conflicts: {}", if found.is_empty() { "none" } else { "" });
            for c in &found {
                println!("  [{}] {}: {}", if c.blocks_tun { "blocks VPN mode" } else { "warning" }, c.name, c.detail);
            }
            let used: Vec<_> = adapters.iter().flat_map(|a| a.ipv4.clone()).collect();
            match vpn_core::netenv::pick_tun_subnet(&used) {
                Some((ip, p)) => println!("VPN mode would use {ip}/{p}"),
                None => println!("No free subnet found for VPN mode"),
            }
        }
        Cmd::Core => {
            let state = cores.state()?;
            println!("Core folder: {}", cores.root().display());
            println!("Active: Xray {}{}", state.active, state.previous.as_ref().map(|p| format!(" (previous {p})")).unwrap_or_default());
            let bin = cores.verify(&state.active)?;
            println!("Integrity: OK (SHA-256 matches the pinned hash)");
            println!("Reports: {}", version_of(&bin).await?);
        }
    }
    Ok(())
}
