// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, Theme, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::sync::{Mutex, mpsc, oneshot};

mod hotkeys;
mod tray;
mod update;
mod window_state;

static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
/// Hidden until the page draws its first real state, so it opens on the right page.
static SHOW_WHEN_READY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default, PartialEq)]
struct Shown {
    on: bool,
    server: Option<String>,
    /// The kill switch blocks traffic until VPN mode runs again.
    blocked: bool,
}

static SHOWN: std::sync::Mutex<Option<Shown>> = std::sync::Mutex::new(None);

fn in_background(app: &AppHandle) -> bool {
    match app.get_webview_window("main") {
        Some(w) => !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) || !w.is_focused().unwrap_or(false),
        None => true,
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Notifies only when the state changes while the window is out of sight.
fn on_state(app: &AppHandle, snap: &Value) {
    tray::on_snapshot(app, snap);
    let c = tray::Conn::from_snapshot(snap);
    let (on, blocked) = (c.on, c.blocked);
    let server = c.live_name().map(String::from);
    let now = Shown { on, server: server.clone(), blocked };
    let before = {
        let mut g = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref() == Some(&now) {
            return;
        }
        g.replace(now.clone())
    };
    // The first state after start isn't news, and a window in front already shows it.
    let Some(before) = before else { return };
    if !in_background(app) {
        return;
    }
    let l = tray::labels();
    let name = server.unwrap_or_else(|| l.get("the_server").to_string());
    let mode = l.get(match c.mode {
        tray::Mode::Vpn => "vpn_mode",
        tray::Mode::System => "whole_pc",
        tray::Mode::Ports => "app_ports",
    });
    let ms = l.ms(c.verified_ms);
    if blocked {
        if !before.blocked {
            notify(app, l.get("blocking"), l.get("blocking_body"));
        }
        return;
    }
    let body = |key: &str| l.fill(key, &[("mode", mode), ("ms", &ms)]);
    match (before.on, on) {
        (false, true) => notify(app, &l.fill("connected", &[("name", &name)]), &body("connected_body")),
        (true, true) => notify(app, &l.fill("switched", &[("name", &name)]), &body("switched_body")),
        (true, false) => notify(app, l.get("disconnected"), l.get("disconnected_body")),
        (false, false) => {}
    }
}

fn refresh_tray_update(app: &AppHandle) {
    tray::refresh(app, false);
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Engine {
    next: AtomicU64,
    tx: Mutex<Option<mpsc::UnboundedSender<String>>>,
    pending: Pending,
    connected: AtomicBool,
}

fn vpnd_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VPND_PATH") {
        return Some(PathBuf::from(p));
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let candidates = [
        exe_dir.join("tunrayd.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/target/release/tunrayd.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/target/debug/tunrayd.exe"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn spawn_vpnd() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    let bin = vpnd_path().ok_or("The engine (tunrayd.exe) is missing from the install folder")?;
    std::process::Command::new(bin).creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS).spawn().map_err(|e| format!("Couldn't start the engine: {e}"))?;
    Ok(())
}

async fn open_pipe(spawn: bool) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, String> {
    let name = vpn_ipc::pipe_name();
    let mut spawned = !spawn;
    for _ in 0..240 {
        match ClientOptions::new().open(&name) {
            // Another account could create this pipe name first. Only trust an engine running as this user.
            Ok(c) if !vpn_ipc::win::pipe_server_is_same_user(&c) => return Err("Another account on this PC is holding TunRay's engine connection".into()),
            Ok(c) => return Ok(c),
            Err(e) if e.raw_os_error() == Some(231) => {}
            Err(_) if !spawned => {
                spawn_vpnd()?;
                spawned = true;
            }
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    Err("The engine didn't start in time".into())
}

async fn run(app: AppHandle) {
    let mut first = true;
    loop {
        let client = match open_pipe(true).await {
            Ok(c) => c,
            Err(e) => {
                let _ = app.emit("vpnd-status", json!({ "connected": false, "error": e }));
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let (read, mut write) = tokio::io::split(client);
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let engine = app.state::<Engine>();
        *engine.tx.lock().await = Some(tx);
        engine.connected.store(true, Ordering::Relaxed);
        let _ = app.emit("vpnd-status", json!({ "connected": true, "reconnected": !first }));
        first = false;
        tray::on_engine_link(&app);
        let writer = tokio::spawn(async move {
            while let Some(mut line) = rx.recv().await {
                line.push('\n');
                if write.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let pending = engine.pending.clone();
        let mut lines = BufReader::new(read).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(id) = msg.get("id").and_then(Value::as_u64) {
                if let Some(w) = pending.lock().await.remove(&id) {
                    let _ = w.send(msg);
                }
            } else if let Some(ev) = msg.get("event") {
                match ev["type"].as_str() {
                    Some("state") => on_state(&app, &ev["snapshot"]),
                    Some("notice") => tray::on_notice(&app, ev),
                    Some("traffic") => tray::on_traffic(&app, ev),
                    _ => {}
                }
                let _ = app.emit("vpnd-event", ev);
            }
        }
        writer.abort();
        *engine.tx.lock().await = None;
        engine.connected.store(false, Ordering::Relaxed);
        for (_, w) in pending.lock().await.drain() {
            let _ = w.send(json!({ "ok": false, "data": "The engine stopped" }));
        }
        let _ = app.emit("vpnd-status", json!({ "connected": false }));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// Set VPN_TRACE to a file path to log how long each start-up stage took.
#[tauri::command]
fn app_ready(app: AppHandle, stage: String, origin: Option<f64>) {
    trace(&stage, origin);
    if stage == "servers" && SHOW_WHEN_READY.swap(false, Ordering::SeqCst) {
        show_main(&app);
        trace("shown", None);
    }
}

fn trace(stage: &str, origin: Option<f64>) {
    if let Some(path) = std::env::var_os("VPN_TRACE") {
        use std::io::Write;
        let ms = START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{stage} {ms} {} {}", vpn_ipc::now_ms(), origin.unwrap_or(0.0) as u64);
        }
    }
}

/// Only web and Telegram links are accepted.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    let ok = (url.starts_with("https://") || url.starts_with("http://") || url.starts_with("tg://")) && url.len() <= 2048 && !url.chars().any(|c| c.is_control() || c == '"');
    if !ok {
        return Err("Not a web link".into());
    }
    std::process::Command::new("explorer").arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The page's theme, kept so a window built again after the tray unload opens in it.
static THEME: std::sync::Mutex<Option<(Option<Theme>, Color)>> = std::sync::Mutex::new(None);

/// The title bar theme and the colour shown before the page paints, matching the page's --bg.
/// When the page follows Windows the window theme stays unset: a set theme also pins the
/// webview's prefers-color-scheme, and the page could then never see Windows change.
fn theme_paint(theme: &str, follow: bool) -> Option<(Option<Theme>, Color)> {
    let (theme, bg) = match theme {
        "light" => (Theme::Light, Color(0xf5, 0xf5, 0xf7, 0xff)),
        "dark" => (Theme::Dark, Color(0x14, 0x14, 0x16, 0xff)),
        _ => return None,
    };
    Some((if follow { None } else { Some(theme) }, bg))
}

fn paint_window(w: &WebviewWindow, (theme, bg): (Option<Theme>, Color)) {
    let _ = w.set_theme(theme);
    let _ = w.set_background_color(Some(bg));
}

#[tauri::command]
fn set_window_theme(window: WebviewWindow, theme: String, follow: bool) -> Result<(), String> {
    let paint = theme_paint(&theme, follow).ok_or("Unknown theme")?;
    if let Ok(mut saved) = THEME.lock() {
        *saved = Some(paint);
    }
    paint_window(&window, paint);
    Ok(())
}

/// Only diagnostics reports and backups are accepted.
#[tauri::command]
fn reveal_report(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let ours = (name.starts_with("tunray-diagnostics-") && name.ends_with(".txt")) || (name.starts_with("tunray-backup-") && name.ends_with(".json"));
    if !(ours && p.is_file()) {
        return Err("Not a diagnostics report or backup".into());
    }
    // Explorer wants /select,"path" as one raw argument. Normal quoting breaks paths with spaces.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Only on Windows".into())
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "TunRay";
const OLD_RUN_NAME: &str = "vpn-app";

#[tauri::command]
fn get_autostart() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
    let _ = key.delete_value(OLD_RUN_NAME);
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(RUN_NAME, &format!("\"{}\" --tray", exe.display())).map_err(|e| e.to_string())
    } else {
        match key.delete_value(RUN_NAME) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

#[tauri::command]
fn link_status(engine: State<'_, Engine>) -> Value {
    json!({ "connected": engine.connected.load(Ordering::Relaxed) })
}

#[tauri::command]
async fn rpc(engine: State<'_, Engine>, req: Value) -> Result<Value, String> {
    call(&engine, req, Duration::from_secs(120)).await
}

async fn call(engine: &Engine, req: Value, wait: Duration) -> Result<Value, String> {
    let id = engine.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    engine.pending.lock().await.insert(id, tx);
    let line = serde_json::to_string(&json!({ "id": id, "req": req })).map_err(|e| e.to_string())?;
    let sent = engine.tx.lock().await.as_ref().map(|t| t.send(line).is_ok()).unwrap_or(false);
    if !sent {
        engine.pending.lock().await.remove(&id);
        return Err("Not connected to the engine yet".into());
    }
    let reply = tokio::time::timeout(wait, rx).await.map_err(|_| "The engine didn't answer".to_string())?.map_err(|_| "The engine stopped".to_string())?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("data").cloned().unwrap_or(Value::Null))
    } else {
        let data = reply.get("data");
        let msg = data.and_then(|d| d.get("message")).and_then(Value::as_str).or_else(|| data.and_then(Value::as_str));
        Err(msg.unwrap_or("The engine refused the request").to_string())
    }
}

/// Asks WebView2 to free memory and suspend the page while the window is hidden in the tray.
fn set_background(w: &WebviewWindow, background: bool) {
    let _ = w.with_webview(move |wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows::core::Interface;
        let controller = wv.controller();
        let _ = controller.SetIsVisible(!background);
        let Ok(core) = controller.CoreWebView2() else { return };
        if let Ok(c) = core.cast::<ICoreWebView2_19>() {
            let level = if background { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
            let _ = c.SetMemoryUsageTargetLevel(level);
        }
        if background && let Ok(c) = core.cast::<ICoreWebView2_3>() {
            let _ = c.TrySuspend(None);
        }
    });
}

/// Bumped whenever the window is shown or hidden, so a stale unload timer does nothing.
static HIDE_GEN: AtomicU64 = AtomicU64::new(0);

fn unload_after() -> Duration {
    let secs = std::env::var("VPN_TRAY_UNLOAD_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    Duration::from_secs(secs)
}

/// 1280 x 800 centred above the taskbar where that fits, smaller on small or scaled screens.
fn fit_to_screen(w: &WebviewWindow) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let Some(m) = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten()) else { return };
    let (Ok(inner), Ok(outer)) = (w.inner_size(), w.outer_size()) else { return };
    let area = *m.work_area();
    let s = m.scale_factor();
    let px = |v: f64| (v * s).round() as u32;
    let (frame_w, frame_h) = (outer.width.saturating_sub(inner.width), outer.height.saturating_sub(inner.height));
    let margin = px(24.0);
    let width = (px(1280.0) + frame_w).min(area.size.width.saturating_sub(2 * margin)).max(frame_w + px(640.0));
    let height = (px(800.0) + frame_h).min(area.size.height.saturating_sub(2 * margin)).max(frame_h + px(480.0));
    let (inner_w, inner_h) = (width - frame_w, height - frame_h);
    let _ = w.set_min_size(Some(PhysicalSize::new(px(960.0).min(inner_w), px(600.0).min(inner_h))));
    let _ = w.set_size(PhysicalSize::new(inner_w, inner_h));
    let x = area.position.x + (area.size.width.saturating_sub(width) / 2) as i32;
    let y = area.position.y + (area.size.height.saturating_sub(height) / 2) as i32;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

/// Puts the window where it was last time, or fits it to the screen when that place is gone.
fn place(w: &WebviewWindow) {
    use tauri::{LogicalSize, PhysicalPosition, PhysicalSize};
    let Some(saved) = window_state::get().window else { return fit_to_screen(w) };
    let areas: Vec<window_state::Area> = w
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let a = m.work_area();
            window_state::Area { rect: window_state::Rect { x: a.position.x, y: a.position.y, width: a.size.width, height: a.size.height }, scale: m.scale_factor() }
        })
        .collect();
    let (Some((r, scale)), Ok(inner), Ok(outer)) = (window_state::restore(&saved, &areas, (960.0, 600.0)), w.inner_size(), w.outer_size()) else { return fit_to_screen(w) };
    let (frame_w, frame_h) = (outer.width.saturating_sub(inner.width), outer.height.saturating_sub(inner.height));
    let (inner_w, inner_h) = (r.width.saturating_sub(frame_w).max(1), r.height.saturating_sub(frame_h).max(1));
    let _ = w.set_min_size(Some(LogicalSize::new(960f64.min(inner_w as f64 / scale), 600f64.min(inner_h as f64 / scale))));
    // Moved first: landing on a monitor with another scale makes Windows resize the window.
    let _ = w.set_position(PhysicalPosition::new(r.x, r.y));
    let _ = w.set_size(PhysicalSize::new(inner_w, inner_h));
    MAXIMIZE_ON_SHOW.store(saved.maximized, Ordering::Relaxed);
}

/// Maximizing a hidden window would show it, so that waits for the first show.
static MAXIMIZE_ON_SHOW: AtomicBool = AtomicBool::new(false);
/// Bumped on every move or resize, so only the last one in a burst is saved.
static SAVE_GEN: AtomicU64 = AtomicU64::new(0);

/// Remembers the window's place. A minimized window isn't saved, and a maximized one keeps its normal rect.
fn capture(w: &WebviewWindow) {
    if w.is_minimized().unwrap_or(true) {
        return;
    }
    // A maximize still waiting for the first show counts, or a --tray start would forget it.
    let maximized = w.is_maximized().unwrap_or(false) || MAXIMIZE_ON_SHOW.load(Ordering::Relaxed);
    let (Ok(pos), Ok(size), Ok(scale)) = (w.outer_position(), w.outer_size(), w.scale_factor()) else { return };
    let rect = window_state::Rect { x: pos.x, y: pos.y, width: size.width, height: size.height };
    window_state::update(|s| match (&mut s.window, maximized) {
        (Some(saved), true) => saved.maximized = true,
        _ => s.window = Some(window_state::Saved { rect, maximized, scale }),
    });
}

/// Saves half a second after moving or resizing stops, off the event loop.
fn save_soon(w: &WebviewWindow) {
    let mine = SAVE_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let w = w.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if SAVE_GEN.load(Ordering::Relaxed) == mine {
            capture(&w);
        }
    });
}

fn show_main(app: &AppHandle) {
    HIDE_GEN.fetch_add(1, Ordering::Relaxed);
    let w = match app.get_webview_window("main") {
        Some(w) => w,
        None => match app.config().app.windows.first().map(|c| WebviewWindowBuilder::from_config(app, c).and_then(|b| b.build())) {
            Some(Ok(w)) => {
                place(&w);
                if let Some(paint) = THEME.lock().ok().and_then(|t| *t) {
                    paint_window(&w, paint);
                }
                w
            }
            _ => return,
        },
    };
    set_background(&w, false);
    let _ = w.unminimize();
    if MAXIMIZE_ON_SHOW.swap(false, Ordering::Relaxed) {
        let _ = w.maximize();
    }
    let _ = w.show();
    let _ = w.set_focus();
    update::on_window_shown(app);
}

fn hide_main(w: &WebviewWindow) {
    let mine = HIDE_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    capture(w);
    let _ = w.hide();
    set_background(w, true);
    let app = w.app_handle().clone();
    // A hidden page can't end its own key recording, so the global shortcuts come back here.
    let resume = app.clone();
    tauri::async_runtime::spawn_blocking(move || hotkeys::resume(&resume));
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(unload_after()).await;
        if HIDE_GEN.load(Ordering::Relaxed) == mine
            && let Some(w) = app.get_webview_window("main")
        {
            let _ = w.destroy();
        }
    });
}

/// Stops the engine too, so nothing keeps running unseen.
async fn quit(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        capture(&w);
        let _ = w.hide();
    }
    let engine = app.state::<Engine>();
    let (tx, rx) = oneshot::channel();
    let id = engine.next.fetch_add(1, Ordering::Relaxed);
    engine.pending.lock().await.insert(id, tx);
    let line = json!({ "id": id, "req": { "type": "shutdown" } }).to_string();
    if engine.tx.lock().await.as_ref().is_some_and(|t| t.send(line).is_ok()) {
        let _ = tokio::time::timeout(Duration::from_secs(3), rx).await;
    }
    app.exit(0);
}

fn main() {
    START.get_or_init(std::time::Instant::now);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(hotkeys::on_shortcut).build())
        .on_window_event(|w, e| {
            if let WindowEvent::Moved(_) | WindowEvent::Resized(_) = e
                && let Some(wv) = w.app_handle().get_webview_window(w.label())
            {
                save_soon(&wv);
            }
            if let WindowEvent::Destroyed = e
                && w.label() == "main"
            {
                let app = w.app_handle().clone();
                tray::on_window_gone(&app);
                tauri::async_runtime::spawn_blocking(move || hotkeys::resume(&app));
            }
            if let WindowEvent::CloseRequested { api, .. } = e
                && let Some(wv) = w.app_handle().get_webview_window(w.label())
            {
                api.prevent_close();
                capture(&wv);
                // Hide at once. Staying in the tray or quitting is decided right after.
                let _ = wv.hide();
                let app = w.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let conn = call(&app.state::<Engine>(), json!({ "type": "get_state" }), Duration::from_millis(800)).await.ok().and_then(|v| v.get("conn").cloned());
                    let phase = conn.as_ref().and_then(|c| c["phase"].as_str().map(String::from));
                    // Quitting would lift the kill switch's block, so a blocking app stays in the tray too.
                    let blocked = conn.as_ref().is_some_and(|c| c["blocked"].as_bool() == Some(true));
                    if blocked || matches!(phase.as_deref(), Some("on") | Some("connecting")) {
                        hide_main(&wv);
                    } else {
                        quit(app).await;
                    }
                });
            }
        })
        .manage(Engine { next: AtomicU64::new(1), tx: Mutex::new(None), pending: Arc::default(), connected: AtomicBool::new(false) })
        .manage(update::Updates::load(env!("CARGO_PKG_VERSION")))
        .invoke_handler(tauri::generate_handler![
            rpc,
            link_status,
            app_ready,
            reveal_report,
            open_link,
            get_autostart,
            set_autostart,
            set_window_theme,
            tray::set_tray_labels,
            tray::take_tray_request,
            tray::watch_traffic,
            tray::get_tray_speed,
            tray::set_tray_speed,
            hotkeys::get_hotkeys,
            hotkeys::set_hotkey,
            hotkeys::pause_hotkeys,
            update::update_state,
            update::update_set_auto,
            update::update_check,
            update::update_restart
        ])
        .setup(|app| {
            if let Some(path) = std::env::var_os("VPN_TRACE") {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "setup {} {} 0", START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0), vpn_ipc::now_ms());
                }
            }
            tauri::async_runtime::spawn(run(app.handle().clone()));
            update::start(app.handle().clone());
            // Off the main thread: registering waits for it.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || hotkeys::start(&handle));
            // Started with Windows: stay in the tray until the user opens the window.
            if let Some(w) = app.get_webview_window("main") {
                place(&w);
                let updated = app.state::<update::Updates>().just_updated();
                if updated || !std::env::args().any(|a| a == "--tray") {
                    // Shown once the page draws the engine's first state, so it never opens blank.
                    // After 4 s it opens anyway and the page says it's starting.
                    SHOW_WHEN_READY.store(true, Ordering::SeqCst);
                    let handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                        if SHOW_WHEN_READY.swap(false, Ordering::SeqCst) {
                            show_main(&handle);
                            trace("shown after the 4 s wait", None);
                        }
                    });
                }
            }
            let mut tray = TrayIconBuilder::with_id("main").tooltip(tray::labels().get("tip_off")).show_menu_on_left_click(false);
            if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-off.png")) {
                tray = tray.icon(icon);
            }
            tray.on_menu_event(|app, e| tray::on_menu(app, e.id.as_ref()))
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            tray::refresh(app.handle(), true);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start the app")
        .run(|_, e| {
            // Unloading the window must not end the app. Only Quit in the tray does.
            if let RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_paint_matches_the_page_background() {
        assert_eq!(theme_paint("light", false), Some((Some(Theme::Light), Color(0xf5, 0xf5, 0xf7, 0xff))));
        assert_eq!(theme_paint("dark", false), Some((Some(Theme::Dark), Color(0x14, 0x14, 0x16, 0xff))));
        assert_eq!(theme_paint("system", false), None);
        assert_eq!(theme_paint("", true), None);
    }

    #[test]
    fn following_windows_leaves_the_window_theme_unset() {
        assert_eq!(theme_paint("light", true), Some((None, Color(0xf5, 0xf5, 0xf7, 0xff))));
        assert_eq!(theme_paint("dark", true), Some((None, Color(0x14, 0x14, 0x16, 0xff))));
    }
}
