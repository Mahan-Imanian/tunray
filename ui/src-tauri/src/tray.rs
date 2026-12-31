// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The tray menu, its tooltip and the shell's notifications, in the app's language.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::window_state;

/// Every text the shell shows, with its English. The page sends the translations, using the
/// English as the key, so ui/src/app/tray.ts lists the same English.
const TEXT: &[(&str, &str)] = &[
    ("open", "Open TunRay"),
    ("connect", "Connect"),
    ("disconnect", "Disconnect"),
    ("connect_to", "Connect to"),
    ("no_servers", "No working servers yet"),
    ("mode", "Mode"),
    ("app_ports", "App ports"),
    ("whole_pc", "Whole PC"),
    ("vpn_mode", "VPN mode"),
    ("quit", "Quit (disconnects)"),
    ("update", "Restart to update to {version}"),
    ("tip_on", "TunRay · Connected through {name}"),
    ("tip_blocked", "TunRay · Blocked until VPN mode reconnects"),
    ("tip_stopped", "TunRay · Blocked by the kill switch"),
    ("tip_off", "TunRay · Not protected"),
    ("tip_speed", "Down {down} · Up {up}"),
    ("the_server", "the server"),
    ("connected", "Connected to {name}"),
    ("connected_body", "{mode}{ms}"),
    ("switched", "Switched to {name}"),
    ("switched_body", "Still connected · {mode}{ms}"),
    ("disconnected", "TunRay disconnected"),
    ("disconnected_body", "Traffic now goes out directly, without the VPN."),
    ("retrying", "TunRay is reconnecting"),
    ("retrying_body", "VPN mode stopped, and traffic goes out directly until it's back."),
    ("blocking", "TunRay is blocking traffic"),
    ("blocking_body", "The kill switch blocks traffic until VPN mode runs again or you disconnect."),
    ("gave_up", "TunRay stopped trying to reconnect"),
    ("gave_up_body", "Traffic goes out directly, without the VPN. Connect to try again."),
    ("gave_up_blocked_body", "The internet stays blocked until you connect, disconnect or turn off the kill switch."),
    ("failed", "{name} didn't connect"),
    ("failed_body", "Open TunRay to see why."),
    ("mode_failed", "TunRay didn't change the mode"),
    ("update_ready", "TunRay {version} is ready"),
    ("update_ready_body", "Restart TunRay from the tray menu to update."),
    ("update_failed", "TunRay didn't update"),
];

/// The page's translations. A missing, empty or overlong one falls back to English.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Labels {
    text: HashMap<String, String>,
    rtl: bool,
}

impl Labels {
    pub fn from_value(v: &Value) -> Self {
        let text = TEXT
            .iter()
            .filter_map(|(k, _)| {
                let s = v.get(*k)?.as_str()?.trim();
                (!s.is_empty() && s.chars().count() <= 200 && !s.chars().any(char::is_control)).then(|| (k.to_string(), s.to_string()))
            })
            .collect();
        Self { text, rtl: v.get("dir").and_then(Value::as_str) == Some("rtl") }
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.text.get(key).map(String::as_str).or_else(|| TEXT.iter().find(|(k, _)| *k == key).map(|(_, en)| *en)).unwrap_or(key)
    }

    /// Fills {name}-style blanks.
    pub fn fill(&self, key: &str, vars: &[(&str, &str)]) -> String {
        vars.iter().fold(self.get(key).to_string(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v))
    }

    /// A delay like " · 120 ms", kept left to right inside right-to-left text.
    pub fn ms(&self, ms: Option<u64>) -> String {
        match ms {
            Some(m) if self.rtl => format!(" · \u{2066}{m} ms\u{2069}"),
            Some(m) => format!(" · {m} ms"),
            None => String::new(),
        }
    }

    /// The live speed for the tooltip, each rate kept left to right inside right-to-left text.
    pub fn speed(&self, up: u64, down: u64) -> String {
        let wrap = |b: u64| if self.rtl { format!("\u{2066}{}\u{2069}", rate(b)) } else { rate(b) };
        self.fill("tip_speed", &[("down", &wrap(down)), ("up", &wrap(up))])
    }
}

/// Bytes a second as the window shows them: B/s, KB/s or MB/s, in steps of 1000.
pub fn rate(bytes_per_sec: u64) -> String {
    match bytes_per_sec {
        b if b < 1_000 => format!("{b} B/s"),
        // Below 999.5 KB/s, which would round up to "1000 KB/s".
        b if b < 999_500 => format!("{} KB/s", (b as f64 / 1e3).round()),
        b => format!("{:.1} MB/s", b as f64 / 1e6),
    }
}

static LABELS: Mutex<Option<Labels>> = Mutex::new(None);

pub fn labels() -> Labels {
    let mut g = LABELS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| window_state::get().tray.as_ref().map(Labels::from_value).unwrap_or_default()).clone()
}

/// The page sends this on start and whenever the language changes. It's kept, so the tray
/// speaks the language before the page loads again after the tray unload.
#[tauri::command]
pub fn set_tray_labels(app: AppHandle, labels: Value) {
    let parsed = Labels::from_value(&labels);
    *LABELS.lock().unwrap_or_else(|e| e.into_inner()) = Some(parsed);
    let mut keep = serde_json::Map::new();
    for (k, _) in TEXT {
        if let Some(s) = labels.get(*k).and_then(Value::as_str) {
            keep.insert(k.to_string(), json!(s));
        }
    }
    if let Some(d) = labels.get("dir").and_then(Value::as_str) {
        keep.insert("dir".into(), json!(d));
    }
    window_state::update(|s| s.tray = Some(Value::Object(keep)));
    refresh(&app, false);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Ports,
    System,
    Vpn,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub id: String,
    pub name: String,
    /// It can be connected to from the tray: not failed, not waiting for a password, not OpenVPN outside VPN mode.
    pub usable: bool,
    /// The last real test's delay, when it passed.
    pub ms: Option<u64>,
    /// The switching rules keep TunRay from picking it on its own.
    pub by_hand: bool,
}

/// What the tray needs from the engine's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conn {
    pub servers: Vec<Server>,
    pub on: bool,
    pub connecting: bool,
    pub blocked: bool,
    /// VPN mode is off and TunRay keeps trying to turn it back on, so Disconnect ends that.
    pub retrying: bool,
    /// TunRay stopped trying. The kill switch may still block.
    pub gave_up: bool,
    pub live: Option<String>,
    pub mode: Mode,
    /// Whole PC is wanted. It stays set under VPN mode, so leaving VPN mode for App ports has to clear it.
    pub system_proxy: bool,
    pub verified_ms: Option<u64>,
}

fn failed(r: &Value) -> bool {
    matches!(r["result"].as_str(), Some("failed") | Some("unsupported"))
}

impl Conn {
    pub fn from_snapshot(snap: &Value) -> Self {
        let conn = &snap["conn"];
        let mode = if conn["vpn_mode"].as_bool() == Some(true) {
            Mode::Vpn
        } else if conn["system_proxy"].as_bool() == Some(true) {
            Mode::System
        } else {
            Mode::Ports
        };
        let servers = snap["servers"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|s| {
                        let id = s["id"].as_str()?.to_string();
                        let (real, ping) = (&s["real"], &s["ping"]);
                        let bad = failed(real) || (real.is_null() && failed(ping));
                        let vpn_only = s["vpn_only"].as_bool() == Some(true) && mode != Mode::Vpn;
                        let no_auth = s["needs_auth"].as_bool() == Some(true) && s["has_auth"].as_bool() != Some(true);
                        let ms = if real["result"].as_str() == Some("ok") { real["ms"].as_u64() } else { None };
                        Some(Server { id, name: s["name"].as_str().unwrap_or_default().to_string(), usable: !bad && !vpn_only && !no_auth, ms, by_hand: s["by_hand"].as_bool() == Some(true) })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let phase = conn["phase"].as_str();
        let on = phase == Some("on");
        Self {
            servers,
            on,
            connecting: phase == Some("connecting"),
            blocked: !on && conn["blocked"].as_bool() == Some(true),
            retrying: !on && conn["retrying"].as_bool() == Some(true),
            gave_up: !on && conn["gave_up"].as_bool() == Some(true),
            live: if on { conn["live_id"].as_str().map(String::from) } else { None },
            mode,
            system_proxy: conn["system_proxy"].as_bool() == Some(true),
            verified_ms: conn["verified_ms"].as_u64(),
        }
    }

    pub fn live_name(&self) -> Option<&str> {
        let id = self.live.as_deref()?;
        self.servers.iter().find(|s| s.id == id).map(|s| s.name.as_str())
    }
}

const RECENT_SHOWN: usize = 5;
const FASTEST_SHOWN: usize = 3;
const RECENT_KEPT: usize = 10;

/// The "Connect to" list: up to 5 servers used lately, then the 3 fastest from the last test that
/// aren't already listed. Servers that failed or can't connect from the tray are left out.
/// Returns the list and how many of it are recent.
pub fn choices(engine: &Conn, recent: &[String]) -> (Vec<Server>, usize) {
    let usable = |id: &str| engine.servers.iter().find(|s| s.id == id && s.usable);
    let mut out: Vec<Server> = Vec::new();
    for id in recent {
        if out.len() == RECENT_SHOWN {
            break;
        }
        if let Some(s) = usable(id)
            && !out.iter().any(|o| o.id == s.id)
        {
            out.push(s.clone());
        }
    }
    let split = out.len();
    let mut fast: Vec<&Server> = engine.servers.iter().filter(|s| s.usable && s.ms.is_some() && !out.iter().any(|o| o.id == s.id)).collect();
    fast.sort_by_key(|s| s.ms);
    out.extend(fast.into_iter().take(FASTEST_SHOWN).cloned());
    (out, split)
}

/// What Connect in the tray picks: the server used last, then a recent one, then the fastest. True when it's TunRay's
/// own pick, which has to fit the switching rules.
pub fn connect_target(engine: &Conn, last: Option<&str>, recent: &[String]) -> Option<(String, bool)> {
    let usable = |id: &str| engine.servers.iter().find(|s| s.id == id && s.usable);
    if let Some(s) = last.and_then(usable) {
        return Some((s.id.clone(), false));
    }
    recent
        .iter()
        .filter_map(|id| usable(id))
        .find(|s| !s.by_hand)
        .or_else(|| {
            engine
                .servers
                .iter()
                .filter(|s| s.usable && !s.by_hand && s.ms.is_some())
                .min_by_key(|s| s.ms)
        })
        .map(|s| (s.id.clone(), true))
}

/// The newest server goes first, once.
pub fn remember(recent: &mut Vec<String>, id: &str) {
    recent.retain(|r| r != id);
    recent.insert(0, id.to_string());
    recent.truncate(RECENT_KEPT);
}

/// Everything the menu shows. The menu is built again only when this changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub update: Option<String>,
    pub open: String,
    pub toggle: String,
    pub active: bool,
    pub can_connect: bool,
    pub connect_to: String,
    pub empty: String,
    pub servers: Vec<(String, String, bool)>,
    pub split: usize,
    pub mode: String,
    pub modes: [(String, bool, bool); 3],
    pub quit: String,
    pub tip: String,
    pub on: bool,
}

/// A literal & in a Windows menu needs doubling, or it marks a shortcut letter.
fn menu_text(s: &str) -> String {
    let short: String = if s.chars().count() > 48 { s.chars().take(47).chain(['…']).collect() } else { s.to_string() };
    short.replace('&', "&&")
}

fn set_tip(tray: &tauri::tray::TrayIcon, tip: &str) {
    let _ = tray.set_tooltip(Some(tip));
    // Linux trays have no tooltip, so the speed goes beside the icon.
    #[cfg(target_os = "linux")]
    let _ = tray.set_title(Some(tip.split_once('\n').map_or("", |(_, speed)| speed)));
}

/// The most UTF-16 units a Windows tray tooltip shows.
const TIP_MAX: usize = 127;

/// `rates` is the live (up, down) speed, shown in the tooltip while connected.
pub fn view(l: &Labels, e: &Conn, recent: &[String], update: Option<&str>, rates: Option<(u64, u64)>) -> View {
    let (list, split) = choices(e, recent);
    let servers = list
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let text = if i >= split { format!("{}{}", s.name, l.ms(s.ms)) } else { s.name.clone() };
            (s.id.clone(), menu_text(&text), e.live.as_deref() == Some(s.id.as_str()))
        })
        .collect();
    let active = e.on || e.connecting || e.blocked || e.retrying;
    let name = e.live_name().map(String::from).unwrap_or_else(|| l.get("the_server").to_string());
    let tip = if e.on {
        let mut tip = l.fill("tip_on", &[("name", &name)]);
        match rates {
            Some((up, down)) => {
                let speed = l.speed(up, down);
                // Windows cuts a tooltip after 127 characters, so a long server name gives way to the speed.
                let room = TIP_MAX.saturating_sub(speed.encode_utf16().count() + 1);
                let mut short: Vec<char> = name.chars().collect();
                while tip.encode_utf16().count() > room && !short.is_empty() {
                    short.pop();
                    tip = l.fill("tip_on", &[("name", &format!("{}…", short.iter().collect::<String>()))]);
                }
                format!("{tip}\n{speed}")
            }
            None => tip,
        }
    } else if e.blocked {
        l.get(if e.gave_up { "tip_stopped" } else { "tip_blocked" }).to_string()
    } else {
        l.get("tip_off").to_string()
    };
    // While the kill switch blocks, only VPN mode can be picked, like in the window.
    let mode_item = |key: &str, m: Mode| (menu_text(l.get(key)), e.mode == m, m == Mode::Vpn || !e.blocked || e.mode == m);
    View {
        update: update.map(|v| menu_text(&l.fill("update", &[("version", v)]))),
        open: menu_text(l.get("open")),
        toggle: menu_text(l.get(if active { "disconnect" } else { "connect" })),
        active,
        // Connect asks the engine for the server used last, so any usable server is enough here.
        can_connect: active || e.servers.iter().any(|s| s.usable),
        connect_to: menu_text(l.get("connect_to")),
        empty: menu_text(l.get("no_servers")),
        servers,
        split,
        mode: menu_text(l.get("mode")),
        modes: [mode_item("app_ports", Mode::Ports), mode_item("whole_pc", Mode::System), mode_item("vpn_mode", Mode::Vpn)],
        quit: menu_text(l.get("quit")),
        // Windows cuts tray tooltips at 127 characters.
        tip: tip.chars().take(127).collect(),
        on: e.on,
    }
}

/// The engine's latest state, the view on screen, and the menus kept alive while one may be open.
struct Live {
    conn: Conn,
    shown: Option<View>,
    menus: Vec<Menu<Wry>>,
    /// The latest (up, down) speed, kept only while the tooltip shows it.
    rates: Option<(u64, u64)>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    conn: Conn { servers: Vec::new(), on: false, connecting: false, blocked: false, retrying: false, gave_up: false, live: None, mode: Mode::Ports, system_proxy: false, verified_ms: None },
    shown: None,
    menus: Vec::new(),
    rates: None,
});

fn live() -> std::sync::MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn conn() -> Conn {
    live().conn.clone()
}

/// Called with every state from the engine.
pub fn on_snapshot(app: &AppHandle, snap: &Value) {
    let e = Conn::from_snapshot(snap);
    if let Some(id) = &e.live {
        let id = id.clone();
        // The tray's connect went through, so a later failure isn't one to report as the tray's.
        TRAY_CONNECT.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(_, want)| *want == id);
        window_state::update(|s| remember(&mut s.recent, &id));
    }
    live().conn = e;
    sync_traffic(app);
    refresh(app, false);
}

/// Builds the menu again when what it shows changed, or always with `force` (a check item
/// flips itself when clicked, so a click puts it back).
pub fn refresh(app: &AppHandle, force: bool) {
    let update = app.try_state::<crate::update::Updates>().and_then(|u| u.ready_version());
    let recent = window_state::get().recent;
    let l = labels();
    let (v, tip_only) = {
        let mut g = live();
        let v = view(&l, &g.conn, &recent, update.as_deref(), g.rates);
        if !force && g.shown.as_ref() == Some(&v) {
            return;
        }
        // The speed changes every second. The menu, which may be open, is built again only when it changed.
        let tip_only = !force && g.shown.as_ref().is_some_and(|s| View { tip: v.tip.clone(), ..s.clone() } == v);
        g.shown = Some(v.clone());
        (v, tip_only)
    };
    if tip_only {
        if let Some(tray) = app.tray_by_id("main") {
            set_tip(&tray, &v.tip);
        }
        return;
    }
    // Not shown after all, so the next refresh tries again instead of thinking it's on screen.
    let forget = |v: &View| {
        let mut g = live();
        if g.shown.as_ref() == Some(v) {
            g.shown = None;
        }
    };
    // Built without the lock held: building waits for the main thread, which may be handling a click.
    let Ok(menu) = build(app, &v) else { return forget(&v) };
    if live().shown.as_ref() != Some(&v) {
        // A newer state came in while this one was built, and its own refresh shows it.
        return;
    }
    let Some(tray) = app.tray_by_id("main") else { return forget(&v) };
    let _ = tray.set_menu(Some(menu.clone()));
    set_tip(&tray, &v.tip);
    let icon = if v.on { app.default_window_icon().cloned() } else { tauri::image::Image::from_bytes(include_bytes!("../icons/tray-off.png")).ok() };
    if let Some(icon) = icon {
        let _ = tray.set_icon(Some(icon));
    }
    // The menu replaced may still be open on screen, so it's dropped one rebuild later.
    let mut g = live();
    g.menus.push(menu);
    if g.menus.len() > 2 {
        g.menus.remove(0);
    }
}

fn build(app: &AppHandle, v: &View) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    if let Some(text) = &v.update {
        menu.append(&MenuItem::with_id(app, "update", text, true, None::<&str>)?)?;
    }
    menu.append(&MenuItem::with_id(app, "open", &v.open, true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "toggle", &v.toggle, v.can_connect, None::<&str>)?)?;
    let to = Submenu::new(app, &v.connect_to, true)?;
    if v.servers.is_empty() {
        to.append(&MenuItem::new(app, &v.empty, false, None::<&str>)?)?;
    }
    for (i, (id, text, live)) in v.servers.iter().enumerate() {
        if i == v.split && i > 0 {
            to.append(&PredefinedMenuItem::separator(app)?)?;
        }
        to.append(&CheckMenuItem::with_id(app, format!("srv:{id}"), text, true, *live, None::<&str>)?)?;
    }
    menu.append(&to)?;
    let modes = Submenu::new(app, &v.mode, true)?;
    for ((text, checked, enabled), id) in v.modes.iter().zip(["mode:ports", "mode:system", "mode:vpn"]) {
        modes.append(&CheckMenuItem::with_id(app, id, text, *enabled, *checked, None::<&str>)?)?;
    }
    menu.append(&modes)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", &v.quit, true, None::<&str>)?)?;
    Ok(menu)
}

/// The window's Overview is in sight and shows the live traffic.
static PAGE_TRAFFIC: AtomicBool = AtomicBool::new(false);
/// What the engine was last told about watching traffic. None after the link to it opened again.
static SENT_TRAFFIC: Mutex<Option<bool>> = Mutex::new(None);
/// One change at a time, so an older answer can't land after a newer one.
static TRAFFIC_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The engine reads its traffic counters only while this is true: the window shows them, or the tooltip does.
pub fn wants_traffic(page: bool, tray_speed: bool, on: bool) -> bool {
    page || (tray_speed && on)
}

/// Tells the engine to start or stop sending traffic when what's wanted changed.
pub fn sync_traffic(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _one = TRAFFIC_LOCK.lock().await;
        let tray_speed = window_state::get().tray_speed;
        let on = conn().on;
        if !(tray_speed && on) && live().rates.take().is_some() {
            refresh(&app, false);
        }
        let want = wants_traffic(PAGE_TRAFFIC.load(Ordering::SeqCst), tray_speed, on);
        if *SENT_TRAFFIC.lock().unwrap_or_else(|e| e.into_inner()) == Some(want) {
            return;
        }
        let sent = crate::call(&app.state::<crate::Engine>(), json!({ "type": "watch_traffic", "on": want }), Duration::from_secs(5)).await.is_ok();
        *SENT_TRAFFIC.lock().unwrap_or_else(|e| e.into_inner()) = sent.then_some(want);
    });
}

/// Until the engine answers again nobody knows whether it's still connected. A block can outlast it.
pub fn on_engine_gone(app: &AppHandle) {
    {
        let c = &mut live().conn;
        (c.on, c.connecting, c.live) = (false, false, None);
    }
    refresh(app, false);
}

/// The link to the engine opened again, and the new connection watches nothing yet.
pub fn on_engine_link(app: &AppHandle) {
    *SENT_TRAFFIC.lock().unwrap_or_else(|e| e.into_inner()) = None;
    sync_traffic(app);
}

/// The window went away, so its page can't watch anymore.
pub fn on_window_gone(app: &AppHandle) {
    PAGE_TRAFFIC.store(false, Ordering::SeqCst);
    sync_traffic(app);
}

/// A traffic event from the engine: the tooltip shows the speed when that setting is on.
pub fn on_traffic(app: &AppHandle, ev: &Value) {
    if !window_state::get().tray_speed || !conn().on {
        return;
    }
    let (up, down) = (ev["up_per_sec"].as_u64().unwrap_or(0), ev["down_per_sec"].as_u64().unwrap_or(0));
    live().rates = Some((up, down));
    refresh(app, false);
}

/// The page shows the live traffic, or stopped showing it.
#[tauri::command]
pub fn watch_traffic(app: AppHandle, on: bool) {
    PAGE_TRAFFIC.store(on, Ordering::SeqCst);
    sync_traffic(&app);
}

#[tauri::command]
pub fn get_tray_speed() -> bool {
    window_state::get().tray_speed
}

#[tauri::command]
pub fn set_tray_speed(app: AppHandle, enabled: bool) {
    window_state::update(|s| s.tray_speed = enabled);
    sync_traffic(&app);
}

/// A connect started from the tray, so a failure can be told while the window is out of sight.
static TRAY_CONNECT: Mutex<Option<(Instant, String)>> = Mutex::new(None);
/// VPN mode was picked in the tray. The window opens and turns it on, so its prompts and messages show.
static WANT_VPN: AtomicBool = AtomicBool::new(false);
/// The server to connect to once the window has set VPN mode's service up. Only a Mac needs that.
static WANT_CONNECT: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// The page asks for what the tray left for it.
#[tauri::command]
pub fn take_tray_request() -> Option<Value> {
    if let Some((id, auto)) = WANT_CONNECT.lock().unwrap_or_else(|e| e.into_inner()).take() {
        return Some(json!({ "type": "connect", "id": id, "auto": auto }));
    }
    WANT_VPN.swap(false, Ordering::SeqCst).then(|| json!({ "type": "vpn" }))
}

/// A failure notice from the engine. Told only for a connect started in the tray in the last minute.
pub fn on_notice(app: &AppHandle, ev: &Value) {
    if !matches!(ev["kind"].as_str(), Some("connect_failed" | "switch_failed" | "vpn_failed")) {
        return;
    }
    let recent = TRAY_CONNECT.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(at, _)| at.elapsed() < Duration::from_secs(60)).is_some();
    if !recent || !crate::in_background(app) {
        return;
    }
    let l = labels();
    let name = ev["server"].as_str().map(String::from).unwrap_or_else(|| l.get("the_server").to_string());
    crate::notify(app, &l.fill("failed", &[("name", &name)]), l.get("failed_body"));
}

/// `auto` is a server TunRay picked, so the engine may take another when it fails or its country breaks the rules.
fn connect(app: &AppHandle, id: String, auto: bool) {
    if conn().mode == Mode::Vpn && crate::platform::service_needs_setup() {
        *WANT_CONNECT.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, auto));
        crate::show_main(app);
        let _ = app.emit("tray-request", ());
        return;
    }
    *TRAY_CONNECT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), id.clone()));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if crate::call(&app.state::<crate::Engine>(), json!({ "type": "connect", "id": id, "auto": auto }), Duration::from_secs(10)).await.is_err() {
            let l = labels();
            let name = conn().servers.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_else(|| l.get("the_server").to_string());
            crate::notify(&app, &l.fill("failed", &[("name", &name)]), l.get("failed_body"));
        }
    });
}

/// The calls that leave for App ports or Whole PC, in the window's order: Whole PC first, then out of VPN mode.
fn mode_steps(e: &Conn, m: Mode) -> Vec<Value> {
    let mut steps = Vec::new();
    if e.system_proxy != (m == Mode::System) {
        steps.push(json!({ "type": "set_system_proxy", "enabled": m == Mode::System }));
    }
    if e.mode == Mode::Vpn {
        steps.push(json!({ "type": "set_vpn_mode", "enabled": false }));
    }
    steps
}

fn set_mode(app: &AppHandle, m: Mode) {
    let e = conn();
    if e.mode == m {
        return;
    }
    if m == Mode::Vpn {
        // Turning VPN mode on can need the service and its prompts, so the window does it.
        WANT_VPN.store(true, Ordering::SeqCst);
        crate::show_main(app);
        let _ = app.emit("tray-request", ());
        return;
    }
    if e.blocked {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let engine = app.state::<crate::Engine>();
        let mut res = Ok(Value::Null);
        for step in mode_steps(&e, m) {
            res = crate::call(&engine, step, Duration::from_secs(30)).await;
            if res.is_err() {
                break;
            }
        }
        if res.is_err() {
            let l = labels();
            crate::notify(&app, l.get("mode_failed"), l.get("failed_body"));
        }
    });
}

/// Connect or Disconnect in the tray, also run by the global shortcut.
pub fn toggle(app: &AppHandle) {
    let e = conn();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let engine = app.state::<crate::Engine>();
        if e.on || e.connecting || e.blocked || e.retrying {
            // Disconnect also lifts the kill switch's block.
            let _ = crate::call(&engine, json!({ "type": "disconnect" }), Duration::from_secs(5)).await;
            return;
        }
        let last = crate::call(&engine, json!({ "type": "get_settings" }), Duration::from_secs(2)).await.ok().and_then(|s| s["last_server"].as_str().map(String::from));
        match connect_target(&conn(), last.as_deref(), &window_state::get().recent) {
            Some((id, auto)) => connect(&app, id, auto),
            // Nothing to pick from the tray: the window shows the servers and why.
            None => crate::show_main(&app),
        }
    });
}

pub fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "open" => crate::show_main(app),
        "toggle" => toggle(app),
        "quit" => {
            tauri::async_runtime::spawn(crate::quit(app.clone()));
        }
        "update" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::update::restart(&app).await {
                    crate::notify(&app, labels().get("update_failed"), &e);
                }
            });
        }
        "mode:ports" => set_mode(app, Mode::Ports),
        "mode:system" => set_mode(app, Mode::System),
        "mode:vpn" => set_mode(app, Mode::Vpn),
        other => {
            if let Some(id) = other.strip_prefix("srv:") {
                // Picking the live server again changes nothing.
                if conn().live.as_deref() != Some(id) {
                    connect(app, id.to_string(), false);
                }
            }
        }
    }
    if id.starts_with("srv:") || id.starts_with("mode:") {
        refresh(app, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srv(id: &str, ms: Option<u64>, usable: bool) -> Server {
        Server { id: id.into(), name: format!("Server {id}"), usable, ms, by_hand: false }
    }

    fn engine_with(servers: Vec<Server>) -> Conn {
        Conn { servers, ..Default::default() }
    }

    fn ids(list: &[Server]) -> Vec<&str> {
        list.iter().map(|s| s.id.as_str()).collect()
    }

    #[test]
    fn recent_come_first_then_the_fastest_without_repeats() {
        let e = engine_with(vec![srv("a", Some(300), true), srv("b", Some(90), true), srv("c", Some(120), true), srv("d", None, true), srv("e", Some(50), true)]);
        let recent = vec!["d".to_string(), "a".to_string(), "d".to_string()];
        let (list, split) = choices(&e, &recent);
        assert_eq!(ids(&list), ["d", "a", "e", "b", "c"]);
        assert_eq!(split, 2);
    }

    #[test]
    fn the_list_stops_at_eight() {
        let servers: Vec<Server> = (0..20).map(|i| srv(&format!("s{i}"), Some(100 + i), true)).collect();
        let recent: Vec<String> = (10..20).map(|i| format!("s{i}")).collect();
        let (list, split) = choices(&engine_with(servers), &recent);
        assert_eq!(split, 5);
        assert_eq!(list.len(), 8);
        assert_eq!(ids(&list[5..]), ["s0", "s1", "s2"]);
    }

    #[test]
    fn failed_and_unusable_servers_are_left_out() {
        let e = engine_with(vec![srv("bad", Some(10), false), srv("ok", Some(200), true)]);
        let (list, _) = choices(&e, &["bad".to_string(), "gone".to_string()]);
        assert_eq!(ids(&list), ["ok"]);
    }

    #[test]
    fn a_snapshot_marks_what_the_tray_cannot_connect() {
        let snap = json!({
            "conn": { "phase": "on", "live_id": "v", "vpn_mode": false, "system_proxy": true },
            "servers": [
                { "id": "v", "name": "Vless", "real": { "result": "ok", "ms": 120 } },
                { "id": "f", "name": "Failed", "real": { "result": "failed", "reason": "x" } },
                { "id": "p", "name": "Ping failed, never run", "real": null, "ping": { "result": "failed", "reason": "x" } },
                { "id": "o", "name": "OpenVPN", "vpn_only": true, "real": { "result": "reachable", "ms": 30 } },
                { "id": "n", "name": "Needs a password", "needs_auth": true, "has_auth": false },
                { "id": "u", "name": "Untested" }
            ]
        });
        let e = Conn::from_snapshot(&snap);
        let usable: Vec<&str> = e.servers.iter().filter(|s| s.usable).map(|s| s.id.as_str()).collect();
        assert_eq!(usable, ["v", "u"]);
        assert_eq!(e.mode, Mode::System);
        assert_eq!(e.live_name(), Some("Vless"));
        assert_eq!(e.servers[0].ms, Some(120));
        // In VPN mode the OpenVPN server can be picked.
        let mut vpn = snap.clone();
        vpn["conn"]["vpn_mode"] = json!(true);
        assert!(Conn::from_snapshot(&vpn).servers.iter().any(|s| s.id == "o" && s.usable));
    }

    #[test]
    fn connect_picks_the_last_server_then_recent_then_the_fastest() {
        let pick = |id: &str, auto: bool| Some((id.to_string(), auto));
        let e = engine_with(vec![
            srv("a", Some(300), true),
            srv("b", Some(90), true),
            srv("x", None, false),
            srv("r", None, true),
        ]);
        assert_eq!(connect_target(&e, Some("a"), &[]), pick("a", false));
        assert_eq!(connect_target(&e, Some("x"), &["r".into()]), pick("r", true));
        assert_eq!(connect_target(&e, Some("gone"), &[]), pick("b", true));
        let none = engine_with(vec![srv("x", None, false)]);
        assert_eq!(connect_target(&none, None, &[]), None);
    }

    #[test]
    fn connect_leaves_out_what_the_switching_rules_do() {
        let snap = json!({ "conn": { "phase": "off" }, "servers": [
            { "id": "home", "name": "Home", "by_hand": true, "real": { "result": "ok", "ms": 20 } },
            { "id": "far", "name": "Far", "real": { "result": "ok", "ms": 200 } }
        ] });
        let mut e = Conn::from_snapshot(&snap);
        let far = Some(("far".to_string(), true));
        assert_eq!(connect_target(&e, None, &[]), far);
        assert_eq!(connect_target(&e, Some("gone"), &["home".into()]), far);
        // The server used last stays the user's choice.
        let home = Some(("home".to_string(), false));
        assert_eq!(connect_target(&e, Some("home"), &[]), home);
        e.servers.pop();
        assert_eq!(connect_target(&e, None, &["home".into()]), None);
    }

    #[test]
    fn leaving_vpn_mode_follows_the_window() {
        let kinds = |e: &Conn, m: Mode| mode_steps(e, m).iter().map(|s| format!("{}={}", s["type"].as_str().unwrap(), s["enabled"])).collect::<Vec<_>>();
        // Whole PC stays wanted under VPN mode, so App ports has to turn it off as well.
        let vpn_over_pc = Conn { mode: Mode::Vpn, system_proxy: true, ..Default::default() };
        assert_eq!(kinds(&vpn_over_pc, Mode::Ports), ["set_system_proxy=false", "set_vpn_mode=false"]);
        assert_eq!(kinds(&vpn_over_pc, Mode::System), ["set_vpn_mode=false"]);
        let vpn = Conn { mode: Mode::Vpn, ..Default::default() };
        assert_eq!(kinds(&vpn, Mode::System), ["set_system_proxy=true", "set_vpn_mode=false"]);
        assert_eq!(kinds(&Conn::default(), Mode::System), ["set_system_proxy=true"]);
        let snap = json!({ "conn": { "phase": "off", "vpn_mode": true, "system_proxy": true }, "servers": [] });
        assert!(Conn::from_snapshot(&snap).system_proxy);
    }

    #[test]
    fn remember_keeps_the_newest_first_and_once() {
        let mut r = vec!["a".to_string(), "b".to_string()];
        remember(&mut r, "b");
        assert_eq!(r, ["b", "a"]);
        for i in 0..20 {
            remember(&mut r, &i.to_string());
        }
        assert_eq!(r.len(), RECENT_KEPT);
        assert_eq!(r[0], "19");
    }

    #[test]
    fn the_view_is_the_same_when_nothing_changed() {
        let l = Labels::default();
        let e = engine_with(vec![srv("a", Some(300), true)]);
        let one = view(&l, &e, &[], None, None);
        assert_eq!(one, view(&l, &e, &[], None, None));
        // A new language, a new test result or a ready update each change it.
        let fa = Labels::from_value(&json!({ "connect": "اتصال", "dir": "rtl" }));
        assert_ne!(one, view(&fa, &e, &[], None, None));
        assert_ne!(one, view(&l, &engine_with(vec![srv("a", Some(250), true)]), &[], None, None));
        assert_ne!(one, view(&l, &e, &[], Some("0.3.0"), None));
    }

    #[test]
    fn the_view_follows_the_connection() {
        let l = Labels::default();
        let mut e = engine_with(vec![srv("a", Some(300), true)]);
        let off = view(&l, &e, &[], None, None);
        assert_eq!((off.toggle.as_str(), off.can_connect, off.tip.as_str()), ("Connect", true, "TunRay · Not protected"));
        e.on = true;
        e.live = Some("a".into());
        let on = view(&l, &e, &[], None, None);
        assert_eq!((on.toggle.as_str(), on.tip.as_str()), ("Disconnect", "TunRay · Connected through Server a"));
        assert!(on.servers[0].2, "the live server is checked");
        // Blocked: only VPN mode can be picked, and Disconnect lifts the block.
        let blocked = view(&l, &Conn { blocked: true, mode: Mode::Vpn, ..engine_with(vec![]) }, &[], None, None);
        assert_eq!(blocked.toggle, "Disconnect");
        assert!(blocked.can_connect);
        assert_eq!(blocked.modes.iter().map(|m| m.2).collect::<Vec<_>>(), [false, false, true]);
        let stopped = view(&l, &Conn { blocked: true, gave_up: true, mode: Mode::Vpn, ..engine_with(vec![]) }, &[], None, None);
        assert_eq!((stopped.toggle.as_str(), stopped.tip.as_str()), ("Disconnect", "TunRay · Blocked by the kill switch"));
        // VPN mode is being brought back: Disconnect ends that, and traffic isn't protected.
        let retrying = view(&l, &Conn { retrying: true, mode: Mode::Vpn, ..engine_with(vec![]) }, &[], None, None);
        assert_eq!((retrying.toggle.as_str(), retrying.tip.as_str()), ("Disconnect", "TunRay · Not protected"));
        // No server to pick: Connect is greyed out.
        assert!(!view(&l, &engine_with(vec![srv("x", None, false)]), &[], None, None).can_connect);
        // An untested server can still be the one used last, which Connect asks the engine for.
        assert!(view(&l, &engine_with(vec![srv("u", None, true)]), &[], None, None).can_connect);
    }

    #[test]
    fn the_tooltip_shows_the_speed_while_connected_only() {
        let l = Labels::default();
        let mut e = engine_with(vec![srv("a", Some(300), true)]);
        e.on = true;
        e.live = Some("a".into());
        let on = view(&l, &e, &[], None, Some((2_400, 3_450_000)));
        assert_eq!(on.tip, "TunRay · Connected through Server a\nDown 3.5 MB/s · Up 2 KB/s");
        // Only the tooltip changed, so the menu stays as it is.
        let still = view(&l, &e, &[], None, Some((10, 20)));
        assert_eq!(View { tip: on.tip.clone(), ..still }, on);
        assert_eq!(view(&l, &Conn { on: false, ..e }, &[], None, Some((1, 1))).tip, "TunRay · Not protected");
        let fa = Labels::from_value(&json!({ "tip_speed": "دانلود {down} · آپلود {up}", "dir": "rtl" }));
        assert_eq!(fa.speed(999, 1_000), "دانلود \u{2066}1 KB/s\u{2069} · آپلود \u{2066}999 B/s\u{2069}");
    }

    #[test]
    fn a_long_server_name_gives_way_to_the_speed() {
        let l = Labels::default();
        let mut e = engine_with(vec![srv("a", Some(300), true)]);
        e.servers[0].name = "x".repeat(150);
        e.on = true;
        e.live = Some("a".into());
        let tip = view(&l, &e, &[], None, Some((2_400, 3_450_000))).tip;
        assert!(tip.encode_utf16().count() <= TIP_MAX, "{tip}");
        assert!(tip.ends_with("…\nDown 3.5 MB/s · Up 2 KB/s"), "{tip}");
        // Before, the plain cut at 127 characters took the whole speed line.
        assert!(tip.lines().next().unwrap().starts_with("TunRay · Connected through xxx"));
    }

    #[test]
    fn traffic_is_read_only_while_something_shows_it() {
        assert!(wants_traffic(true, false, false), "the window shows it");
        assert!(wants_traffic(false, true, true), "the tooltip shows it while connected");
        assert!(!wants_traffic(false, true, false));
        assert!(!wants_traffic(false, false, true));
    }

    #[test]
    fn rates_read_like_the_window() {
        assert_eq!([rate(0), rate(999), rate(1_499), rate(999_499), rate(999_500), rate(12_340_000)], ["0 B/s", "999 B/s", "1 KB/s", "999 KB/s", "1.0 MB/s", "12.3 MB/s"]);
    }

    #[test]
    fn labels_fall_back_to_english_and_fill_blanks() {
        let l = Labels::from_value(&json!({ "connected": "به {name} وصل شد", "open": "", "quit": "x".repeat(300), "dir": "rtl" }));
        assert_eq!(l.fill("connected", &[("name", "A")]), "به A وصل شد");
        assert_eq!(l.get("open"), "Open TunRay");
        assert_eq!(l.get("quit"), "Quit (disconnects)");
        assert_eq!(l.ms(Some(120)), " · \u{2066}120 ms\u{2069}");
        assert_eq!(Labels::default().ms(Some(120)), " · 120 ms");
        assert_eq!(Labels::default().ms(None), "");
    }

    #[test]
    fn menu_text_doubles_ampersands_and_cuts_long_names() {
        assert_eq!(menu_text("R&D"), "R&&D");
        let long = "n".repeat(80);
        assert_eq!(menu_text(&long).chars().count(), 48);
    }

    #[test]
    fn the_page_sends_every_text_the_shell_shows() {
        // The page keys its translations on the English, so both lists must match.
        let page = include_str!("../../src/app/tray.ts");
        for (key, en) in TEXT {
            assert!(page.contains(&format!("{key}: '{en}'")) || page.contains(&format!("{key}: \"{en}\"")), "tray.ts is missing {key}: {en}");
        }
    }
}
