use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, broadcast, mpsc};
use tokio_util::sync::CancellationToken;
use vpn_core::Profile;
use vpn_core::connect::{self, Session, SwitchOutcome};
use vpn_core::parse::{ImportReport, fetch_subscription, import_text};
use vpn_core::sysproxy::SystemProxy;
use vpn_core::routing::Routing;
use vpn_core::tester::{self, Outcome, TestOptions};
use vpn_core::xray::core::CoreStore;
use vpn_core::xray::process::CoreEvent;
use vpn_ipc::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Results {
    ping: Option<LastResult>,
    real: Option<LastResult>,
    tested_at: Option<u64>,
}

struct Testing {
    kind: TestKind,
    done: usize,
    total: usize,
    started_at: u64,
    cancel: CancellationToken,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub system_proxy: bool,
    pub routing: Routing,
    pub test_concurrency: usize,
    pub test_timeout_secs: u64,
    pub probe_url: String,
    /// Switch to the next working server when the live one stops answering.
    pub auto_switch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { system_proxy: false, routing: Routing::default(), test_concurrency: 16, test_timeout_secs: 6, probe_url: tester::DEFAULT_PROBE.into(), auto_switch: true }
    }
}

const MAX_LOGS: usize = 2000;
const MAX_HOSTS: usize = 1000;
const MAX_HEALTH: usize = 60;
const HEALTH_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// Reads Xray's access log line: "... from 127.0.0.1:5000 accepted tcp:example.com:443 [in-system >> proxy]".
fn parse_access(line: &str) -> Option<(String, String, u16, String, String)> {
    let rest = line.split(" accepted ").nth(1)?;
    let (dest, rest) = rest.split_once(' ')?;
    // HTTP proxy lines read "//host:port"; SOCKS and TUN lines read "tcp:host:port".
    let (network, hostport) = match dest.strip_prefix("//") {
        Some(hp) => ("tcp", hp),
        None => dest.split_once(':')?,
    };
    let (host, port) = hostport.rsplit_once(':')?;
    let route = rest.split('[').nth(1)?.split(']').next()?;
    let (inbound, outbound) = route.split_once(" >> ").or_else(|| route.split_once(" -> "))?;
    Some((network.into(), host.trim_matches(['[', ']']).to_lowercase(), port.parse().ok()?, inbound.trim().into(), outbound.trim().into()))
}

fn log_level(line: &str) -> &'static str {
    let l = line.to_ascii_lowercase();
    if l.contains("[error]") || l.contains("failed") {
        "error"
    } else if l.contains("[warning]") {
        "warning"
    } else if l.contains("[debug]") {
        "debug"
    } else {
        "info"
    }
}

struct Inner {
    profiles: Vec<Profile>,
    results: HashMap<String, Results>,
    session: Option<Session>,
    phase: ConnPhase,
    target: Option<String>,
    since: Option<u64>,
    switching_from: Option<String>,
    want_system_proxy: bool,
    testing: Option<Testing>,
    conflicts: Vec<ConflictView>,
    settings: Settings,
    /// Set when the last connect attempt kept the old session because the new one failed.
    recover_failed_open: bool,
}

pub struct Daemon {
    inner: Mutex<Inner>,
    pub events: broadcast::Sender<Event>,
    data: PathBuf,
    cores: CoreStore,
    sysproxy: SystemProxy,
    pub shutdown: CancellationToken,
    // Plain mutexes: these are touched from sync code (notices) and never held across an await.
    logs: std::sync::Mutex<std::collections::VecDeque<LogLine>>,
    activity: std::sync::Mutex<(HashMap<String, ActivityEntry>, std::collections::HashSet<String>)>,
    health: std::sync::Mutex<std::collections::VecDeque<HealthPoint>>,
    recovering: std::sync::atomic::AtomicBool,
    logfile: crate::diagnostics::LogFile,
}

fn to_last(o: &Outcome) -> Option<LastResult> {
    match o {
        Outcome::Ok { ms } => Some(LastResult::Ok { ms: *ms }),
        Outcome::Failed { reason } => Some(LastResult::Failed { reason: reason.clone() }),
        Outcome::Unsupported { reason } => Some(LastResult::Unsupported { reason: reason.clone() }),
        Outcome::Cancelled => None,
    }
}

impl Daemon {
    pub fn new(data: PathBuf, cores: CoreStore) -> Arc<Self> {
        let profiles = std::fs::read(data.join("profiles.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let results = std::fs::read(data.join("results.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let settings: Settings = std::fs::read(data.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let logfile = crate::diagnostics::LogFile::open(&data);
        let (events, _) = broadcast::channel(1024);
        Arc::new(Self {
            inner: Mutex::new(Inner { profiles, results, session: None, phase: ConnPhase::Off, target: None, since: None, switching_from: None, want_system_proxy: settings.system_proxy, testing: None, conflicts: Vec::new(), settings, recover_failed_open: false }),
            events,
            sysproxy: SystemProxy::new(data.join("sysproxy.journal.json")),
            data,
            cores,
            shutdown: CancellationToken::new(),
            logs: Default::default(),
            activity: Default::default(),
            health: Default::default(),
            recovering: Default::default(),
            logfile,
        })
    }

    pub fn recover(&self) -> Option<String> {
        #[cfg(windows)]
        {
            let journal = vpn_core::journal::Journal::new(self.data.join("vpn.journal.json"));
            if !journal.pending().is_empty() {
                match journal.restore(&vpn_core::journal::WindowsOps) {
                    Ok(done) if !done.is_empty() => tracing::info!("restored {} network settings after an unexpected stop", done.len()),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("could not restore network settings: {e:#}"),
                }
            }
        }
        match self.sysproxy.restore() {
            Ok(true) => Some("Restored your Windows proxy settings after an unexpected stop".into()),
            Ok(false) => None,
            Err(e) => Some(format!("Could not restore your Windows proxy settings: {e:#}")),
        }
    }

    fn push_log(&self, level: &str, source: &str, line: String) {
        let entry = LogLine { at: now_ms(), level: level.into(), source: source.into(), line };
        self.logfile.write(entry.at, level, source, &entry.line);
        if let Ok(mut logs) = self.logs.lock() {
            if logs.len() >= MAX_LOGS {
                logs.pop_front();
            }
            logs.push_back(entry.clone());
        }
        let _ = self.events.send(Event::Log { entry });
    }

    /// During automatic recovery each failed attempt is logged; only the outcome becomes a notice.
    fn attempt_failed(&self, title: String, detail: String) {
        if self.recovering.load(std::sync::atomic::Ordering::SeqCst) {
            self.push_log("warning", "app", format!("{title}: {detail}"));
        } else {
            self.notice("error", title, Some(detail));
        }
    }

    fn notice(&self, level: &str, title: impl Into<String>, detail: Option<String>) {
        let title = title.into();
        let lvl = match level {
            "error" => "error",
            "warning" | "warn" => "warning",
            _ => "info",
        };
        self.push_log(lvl, "app", match &detail {
            Some(d) => format!("{title}: {d}"),
            None => title.clone(),
        });
        let _ = self.events.send(Event::Notice { level: level.into(), title, detail });
    }

    fn persist(&self, inner: &Inner) {
        let _ = std::fs::create_dir_all(&self.data);
        let write = |name: &str, bytes: Vec<u8>| {
            let p = self.data.join(name);
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        };
        write("profiles.json", serde_json::to_vec_pretty(&inner.profiles).unwrap_or_default());
        write("results.json", serde_json::to_vec(&inner.results).unwrap_or_default());
        write("settings.json", serde_json::to_vec_pretty(&Settings { system_proxy: inner.want_system_proxy, ..inner.settings.clone() }).unwrap_or_default());
    }

    fn core_view(&self) -> CoreView {
        match self.cores.active_binary() {
            Ok((v, _)) => CoreView { version: v, verified: true, error: None },
            Err(e) => CoreView { version: self.cores.state().map(|s| s.active).unwrap_or_default(), verified: false, error: Some(format!("{e:#}")) },
        }
    }

    fn snapshot_of(&self, inner: &Inner) -> Snapshot {
        let servers = inner
            .profiles
            .iter()
            .map(|p| {
                let r = inner.results.get(&p.id).cloned().unwrap_or_default();
                ServerView {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    group: if p.group.is_empty() { "Imported".into() } else { p.group.clone() },
                    protocol: p.protocol.name().into(),
                    transport: p.transport.name().into(),
                    security: p.security.name().into(),
                    port: p.port,
                    ping: r.ping,
                    real: r.real,
                    tested_at: r.tested_at,
                }
            })
            .collect();
        let s = inner.session.as_ref();
        Snapshot {
            servers,
            conn: ConnView {
                phase: inner.phase.clone(),
                live_id: s.map(|s| s.profile.id.clone()).or_else(|| inner.switching_from.clone()),
                target_id: inner.target.clone(),
                verified_ms: s.map(|s| s.verified_ms),
                since: inner.since,
                socks: s.map(|s| format!("127.0.0.1:{}", s.local.socks_port)),
                http: s.map(|s| format!("127.0.0.1:{}", s.local.http_port)),
                system_proxy: inner.want_system_proxy,
                auth: s.map(|s| format!("{}:{}", s.local.creds.user, s.local.creds.pass)),
            },
            testing: inner.testing.as_ref().map(|t| TestingView { kind: t.kind.clone(), done: t.done, total: t.total, started_at: t.started_at }),
            core: self.core_view(),
            conflicts: inner.conflicts.clone(),
            health: self.health.lock().map(|h| h.iter().cloned().collect()).unwrap_or_default(),
            routing_mode: match inner.settings.routing.mode {
                vpn_core::routing::Mode::Rules => "rules".into(),
                vpn_core::routing::Mode::Global => "global".into(),
            },
            rule_count: inner.settings.routing.rules.iter().filter(|r| r.enabled).count(),
        }
    }

    /// Rescans adapters and other VPN or proxy apps (read-only, about 15 ms).
    pub async fn refresh_conflicts(&self) {
        let ours = self.sysproxy.is_ours();
        let found = tokio::task::spawn_blocking(move || vpn_core::netenv::scan(ours)).await.unwrap_or_default();
        let views = found
            .into_iter()
            .map(|c| ConflictView { kind: serde_json::to_value(c.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(), name: c.name, detail: c.detail, blocks_tun: c.blocks_tun })
            .collect();
        self.inner.lock().await.conflicts = views;
    }

    pub async fn snapshot(&self) -> Snapshot {
        let inner = self.inner.lock().await;
        self.snapshot_of(&inner)
    }

    async fn broadcast_state(&self) {
        let snap = self.snapshot().await;
        let _ = self.events.send(Event::State { snapshot: Box::new(snap) });
    }

    pub async fn import(self: &Arc<Self>, source: ImportSource) -> Result<ImportSummary> {
        let report: ImportReport = match source {
            ImportSource::Text { text } => import_text(&text),
            ImportSource::Url { url } => {
                let proxy = { self.inner.lock().await.session.as_ref().map(|s| s.http_url()) };
                let text = fetch_subscription(&url, proxy.as_deref()).await.context("downloading the subscription")?;
                let mut r = import_text(&text);
                let host = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_else(|| "Subscription".into());
                r.profiles.iter_mut().for_each(|p| p.group = host.clone());
                r
            }
            ImportSource::App { app, path } => import_app(app, path).await?,
            ImportSource::V2rayn { path } => import_app("v2rayn".into(), path).await?,
        };
        let mut inner = self.inner.lock().await;
        let mut added = 0;
        for p in report.profiles {
            if let Some(existing) = inner.profiles.iter_mut().find(|x| x.id == p.id) {
                existing.name = p.name;
                if !p.group.is_empty() {
                    existing.group = p.group;
                }
            } else {
                inner.profiles.push(p);
                added += 1;
            }
        }
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        Ok(ImportSummary { added, duplicates: report.duplicates, skipped: report.skipped.iter().map(|s| format!("Line {}: {}", s.line, s.reason)).collect() })
    }

    pub async fn remove(self: &Arc<Self>, ids: Vec<String>) -> Result<()> {
        let live = { self.inner.lock().await.session.as_ref().map(|s| s.profile.id.clone()) };
        if live.as_ref().is_some_and(|l| ids.contains(l)) {
            self.disconnect().await?;
        }
        let mut inner = self.inner.lock().await;
        inner.profiles.retain(|p| !ids.contains(&p.id));
        inner.results.retain(|k, _| !ids.contains(k));
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn test(self: &Arc<Self>, ids: Option<Vec<String>>, kind: TestKind, concurrency: Option<usize>) -> Result<()> {
        let test_cfg: (usize, u64, String);
        let (profiles, cancel) = {
            let mut inner = self.inner.lock().await;
            if inner.testing.is_some() {
                bail!("A test is already running");
            }
            let profiles: Vec<Profile> = inner.profiles.iter().filter(|p| ids.as_ref().is_none_or(|ids| ids.contains(&p.id))).cloned().collect();
            if profiles.is_empty() {
                bail!("There are no servers to test");
            }
            let cancel = CancellationToken::new();
            test_cfg = (inner.settings.test_concurrency, inner.settings.test_timeout_secs, inner.settings.probe_url.clone());
            inner.testing = Some(Testing { kind: kind.clone(), done: 0, total: profiles.len(), started_at: now_ms(), cancel: cancel.clone() });
            (profiles, cancel)
        };
        self.broadcast_state().await;
        let bin = self.cores.active_binary().map(|(_, b)| b);
        let me = self.clone();
        tokio::spawn(async move {
            let (tx, mut rx) = mpsc::unbounded_channel::<tester::TestResult>();
            let updater = {
                let me = me.clone();
                let kind = kind.clone();
                tokio::spawn(async move {
                    let mut ok = 0usize;
                    while let Some(r) = rx.recv().await {
                        let Some(last) = to_last(&r.outcome) else { continue };
                        if matches!(last, LastResult::Ok { .. }) {
                            ok += 1;
                        }
                        let (done, total) = {
                            let mut inner = me.inner.lock().await;
                            let e = inner.results.entry(r.id.clone()).or_default();
                            match kind {
                                TestKind::Ping => e.ping = Some(last.clone()),
                                TestKind::Real => e.real = Some(last.clone()),
                            }
                            e.tested_at = Some(now_ms());
                            let t = inner.testing.as_mut().map(|t| {
                                t.done += 1;
                                (t.done, t.total)
                            });
                            t.unwrap_or((0, 0))
                        };
                        let _ = me.events.send(Event::TestResult { id: r.id, kind: kind.clone(), result: last, done, total });
                    }
                    ok
                })
            };
            let opts = TestOptions { concurrency: concurrency.unwrap_or(test_cfg.0), timeout: std::time::Duration::from_secs(test_cfg.1), probe_url: test_cfg.2 };
            let send = |r: &tester::TestResult| {
                let _ = tx.send(r.clone());
            };
            let failed = match kind {
                TestKind::Ping => {
                    tester::tcp_ping_all(&profiles, &opts, &cancel, send).await;
                    None
                }
                TestKind::Real => match bin {
                    Ok(bin) => tester::real_delay_all(&bin, &profiles, &opts, &cancel, send).await.err(),
                    Err(e) => Some(e),
                },
            };
            drop(tx);
            let ok = updater.await.unwrap_or(0);
            let total = profiles.len();
            {
                let mut inner = me.inner.lock().await;
                inner.testing = None;
                me.persist(&inner);
            }
            if let Some(e) = failed {
                me.notice("error", "The test could not run", Some(format!("{e:#}")));
            }
            let _ = me.events.send(Event::TestFinished { kind, ok, total, cancelled: cancel.is_cancelled() });
            me.broadcast_state().await;
        });
        Ok(())
    }

    pub async fn cancel_test(&self) {
        if let Some(t) = self.inner.lock().await.testing.as_ref() {
            t.cancel.cancel();
        }
    }

    fn watch_session(self: &Arc<Self>, mut events: broadcast::Receiver<CoreEvent>, id: String) {
        let me = self.clone();
        tokio::spawn(async move {
            while let Ok(ev) = events.recv().await {
                match ev {
                    CoreEvent::GaveUp { reason } => {
                        let still_live = me.inner.lock().await.session.as_ref().is_some_and(|s| s.profile.id == id);
                        if still_live {
                            let _ = me.sysproxy.restore();
                            let mut inner = me.inner.lock().await;
                            if let Some(s) = inner.session.take() {
                                tokio::spawn(s.stop());
                            }
                            inner.phase = ConnPhase::Off;
                            inner.since = None;
                            drop(inner);
                            me.notice("error", "Disconnected: the engine kept stopping", Some(reason));
                            me.broadcast_state().await;
                        }
                        return;
                    }
                    CoreEvent::Exited { restarting: true, attempt, .. } => me.notice("warning", "The engine stopped and is restarting", Some(format!("Attempt {attempt}"))),
                    CoreEvent::Log(line) => me.on_core_line(line).await,
                    _ => {}
                }
            }
        });
    }

    async fn apply_system_proxy(&self) {
        let inner = self.inner.lock().await;
        let port = inner.session.as_ref().and_then(|s| s.local.system_port);
        let want = inner.want_system_proxy;
        drop(inner);
        let r = match (want, port) {
            (true, Some(p)) => self.sysproxy.enable(p).map(|_| ()),
            _ => self.sysproxy.restore().map(|_| ()),
        };
        if let Err(e) = r {
            self.notice("error", "Could not change the Windows proxy setting", Some(format!("{e:#}")));
        }
    }

    pub async fn connect(self: &Arc<Self>, id: String, reopen: bool) -> Result<()> {
        let (profile, current, sys, routing, probe) = {
            let mut inner = self.inner.lock().await;
            inner.recover_failed_open = false;
            if inner.phase == ConnPhase::Connecting {
                bail!("Already connecting");
            }
            let profile = inner.profiles.iter().find(|p| p.id == id).cloned().context("That server no longer exists")?;
            if !reopen && inner.session.as_ref().is_some_and(|s| s.profile.id == id) {
                return Ok(());
            }
            inner.phase = ConnPhase::Connecting;
            inner.target = Some(id.clone());
            inner.switching_from = inner.session.as_ref().map(|s| s.profile.id.clone());
            (profile, inner.session.take(), inner.want_system_proxy, inner.settings.routing.clone(), inner.settings.probe_url.clone())
        };
        self.broadcast_state().await;
        let bin = match self.cores.active_binary() {
            Ok((_, b)) => b,
            Err(e) => {
                let mut inner = self.inner.lock().await;
                inner.session = current;
                inner.phase = if inner.session.is_some() { ConnPhase::On } else { ConnPhase::Off };
                inner.target = None;
                inner.switching_from = None;
                drop(inner);
                self.broadcast_state().await;
                bail!("The engine failed its integrity check: {e:#}");
            }
        };
        let me = self.clone();
        tokio::spawn(async move {
            let had_session = current.is_some();
            let outcome = match current {
                Some(cur) if cur.local.system_port.is_some() == sys => connect::switch_routed(&bin, cur, &profile, &probe, &routing).await,
                Some(cur) => match connect::open_routed(&bin, &profile, &probe, None, sys, &routing).await {
                    Ok(s) => {
                        cur.stop().await;
                        SwitchOutcome::Switched(s)
                    }
                    Err(error) => SwitchOutcome::KeptCurrent { current: cur, error },
                },
                None => match connect::open_routed(&bin, &profile, &probe, None, sys, &routing).await {
                    Ok(s) => SwitchOutcome::Switched(s),
                    Err(error) => {
                        let mut inner = me.inner.lock().await;
                        inner.phase = ConnPhase::Off;
                        inner.target = None;
                        inner.switching_from = None;
                        drop(inner);
                        me.attempt_failed(format!("Couldn't connect to {}", profile.name), format!("{error:#}"));
                        me.broadcast_state().await;
                        return;
                    }
                },
            };
            match outcome {
                SwitchOutcome::Switched(s) => {
                    let events = s.supervisor.events.subscribe();
                    let name = s.profile.name.clone();
                    let ms = s.verified_ms;
                    {
                        let mut inner = me.inner.lock().await;
                        inner.session = Some(s);
                        inner.phase = ConnPhase::On;
                        inner.target = None;
                        inner.switching_from = None;
                        inner.since = Some(now_ms());
                        let e = inner.results.entry(profile.id.clone()).or_default();
                        e.real = Some(LastResult::Ok { ms });
                        e.tested_at = Some(now_ms());
                    }
                    me.watch_session(events, profile.id.clone());
                    me.apply_system_proxy().await;
                    if !reopen {
                        me.notice("success", format!("Connected to {name}"), Some(format!("Verified in {ms} ms")));
                    }
                }
                SwitchOutcome::KeptCurrent { current, error } => {
                    let back = current.profile.name.clone();
                    {
                        let mut inner = me.inner.lock().await;
                        inner.recover_failed_open = true;
                        inner.session = Some(current);
                        inner.phase = ConnPhase::On;
                        inner.target = None;
                        inner.switching_from = None;
                    }
                    me.attempt_failed(format!("Couldn't reach {}", profile.name), format!("Still connected through {back}. {error:#}"));
                    let _ = had_session;
                }
            }
            me.broadcast_state().await;
        });
        Ok(())
    }

    pub async fn disconnect(self: &Arc<Self>) -> Result<()> {
        if let Ok(mut h) = self.health.lock() {
            h.clear();
        }
        let _ = self.sysproxy.restore();
        let session = {
            let mut inner = self.inner.lock().await;
            inner.phase = ConnPhase::Off;
            inner.target = None;
            inner.switching_from = None;
            inner.since = None;
            inner.session.take()
        };
        if let Some(s) = session {
            s.stop().await;
            self.notice("info", "Disconnected", Some("Traffic now goes out directly".into()));
        }
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn set_system_proxy(self: &Arc<Self>, enabled: bool) -> Result<()> {
        let live = {
            let mut inner = self.inner.lock().await;
            inner.want_system_proxy = enabled;
            self.persist(&inner);
            inner.session.as_ref().map(|s| (s.profile.id.clone(), s.local.system_port.is_some()))
        };
        match live {
            Some((id, has_port)) if enabled && !has_port => self.connect(id, true).await?,
            _ => self.apply_system_proxy().await,
        }
        self.broadcast_state().await;
        Ok(())
    }

    async fn on_core_line(self: &Arc<Self>, line: String) {
        let Some((network, host, port, inbound, outbound)) = parse_access(&line) else {
            self.push_log(log_level(&line), "xray", line);
            return;
        };
        let (rule, probe_host) = {
            let inner = self.inner.lock().await;
            let probe_host = url::Url::parse(&inner.settings.probe_url).ok().and_then(|u| u.host_str().map(str::to_lowercase));
            (inner.settings.routing.matching(&host).map(|r| r.matcher.clone()), probe_host)
        };
        // The engine's own reachability checks go through the SOCKS port; they aren't the user's traffic.
        if inbound == "in-socks" && probe_host.as_deref() == Some(host.as_str()) {
            return;
        }
        let now = now_ms();
        if let Ok(mut guard) = self.activity.lock() {
            let (map, dirty) = &mut *guard;
            let e = map.entry(host.clone()).or_insert_with(|| ActivityEntry { host: host.clone(), port, network: network.clone(), inbound: inbound.clone(), outbound: outbound.clone(), count: 0, first: now, last: now, rule: None });
            e.count += 1;
            e.last = now;
            e.port = port;
            e.network = network;
            e.inbound = inbound;
            e.outbound = outbound;
            e.rule = rule;
            dirty.insert(host);
            if map.len() > MAX_HOSTS
                && let Some(oldest) = map.values().min_by_key(|e| e.last).map(|e| e.host.clone())
            {
                map.remove(&oldest);
            }
        }
    }

    /// One reachability check through the live session. None when nothing is connected.
    async fn probe_once(&self) -> Option<Option<u32>> {
        let (url, probe) = {
            let inner = self.inner.lock().await;
            (inner.session.as_ref().filter(|_| inner.phase == ConnPhase::On).map(|s| s.socks_url()), inner.settings.probe_url.clone())
        };
        let url = url?;
        let ms = connect::verify_through(&url, &probe, std::time::Duration::from_secs(6)).await.ok();
        let point = HealthPoint { at: now_ms(), ms };
        if let Ok(mut h) = self.health.lock() {
            if h.len() >= MAX_HEALTH {
                h.pop_front();
            }
            h.push_back(point.clone());
        }
        let _ = self.events.send(Event::Health { point });
        Some(ms)
    }

    /// Starts a connection and waits until it is verified or has failed.
    async fn connect_wait(self: &Arc<Self>, id: String, reopen: bool) -> bool {
        if self.connect(id.clone(), reopen).await.is_err() {
            return false;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::Connecting {
                return inner.phase == ConnPhase::On && inner.session.as_ref().is_some_and(|s| s.profile.id == id) && !inner.recover_failed_open;
            }
        }
        false
    }

    /// The live server stopped answering: reconnect it, then try the fastest working servers.
    /// The current session stays up until a replacement passes its check.
    async fn recover_connection(self: &Arc<Self>, reason: &str) {
        if self.recovering.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let (current, candidates, auto, names) = {
            let inner = self.inner.lock().await;
            let current = inner.session.as_ref().map(|s| s.profile.id.clone());
            let candidates: Vec<(String, Option<u32>)> = inner
                .profiles
                .iter()
                .map(|p| (p.id.clone(), match inner.results.get(&p.id).and_then(|r| r.real.clone()) {
                    Some(LastResult::Ok { ms }) => Some(ms),
                    _ => None,
                }))
                .collect();
            let names: HashMap<String, String> = inner.profiles.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
            (current, candidates, inner.settings.auto_switch, names)
        };
        if let Some(current) = current {
            let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| "the server".into());
            self.push_log("warning", "app", format!("{} stopped answering {reason}; trying to recover", name(&current)));
            let order = if auto { crate::resilience::fallback_order(&current, &candidates, 4) } else { vec![current.clone()] };
            let mut recovered = false;
            for id in order {
                if self.connect_wait(id.clone(), id == current).await {
                    if id == current {
                        self.notice("info", "Reconnected", Some(format!("{} answers again {reason}", name(&id))));
                    } else {
                        self.notice("warning", format!("Switched to {}", name(&id)), Some(format!("{} stopped answering {reason}", name(&current))));
                    }
                    recovered = true;
                    break;
                }
            }
            if !recovered {
                self.notice("error", "Your server isn't answering", Some("The app keeps checking every 30 seconds. Check your network, or pick another server.".into()));
            }
        }
        self.recovering.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Background work, once a second: push activity, check the connection every 30 s, and notice
    /// sleep and network changes so the connection recovers without the user (M4).
    pub fn start_background(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            use std::time::{Duration, Instant};
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let mut last_tick = Instant::now();
            let mut next_health = Instant::now() + HEALTH_EVERY;
            let mut next_net = Instant::now();
            let mut net_sig: Option<String> = None;
            let mut misses = 0u32;
            let mut trigger: Option<&'static str> = None;
            loop {
                tick.tick().await;
                let changed: Vec<ActivityEntry> = match me.activity.lock() {
                    Ok(mut g) => {
                        let (map, dirty) = &mut *g;
                        dirty.drain().filter_map(|h| map.get(&h).cloned()).collect()
                    }
                    Err(_) => Vec::new(),
                };
                if !changed.is_empty() {
                    let _ = me.events.send(Event::Activity { entries: changed });
                }

                let now = Instant::now();
                if crate::resilience::slept(now - last_tick) {
                    me.push_log("info", "app", "The PC woke up; checking the connection".into());
                    trigger = Some("after the PC woke up");
                    next_health = now + Duration::from_secs(3);
                    next_net = now + Duration::from_secs(5);
                }
                last_tick = now;

                if now >= next_net {
                    next_net = now + Duration::from_secs(5);
                    let sig = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().map(|a| crate::resilience::network_signature(&a)).unwrap_or_default()).await.unwrap_or_default();
                    if let Some(old) = &net_sig
                        && *old != sig
                        && me.inner.lock().await.phase == ConnPhase::On
                    {
                        me.push_log("info", "app", "The network changed; checking the connection".into());
                        trigger = Some("after the network changed");
                        next_health = now + Duration::from_secs(3);
                    }
                    net_sig = Some(sig);
                }

                if now >= next_health && !me.recovering.load(std::sync::atomic::Ordering::SeqCst) {
                    match me.probe_once().await {
                        None => {
                            misses = 0;
                            trigger = None;
                            next_health = Instant::now() + HEALTH_EVERY;
                        }
                        Some(Some(_)) => {
                            misses = 0;
                            trigger = None;
                            next_health = Instant::now() + HEALTH_EVERY;
                        }
                        Some(None) => {
                            misses += 1;
                            if misses >= 2 || trigger.is_some() {
                                let reason = trigger.take().unwrap_or("during a routine check");
                                misses = 0;
                                let d = me.clone();
                                tokio::spawn(async move { d.recover_connection(reason).await });
                                next_health = Instant::now() + HEALTH_EVERY;
                            } else {
                                // One miss can be a blip; look again soon before acting.
                                next_health = Instant::now() + Duration::from_secs(5);
                            }
                        }
                    }
                }
            }
        });
    }

    /// Builds the shareable report and saves it to the Downloads folder. Returns the file path.
    pub async fn save_diagnostics(&self) -> Result<String> {
        use std::fmt::Write as _;
        let snap = self.snapshot().await;
        let (profiles, settings) = {
            let inner = self.inner.lock().await;
            (inner.profiles.clone(), inner.settings.clone())
        };
        let mut r = String::new();
        let _ = writeln!(r, "vpn-app diagnostics");
        let _ = writeln!(r, "Server names, addresses, hostnames, IDs and IP addresses are removed.\n");
        let _ = writeln!(r, "Engine:        vpnd {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(r, "Core:          Xray {} ({})", snap.core.version, if snap.core.verified { "hash verified" } else { "FAILED integrity check" });
        let _ = writeln!(r, "Windows:       {}", crate::diagnostics::windows_version());
        let _ = writeln!(r, "Created:       {} ms since 1970 (UTC)", now_ms());
        let _ = writeln!(r, "\n[Connection]");
        let live = snap.conn.live_id.as_ref().and_then(|id| profiles.iter().position(|p| &p.id == id)).map(|i| format!("server {}", i + 1)).unwrap_or_else(|| "none".into());
        let _ = writeln!(r, "Phase:         {:?}, via {live}", snap.conn.phase);
        let _ = writeln!(r, "Mode:          {}", if snap.conn.system_proxy { "Whole PC (Windows proxy)" } else { "App ports" });
        let _ = writeln!(r, "Routing:       {} with {} active rule(s)", snap.routing_mode, snap.rule_count);
        let _ = writeln!(r, "Auto recovery: {}", if settings.auto_switch { "on" } else { "off" });
        let probe_host = url::Url::parse(&settings.probe_url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let _ = writeln!(r, "Tests:         {} at once, {} s timeout, probe host {probe_host}", settings.test_concurrency, settings.test_timeout_secs);
        let _ = writeln!(r, "\n[Servers] {}", snap.servers.len());
        for (i, s) in snap.servers.iter().enumerate() {
            let last = match &s.real {
                Some(LastResult::Ok { ms }) => format!("works, {ms} ms"),
                Some(LastResult::Failed { reason }) => format!("failed: {}", crate::diagnostics::scrub_line(reason, &profiles)),
                Some(LastResult::Unsupported { reason }) => format!("unsupported: {reason}"),
                None => "not tested".into(),
            };
            let _ = writeln!(r, "server {:<3} {} · {} · {} · {last}", i + 1, s.protocol, s.transport, s.security);
        }
        let _ = writeln!(r, "\n[Health] last {} checks", snap.health.len());
        let ok: Vec<u32> = snap.health.iter().filter_map(|h| h.ms).collect();
        if !snap.health.is_empty() {
            let _ = writeln!(r, "answered {} of {}, average {} ms", ok.len(), snap.health.len(), if ok.is_empty() { 0 } else { ok.iter().sum::<u32>() / ok.len() as u32 });
        }
        let _ = writeln!(r, "\n[Other VPN and proxy apps]");
        if snap.conflicts.is_empty() {
            let _ = writeln!(r, "none found");
        }
        for c in &snap.conflicts {
            let _ = writeln!(r, "{}: {}{}", c.kind, c.name, if c.blocks_tun { " (blocks VPN mode)" } else { "" });
        }
        let _ = writeln!(r, "\n[Network adapters] (names only)");
        for a in vpn_core::netenv::adapters().unwrap_or_default().iter().filter(|a| a.up) {
            let _ = writeln!(r, "{} · type {}{}", a.name, a.if_type, if vpn_core::netenv::is_tunnel(a) { " · tunnel" } else { "" });
        }
        let _ = writeln!(r, "\n[Log] last 400 lines");
        for line in self.logfile.tail(400) {
            let _ = writeln!(r, "{}", crate::diagnostics::scrub_line(&line, &profiles));
        }
        let name = format!("vpn-app-diagnostics-{}.txt", now_ms() / 1000);
        let path = crate::diagnostics::downloads_dir().join(name);
        std::fs::write(&path, r).with_context(|| format!("saving {}", path.display()))?;
        self.push_log("info", "app", "Saved a diagnostics report to the Downloads folder".into());
        Ok(path.display().to_string())
    }

    pub fn activity(&self) -> Vec<ActivityEntry> {
        let mut v: Vec<ActivityEntry> = self.activity.lock().map(|g| g.0.values().cloned().collect()).unwrap_or_default();
        v.sort_by_key(|e| std::cmp::Reverse(e.last));
        v
    }

    pub fn clear_activity(&self) {
        if let Ok(mut g) = self.activity.lock() {
            g.0.clear();
            g.1.clear();
        }
    }

    pub fn logs(&self) -> Vec<LogLine> {
        self.logs.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }

    pub fn clear_logs(&self) {
        if let Ok(mut l) = self.logs.lock() {
            l.clear();
        }
    }

    pub async fn settings(&self) -> serde_json::Value {
        let inner = self.inner.lock().await;
        let mut s = inner.settings.clone();
        s.system_proxy = inner.want_system_proxy;
        let mut v = serde_json::to_value(&s).unwrap_or_default();
        v["presets"] = serde_json::to_value(vpn_core::routing::PRESETS).unwrap_or_default();
        v
    }

    /// Checks and stores new settings. Rule changes reconnect a live session so they apply at once.
    pub async fn set_settings(self: &Arc<Self>, value: serde_json::Value) -> Result<serde_json::Value> {
        let mut next: Settings = serde_json::from_value(value).context("those settings are not in a shape the engine understands")?;
        for r in &mut next.routing.rules {
            r.matcher = vpn_core::routing::normalize(&r.matcher).map_err(|e| anyhow::anyhow!("{e}"))?;
            if r.id.is_empty() {
                r.id = format!("r{:x}", now_ms() ^ (r.matcher.len() as u64) << 40);
            }
        }
        next.test_concurrency = next.test_concurrency.clamp(1, 64);
        next.test_timeout_secs = next.test_timeout_secs.clamp(2, 30);
        if !(next.probe_url.starts_with("https://") || next.probe_url.starts_with("http://")) {
            bail!("The test address has to start with https:// or http://");
        }
        let (routing_changed, live) = {
            let mut inner = self.inner.lock().await;
            let routing_changed = inner.settings.routing != next.routing;
            // The system proxy has its own switch; a settings object fetched earlier must not undo it.
            next.system_proxy = inner.want_system_proxy;
            inner.settings = next.clone();
            self.persist(&inner);
            (routing_changed, inner.session.as_ref().map(|s| s.profile.id.clone()))
        };
        if routing_changed && let Some(id) = live {
            self.connect(id, true).await?;
            self.notice("info", "Rules applied", Some("The connection was refreshed so the new rules take effect".into()));
        }
        if routing_changed && let Ok(mut g) = self.activity.lock() {
            let routing = next.routing.clone();
            let (map, dirty) = &mut *g;
            for e in map.values_mut() {
                e.rule = routing.matching(&e.host).map(|r| r.matcher.clone());
                dirty.insert(e.host.clone());
            }
        }
        self.broadcast_state().await;
        Ok(self.settings().await)
    }

    pub async fn cleanup(&self) {
        let _ = self.sysproxy.restore();
        let session = self.inner.lock().await.session.take();
        if let Some(s) = session {
            s.stop().await;
        }
    }
}

async fn import_app(app: String, path: Option<String>) -> Result<ImportReport> {
    tokio::task::spawn_blocking(move || vpn_core::apps::import(&app, path.as_deref().map(std::path::Path::new))).await?
}

pub async fn detect_apps() -> Vec<DetectedApp> {
    let found = tokio::task::spawn_blocking(vpn_core::apps::detect).await.unwrap_or_default();
    found
        .into_iter()
        .map(|d| DetectedApp { app: d.app.to_string(), name: d.name, path: d.path.display().to_string(), profiles: d.profiles, skipped: d.skipped, note: d.note })
        .collect()
}
