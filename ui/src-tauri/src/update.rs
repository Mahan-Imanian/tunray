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

const FIRST_CHECK: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const STALL: Duration = Duration::from_secs(45);
const LATER: Duration = Duration::from_secs(24 * 60 * 60);
const RELEASES: &str = "https://github.com/Mahan-Imanian/tunray/releases";

#[derive(Serialize, Deserialize, Clone)]
struct Prefs {
    #[serde(default = "yes")]
    check: bool,
    #[serde(default)]
    skip: Option<String>,
    /// The version put off with Later, and when (Unix seconds), so it waits a day even across restarts.
    #[serde(default)]
    later: Option<(String, u64)>,
}

fn yes() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self { check: true, skip: None, later: None }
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

#[derive(Default)]
pub struct Updates {
    prefs: StdMutex<Prefs>,
    found: Mutex<Option<Update>>,
    downloaded: Mutex<Option<(String, Vec<u8>)>>,
    notified: StdMutex<Option<String>>,
    busy: AtomicBool,
    /// What happened to an update started before this launch: (version it went to, whether it worked).
    outcome: StdMutex<Option<(String, bool)>>,
}

fn prefs_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("app.tunray.desktop").join("updates.json")
}

fn marker_path() -> PathBuf {
    prefs_path().with_file_name("update-pending.json")
}

impl Updates {
    /// `current` is this build's version. A marker left by an update tells whether that update landed.
    pub fn load(current: &str) -> Self {
        let prefs = std::fs::read(prefs_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let outcome = std::fs::read(marker_path()).ok().and_then(|b| serde_json::from_slice::<String>(&b).ok()).map(|to| {
            let ok = to == current;
            (to, ok)
        });
        let _ = std::fs::remove_file(marker_path());
        Self { prefs: StdMutex::new(prefs), outcome: StdMutex::new(outcome), ..Default::default() }
    }

    /// True right after an update, so a copy started with --tray still shows its window.
    pub fn just_updated(&self) -> bool {
        self.outcome.lock().unwrap_or_else(|e| e.into_inner()).is_some()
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

    /// Whether the offer for this version should be shown now: not skipped, and not put off in the last day.
    fn wanted(&self, version: &str) -> bool {
        if self.prefs().skip.as_deref() == Some(version) {
            return false;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        !matches!(&self.prefs().later, Some((v, at)) if v == version && now.saturating_sub(*at) < LATER.as_secs())
    }
}

/// The portable zip has no uninstaller next to the exe, and the installer can't update it in place.
fn portable() -> bool {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| !d.join("uninstall.exe").exists())).unwrap_or(true)
}

/// TunRay's own local HTTP port, used when GitHub is blocked on the direct route but a server is connected.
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
    // For testing against a local server; the public key still has to match.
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
        // GitHub answered but the latest release has no update file (older releases): nothing to offer.
        Ok(Err(tauri_plugin_updater::Error::ReleaseNotFound)) => Ok(None),
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => Err("timed out".into()),
    }
}

/// Direct first; if that fails and a server is connected, through TunRay itself.
async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let direct = check_once(app, None).await;
    if direct.is_ok() {
        return direct;
    }
    if let Some(p) = local_proxy(app).await
        && let Ok(found) = check_once(app, Some(p)).await
    {
        return Ok(found);
    }
    Err("Couldn't reach GitHub to check for updates. Check your connection and try again.".into())
}

async fn background_check(app: &AppHandle) {
    let ups = app.state::<Updates>();
    if !ups.prefs().check || ups.busy.load(Ordering::Relaxed) {
        return;
    }
    let Ok(Some(u)) = find(app).await else { return };
    // An install may have started while the check was running; leave it alone.
    if ups.busy.load(Ordering::Relaxed) {
        return;
    }
    let info = Info::of(&u);
    *ups.found.lock().await = Some(u);
    if !ups.wanted(&info.version) {
        return;
    }
    let _ = app.emit("update-available", &info);
    if in_background(app) {
        let mut seen = ups.notified.lock().unwrap_or_else(|e| e.into_inner());
        if seen.as_deref() != Some(&info.version) {
            *seen = Some(info.version.clone());
            notify(app, &format!("TunRay {} is available", info.version), "Open TunRay to install it.");
        }
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            background_check(&app).await;
            tokio::time::sleep(EVERY).await;
        }
    });
}

#[tauri::command]
pub async fn update_state(app: AppHandle, ups: State<'_, Updates>) -> Result<Value, String> {
    let found = ups.found.lock().await.as_ref().map(Info::of);
    let busy = ups.busy.load(Ordering::Relaxed);
    let show = busy || found.as_ref().is_some_and(|f| ups.wanted(&f.version));
    Ok(json!({
        "current": app.package_info().version.to_string(),
        "check": ups.prefs().check,
        "portable": portable(),
        "found": found,
        "show": show,
        "busy": busy,
        "outcome": ups.outcome.lock().unwrap_or_else(|e| e.into_inner()).take().map(|(v, ok)| json!({ "version": v, "ok": ok })),
    }))
}

#[tauri::command]
pub fn update_set_check(ups: State<'_, Updates>, enabled: bool) {
    ups.save(|p| p.check = enabled);
}

/// A check the user asked for: it ignores a skipped version and any "later".
#[tauri::command]
pub async fn update_check(app: AppHandle, ups: State<'_, Updates>) -> Result<Option<Info>, String> {
    let found = find(&app).await?;
    let info = found.as_ref().map(Info::of);
    *ups.found.lock().await = found;
    if let Some(i) = &info {
        ups.save(|p| p.later = None);
        if ups.prefs().skip.as_deref() == Some(i.version.as_str()) {
            ups.save(|p| p.skip = None);
        }
    }
    Ok(info)
}

#[tauri::command]
pub fn update_skip(ups: State<'_, Updates>, version: String) {
    ups.save(|p| p.skip = Some(version));
}

#[tauri::command]
pub fn update_later(ups: State<'_, Updates>, version: String) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    ups.save(|p| p.later = Some((version, now)));
}

struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

async fn download(app: &AppHandle, u: &Update) -> Result<Vec<u8>, String> {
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
                let _ = app.emit("update-progress", json!({ "done": done, "total": total }));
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
            let e = e.to_string();
            if e.to_lowercase().contains("signature") {
                "The download didn't match TunRay's signature, so it wasn't installed.".to_string()
            } else {
                "The download didn't finish. Check your connection and try again.".to_string()
            }
        }),
        _ = stall => Err("The download stopped making progress. Check your connection and try again.".into()),
    }
}

/// Downloads (or reuses) the new installer, checks its signature and starts it. On success the app exits and the
/// installer opens it again; if Windows' permission prompt is declined, the app keeps running.
#[tauri::command]
pub async fn update_install(app: AppHandle, ups: State<'_, Updates>) -> Result<(), String> {
    let r = install(&app, &ups).await;
    // A window reopened from the tray during the download didn't start this call, so it hears the outcome here.
    if let Err(e) = &r {
        let _ = app.emit("update-failed", json!({ "error": e }));
    }
    r
}

async fn install(app: &AppHandle, ups: &Updates) -> Result<(), String> {
    if portable() {
        return Err("This copy runs without installing, so it can't update itself. Download the new version from GitHub.".into());
    }
    if ups.busy.swap(true, Ordering::Relaxed) {
        return Err("An update is already downloading.".into());
    }
    let _busy = Busy(&ups.busy);
    // Work on a copy so the state stays readable while the download runs.
    let mut u = ups.found.lock().await.clone().ok_or("Check for updates again, then try once more.")?;
    let version = u.version.clone();
    let cached = ups.downloaded.lock().await.as_ref().filter(|(v, _)| *v == version).map(|(_, b)| b.clone());
    let bytes = match cached {
        Some(b) => b,
        None => {
            let bytes = match download(app, &u).await {
                Ok(b) => b,
                Err(e) => {
                    // Direct download failed: try once more through TunRay if a server is connected.
                    let Some(p) = local_proxy(app).await else { return Err(e) };
                    let Some(via) = check_once(app, Some(p)).await.ok().flatten() else { return Err(e) };
                    let b = download(app, &via).await?;
                    u = via;
                    b
                }
            };
            *ups.downloaded.lock().await = Some((version.clone(), bytes.clone()));
            bytes
        }
    };
    let _ = app.emit("update-installing", json!({ "version": version }));
    let _ = std::fs::write(marker_path(), serde_json::to_vec(&version).unwrap_or_default());
    let r = u.install(&bytes);
    // Only reached when the installer didn't start, for example when the permission prompt was declined.
    let _ = std::fs::remove_file(marker_path());
    r.map_err(|_| "The installer didn't start. If Windows asked for permission, choose Yes to update.".to_string())
}
