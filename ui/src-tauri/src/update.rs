// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

use crate::{Engine, call, in_background, notify};

const FIRST_CHECK: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Opening the window from the tray checks again once the last check is older than this.
const ON_SHOW_AFTER: u64 = 60 * 60;
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const STALL: Duration = Duration::from_secs(45);
const RELEASES: &str = "https://github.com/Mahan-Imanian/tunray/releases";

#[derive(Serialize, Deserialize, Clone)]
struct Prefs {
    /// Check, download in the background, and install on restart. The name predates the background download.
    #[serde(default = "yes")]
    check: bool,
}

fn yes() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self { check: true }
    }
}

#[derive(Serialize, Clone)]
pub struct Info {
    version: String,
    notes: String,
    date: Option<String>,
    url: String,
}

impl Info {
    fn of(u: &Update) -> Self {
        Self { version: u.version.clone(), notes: u.body.clone().unwrap_or_default(), date: u.date.map(|d| d.to_string()), url: format!("{RELEASES}/tag/v{}", u.version) }
    }
}

#[derive(Serialize, Clone, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Phase {
    #[default]
    Idle,
    Checking,
    UpToDate {
        at: u64,
    },
    Downloading {
        info: Info,
        done: u64,
        total: Option<u64>,
    },
    /// Downloaded and signature-checked, installs on restart.
    Ready {
        info: Info,
    },
    /// The portable build can't install updates, so it only links to the download.
    Available {
        info: Info,
    },
    Failed {
        message: String,
    },
}

/// Left behind when TunRay restarts to install, so the next launch can say how it went and reconnect.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Marker {
    Full {
        version: String,
        reconnect: Option<String>,
    },
    /// What 0.2.2 wrote: just the version.
    Version(String),
}

#[derive(Serialize, Clone)]
struct Outcome {
    version: String,
    ok: bool,
    reconnect: Option<String>,
}

#[derive(Default)]
pub struct Updates {
    prefs: StdMutex<Prefs>,
    phase: StdMutex<Phase>,
    found: Mutex<Option<Update>>,
    downloaded: Mutex<Option<(String, Vec<u8>)>>,
    notified: StdMutex<Option<String>>,
    busy: AtomicBool,
    last_check: AtomicU64,
    outcome: StdMutex<Option<Outcome>>,
}

fn prefs_path() -> PathBuf {
    crate::platform::data_dir().join("updates.json")
}

fn marker_path() -> PathBuf {
    prefs_path().with_file_name("update-pending.json")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Updates {
    /// A marker left by an update tells whether that update landed.
    pub fn load(current: &str) -> Self {
        let prefs = std::fs::read(prefs_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let outcome = std::fs::read(marker_path()).ok().and_then(|b| serde_json::from_slice::<Marker>(&b).ok()).map(|m| {
            let (version, reconnect) = match m {
                Marker::Full { version, reconnect } => (version, reconnect),
                Marker::Version(version) => (version, None),
            };
            Outcome { ok: version == current, version, reconnect }
        });
        let _ = std::fs::remove_file(marker_path());
        Self { prefs: StdMutex::new(prefs), outcome: StdMutex::new(outcome), ..Default::default() }
    }

    /// True right after an update, so a copy started with --tray still shows its window.
    pub fn just_updated(&self) -> bool {
        self.outcome.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn ready_version(&self) -> Option<String> {
        match &*self.phase.lock().unwrap_or_else(|e| e.into_inner()) {
            Phase::Ready { info } => Some(info.version.clone()),
            _ => None,
        }
    }

    fn prefs(&self) -> Prefs {
        self.prefs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn save(&self, f: impl FnOnce(&mut Prefs)) {
        let mut p = self.prefs.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut p);
        let path = prefs_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::to_vec(&*p).unwrap_or_default());
    }

    fn phase(&self) -> Phase {
        self.phase.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn set_phase(app: &AppHandle, phase: Phase) {
    let ups = app.state::<Updates>();
    *ups.phase.lock().unwrap_or_else(|e| e.into_inner()) = phase.clone();
    let _ = app.emit("update-state", &phase);
    crate::refresh_tray_update(app);
}

/// A copy that can't update itself. On Windows, the portable zip, which has no uninstaller next to the exe.
fn portable() -> bool {
    if cfg!(windows) {
        return std::env::current_exe().ok().and_then(|e| e.parent().map(|d| !d.join("uninstall.exe").exists())).unwrap_or(true);
    }
    tauri::utils::platform::bundle_type().is_none()
}

/// Fallback when GitHub is blocked on the direct route but a server is connected.
async fn local_proxy(app: &AppHandle) -> Option<Url> {
    let engine = app.state::<Engine>();
    let state = call(&engine, json!({ "type": "get_state" }), Duration::from_secs(2)).await.ok()?;
    if state.pointer("/conn/phase").and_then(Value::as_str) != Some("on") {
        return None;
    }
    let settings = call(&engine, json!({ "type": "get_settings" }), Duration::from_secs(2)).await.ok()?;
    let port = settings.get("http_port").and_then(Value::as_u64)?;
    let auth = std::fs::read(prefs_path().with_file_name("local-auth.json")).ok()?;
    let (user, pass): (String, String) = serde_json::from_slice(&auth).ok()?;
    let mut url = Url::parse(&format!("http://127.0.0.1:{port}")).ok()?;
    url.set_username(&user).ok()?;
    url.set_password(Some(&pass)).ok()?;
    Some(url)
}

fn updater(app: &AppHandle, proxy: Option<Url>) -> Result<tauri_plugin_updater::Updater, String> {
    let mut b = app.updater_builder();
    // For testing against a local server. The public key still has to match.
    if let Some(e) = std::env::var("TUNRAY_UPDATE_ENDPOINT").ok().and_then(|u| Url::parse(&u).ok()) {
        b = b.endpoints(vec![e]).map_err(|e| e.to_string())?;
    }
    if let Some(p) = proxy {
        b = b.proxy(p);
    }
    b.build().map_err(|e| e.to_string())
}

async fn check_once(app: &AppHandle, proxy: Option<Url>) -> Result<Option<Update>, String> {
    match tokio::time::timeout(CHECK_TIMEOUT, updater(app, proxy)?.check()).await {
        // The latest release has no update file (older releases), so there is nothing to offer.
        Ok(Err(tauri_plugin_updater::Error::ReleaseNotFound)) => Ok(None),
        // It is newer and has no file for this system.
        Ok(Err(tauri_plugin_updater::Error::TargetNotFound(_) | tauri_plugin_updater::Error::TargetsNotFound(_))) => Err(NO_FILE.into()),
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => Err("timed out".into()),
    }
}

const NO_FILE: &str = "A newer TunRay is out, but it can't update itself here. Download it from TunRay's page on GitHub.";

/// Direct first; if that fails and a server is connected, through TunRay itself.
async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let direct = check_once(app, None).await;
    if direct.is_ok() || direct.as_ref().is_err_and(|e| e == NO_FILE) {
        return direct;
    }
    if let Some(p) = local_proxy(app).await {
        match check_once(app, Some(p)).await {
            Err(e) if e != NO_FILE => {}
            r => return r,
        }
    }
    Err("Couldn't reach GitHub. Check your connection and try again.".into())
}

struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

async fn download(app: &AppHandle, u: &Update) -> Result<Vec<u8>, String> {
    let info = Info::of(u);
    let last = AtomicU64::new(0);
    let started = Instant::now();
    let mut done = 0u64;
    let mut shown = 0u64;
    let fetch = u.download(
        |chunk, total| {
            done += chunk as u64;
            last.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
            // About 100 updates over the whole download is plenty for a progress bar.
            let step = total.map(|t| (t / 100).max(1)).unwrap_or(256 * 1024);
            if done - shown >= step || Some(done) == total {
                shown = done;
                set_phase(app, Phase::Downloading { info: info.clone(), done, total });
            }
        },
        || {},
    );
    let stall = async {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let idle = (started.elapsed().as_millis() as u64).saturating_sub(last.load(Ordering::Relaxed));
            if idle > STALL.as_millis() as u64 {
                return;
            }
        }
    };
    tokio::select! {
        r = fetch => r.map_err(|e| {
            if e.to_string().to_lowercase().contains("signature") {
                "The download didn't match TunRay's signature, so it was thrown away.".to_string()
            } else {
                "The download didn't finish. Check your connection and try again.".to_string()
            }
        }),
        _ = stall => Err("The download stopped making progress. Check your connection and try again.".into()),
    }
}

/// Shared by the background loop and Check now. `quiet` keeps a background failure from showing as an error.
async fn refresh(app: &AppHandle, quiet: bool) {
    let ups = app.state::<Updates>();
    if ups.busy.swap(true, Ordering::Relaxed) {
        return;
    }
    let _busy = Busy(&ups.busy);
    ups.last_check.store(now_secs(), Ordering::Relaxed);
    let before = ups.phase();
    if !quiet {
        set_phase(app, Phase::Checking);
    }
    let found = match find(app).await {
        Ok(f) => f,
        Err(message) => {
            set_phase(app, if quiet { before } else { Phase::Failed { message } });
            return;
        }
    };
    let Some(mut u) = found else {
        set_phase(app, Phase::UpToDate { at: now_secs() });
        return;
    };
    let info = Info::of(&u);
    *ups.found.lock().await = Some(u.clone());
    if portable() {
        set_phase(app, Phase::Available { info });
        return;
    }
    let have = ups.downloaded.lock().await.as_ref().is_some_and(|(v, _)| *v == info.version);
    if !have {
        set_phase(app, Phase::Downloading { info: info.clone(), done: 0, total: None });
        let bytes = match download(app, &u).await {
            Ok(b) => b,
            Err(e) => {
                let retry = match local_proxy(app).await {
                    Some(p) => check_once(app, Some(p)).await.ok().flatten(),
                    None => None,
                };
                match retry {
                    Some(via) => match download(app, &via).await {
                        Ok(b) => {
                            u = via;
                            b
                        }
                        Err(e) => return set_phase(app, if quiet { before } else { Phase::Failed { message: e } }),
                    },
                    None => return set_phase(app, if quiet { before } else { Phase::Failed { message: e } }),
                }
            }
        };
        *ups.found.lock().await = Some(u);
        *ups.downloaded.lock().await = Some((info.version.clone(), bytes));
    }
    set_phase(app, Phase::Ready { info: info.clone() });
    if in_background(app) {
        let mut seen = ups.notified.lock().unwrap_or_else(|e| e.into_inner());
        if seen.as_deref() != Some(&info.version) {
            *seen = Some(info.version.clone());
            let l = crate::tray::labels();
            notify(app, &l.fill("update_ready", &[("version", &info.version)]), l.get("update_ready_body"));
        }
    }
}

/// The window was opened, from the tray or a second launch. The first show at start-up is left to the start-up check.
pub fn on_window_shown(app: &AppHandle) {
    let ups = app.state::<Updates>();
    let last = ups.last_check.load(Ordering::Relaxed);
    if last == 0 || !ups.prefs().check || matches!(ups.phase(), Phase::Ready { .. }) || now_secs().saturating_sub(last) < ON_SHOW_AFTER {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { refresh(&app, true).await });
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            let ups = app.state::<Updates>();
            if ups.prefs().check && !matches!(ups.phase(), Phase::Ready { .. }) {
                refresh(&app, true).await;
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

#[tauri::command]
pub fn update_state(app: AppHandle, ups: State<'_, Updates>) -> Value {
    json!({
        "current": app.package_info().version.to_string(),
        "auto": ups.prefs().check,
        "portable": portable(),
        "phase": ups.phase(),
        "outcome": ups.outcome.lock().unwrap_or_else(|e| e.into_inner()).take(),
    })
}

#[tauri::command]
pub fn update_set_auto(ups: State<'_, Updates>, enabled: bool) {
    ups.save(|p| p.check = enabled);
}

/// Also downloads what it finds, so the next step is just a restart.
#[tauri::command]
pub async fn update_check(app: AppHandle) {
    refresh(&app, false).await;
}

/// If the system's permission prompt is declined, TunRay keeps running and the update stays ready.
pub async fn restart(app: &AppHandle) -> Result<(), String> {
    let ups = app.state::<Updates>();
    let Phase::Ready { info } = ups.phase() else { return Err("No update is ready yet.".into()) };
    let u = ups.found.lock().await.clone().ok_or("No update is ready yet.")?;
    let bytes = ups.downloaded.lock().await.as_ref().filter(|(v, _)| *v == info.version).map(|(_, b)| b.clone()).ok_or("No update is ready yet.")?;
    // Reconnect to the same server once the new version opens.
    let reconnect = call(&app.state::<Engine>(), json!({ "type": "get_state" }), Duration::from_secs(2))
        .await
        .ok()
        .filter(|s| s.pointer("/conn/phase").and_then(Value::as_str) == Some("on"))
        .and_then(|s| s.pointer("/conn/live_id").and_then(Value::as_str).map(String::from));
    let marker = Marker::Full { version: info.version.clone(), reconnect };
    let _ = std::fs::write(marker_path(), serde_json::to_vec(&marker).unwrap_or_default());
    let _ = app.emit("update-restarting", &info.version);
    // The Linux and macOS installers wait for the person's password, so they mustn't hold up the app.
    #[cfg(unix)]
    let r = match tauri::async_runtime::spawn_blocking(move || u.install(&bytes)).await {
        Ok(Ok(())) => {
            crate::stop_engine(app).await;
            app.restart()
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    #[cfg(windows)]
    let r = u.install(&bytes);
    // Only reached when the installer didn't start, for example when the permission prompt was declined.
    let _ = std::fs::remove_file(marker_path());
    let _ = app.emit("update-state", &ups.phase());
    r.map_err(|_| {
        if cfg!(windows) { "The installer didn't start. If Windows asked for permission, choose Yes to update." } else { "The update wasn't installed. If you were asked for a password, enter it to update." }.to_string()
    })
}

#[tauri::command]
pub async fn update_restart(app: AppHandle) -> Result<(), String> {
    restart(&app).await
}
