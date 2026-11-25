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

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    system_proxy: bool,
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
}

pub struct Daemon {
    inner: Mutex<Inner>,
    pub events: broadcast::Sender<Event>,
    data: PathBuf,
    cores: CoreStore,
    sysproxy: SystemProxy,
    pub shutdown: CancellationToken,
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
        let (events, _) = broadcast::channel(1024);
        Arc::new(Self {
            inner: Mutex::new(Inner { profiles, results, session: None, phase: ConnPhase::Off, target: None, since: None, switching_from: None, want_system_proxy: settings.system_proxy, testing: None, conflicts: Vec::new() }),
            events,
            sysproxy: SystemProxy::new(data.join("sysproxy.journal.json")),
            data,
            cores,
            shutdown: CancellationToken::new(),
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

    fn notice(&self, level: &str, title: impl Into<String>, detail: Option<String>) {
        let _ = self.events.send(Event::Notice { level: level.into(), title: title.into(), detail });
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
        write("settings.json", serde_json::to_vec_pretty(&Settings { system_proxy: inner.want_system_proxy }).unwrap_or_default());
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
            },
            testing: inner.testing.as_ref().map(|t| TestingView { kind: t.kind.clone(), done: t.done, total: t.total, started_at: t.started_at }),
            core: self.core_view(),
            conflicts: inner.conflicts.clone(),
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
        let _ = self.events.send(Event::State { snapshot: snap });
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
            ImportSource::V2rayn { path } => {
                let db = path.map(PathBuf::from).or_else(vpn_core::v2rayn::find_db).context("v2rayN was not found. Choose its guiConfigs\\guiNDB.db file")?;
                vpn_core::v2rayn::import(&db)?
            }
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
            let opts = TestOptions { concurrency: concurrency.unwrap_or(16), ..Default::default() };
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
                    CoreEvent::Log(line) => {
                        let _ = me.events.send(Event::Log { line });
                    }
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
        let (profile, current, sys) = {
            let mut inner = self.inner.lock().await;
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
            (profile, inner.session.take(), inner.want_system_proxy)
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
        let probe = tester::DEFAULT_PROBE;
        let me = self.clone();
        tokio::spawn(async move {
            let had_session = current.is_some();
            let outcome = match current {
                Some(cur) if cur.local.system_port.is_some() == sys => connect::switch(&bin, cur, &profile, probe).await,
                Some(cur) => match connect::open_with(&bin, &profile, probe, None, sys).await {
                    Ok(s) => {
                        cur.stop().await;
                        SwitchOutcome::Switched(s)
                    }
                    Err(error) => SwitchOutcome::KeptCurrent { current: cur, error },
                },
                None => match connect::open_with(&bin, &profile, probe, None, sys).await {
                    Ok(s) => SwitchOutcome::Switched(s),
                    Err(error) => {
                        let mut inner = me.inner.lock().await;
                        inner.phase = ConnPhase::Off;
                        inner.target = None;
                        inner.switching_from = None;
                        drop(inner);
                        me.notice("error", format!("Couldn't connect to {}", profile.name), Some(format!("{error:#}")));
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
                        inner.session = Some(current);
                        inner.phase = ConnPhase::On;
                        inner.target = None;
                        inner.switching_from = None;
                    }
                    me.notice("error", format!("Couldn't reach {}", profile.name), Some(format!("Still connected through {back}. {error:#}")));
                    let _ = had_session;
                }
            }
            me.broadcast_state().await;
        });
        Ok(())
    }

    pub async fn disconnect(self: &Arc<Self>) -> Result<()> {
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

    pub async fn cleanup(&self) {
        let _ = self.sysproxy.restore();
        let session = self.inner.lock().await.session.take();
        if let Some(s) = session {
            s.stop().await;
        }
    }
}
