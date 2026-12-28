// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Global shortcuts that work while another app is in front or the window is in the tray.
//! They are kept only in window.json and registered here, so they outlive the tray unload.

use std::str::FromStr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState};

use crate::window_state;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Connect to the server used last (or the fastest), or disconnect, like Connect in the tray.
    Toggle,
    /// Bring the window to the front, building it again after the tray unload.
    Show,
}

impl Action {
    const ALL: [Action; 2] = [Action::Toggle, Action::Show];

    fn parse(s: &str) -> Option<Self> {
        match s {
            "toggle" => Some(Self::Toggle),
            "show" => Some(Self::Show),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Show => "show",
        }
    }
}

/// The saved shortcuts, like "Ctrl+Alt+V". None is off, which is the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle: Option<String>,
    pub show: Option<String>,
}

impl Hotkeys {
    pub fn get(&self, a: Action) -> Option<&str> {
        match a {
            Action::Toggle => self.toggle.as_deref(),
            Action::Show => self.show.as_deref(),
        }
    }

    fn set(&mut self, a: Action, keys: Option<String>) {
        match a {
            Action::Toggle => self.toggle = keys,
            Action::Show => self.show = keys,
        }
    }
}

/// Why a shortcut wasn't taken. The page shows the matching sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Not keys this app understands.
    Invalid,
    /// It needs Ctrl, Alt or Win (Super on Linux, Command on a Mac), or it would take a key away from every other app.
    NeedsModifier,
    /// The other action already has it.
    SameAsOther,
    /// The system refused it, usually because another app has it.
    InUse,
}

impl Problem {
    pub fn code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::NeedsModifier => "needs_modifier",
            Self::SameAsOther => "same_as_other",
            Self::InUse => "in_use",
        }
    }
}

/// Reads "Ctrl+Alt+V" (or the page's "Control+Alt+KeyV") into a shortcut and the form that's saved.
pub fn parse(keys: &str) -> Result<(Shortcut, String), Problem> {
    let mut mods = Modifiers::empty();
    let mut key: Option<Code> = None;
    for token in keys.split('+').map(str::trim) {
        if token.is_empty() || key.is_some() {
            return Err(Problem::Invalid);
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "super" | "meta" => mods |= Modifiers::SUPER,
            _ => key = Some(Shortcut::from_str(token).map_err(|_| Problem::Invalid)?.key),
        }
    }
    let key = key.ok_or(Problem::Invalid)?;
    if !mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER) {
        return Err(Problem::NeedsModifier);
    }
    let mut text = String::new();
    for (m, name) in [(Modifiers::CONTROL, "Ctrl"), (Modifiers::ALT, "Alt"), (Modifiers::SHIFT, "Shift"), (Modifiers::SUPER, "Win")] {
        if mods.contains(m) {
            text.push_str(name);
            text.push('+');
        }
    }
    let code = key.to_string();
    text.push_str(code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")).unwrap_or(&code));
    Ok((Shortcut::new(Some(mods), key), text))
}

/// Registers with Windows. Tests use a fake, so they never touch the real keyboard hooks.
pub trait Registrar {
    fn register(&mut self, s: Shortcut) -> Result<(), String>;
    fn unregister(&mut self, s: Shortcut);
}

fn shortcut(saved: Option<&str>) -> Option<Shortcut> {
    saved.and_then(|k| parse(k).ok()).map(|(s, _)| s)
}

/// Gives one action new keys, or none. The old keys are let go first and taken back if the new
/// ones are refused, so a failed change leaves things as they were.
pub fn change(reg: &mut impl Registrar, cur: &Hotkeys, action: Action, keys: Option<&str>) -> Result<Hotkeys, Problem> {
    let new = keys.map(str::trim).filter(|k| !k.is_empty()).map(parse).transpose()?;
    let old = shortcut(cur.get(action));
    let other = Action::ALL.into_iter().find(|a| *a != action).and_then(|a| shortcut(cur.get(a)));
    if let (Some((s, _)), Some(o)) = (&new, other)
        && s.id() == o.id()
    {
        return Err(Problem::SameAsOther);
    }
    let mut next = cur.clone();
    next.set(action, new.as_ref().map(|(_, text)| text.clone()));
    if new.as_ref().map(|(s, _)| s.id()) == old.map(|o| o.id()) {
        return Ok(next);
    }
    if let Some(o) = old {
        reg.unregister(o);
    }
    if let Some((s, _)) = new
        && reg.register(s).is_err()
    {
        if let Some(o) = old {
            let _ = reg.register(o);
        }
        return Err(Problem::InUse);
    }
    Ok(next)
}

/// Registers every saved shortcut and returns the actions Windows refused.
pub fn register_all(reg: &mut impl Registrar, saved: &Hotkeys) -> Vec<Action> {
    Action::ALL.into_iter().filter(|a| shortcut(saved.get(*a)).is_some_and(|s| reg.register(s).is_err())).collect()
}

pub fn unregister_all(reg: &mut impl Registrar, saved: &Hotkeys) {
    for a in Action::ALL {
        if let Some(s) = shortcut(saved.get(a)) {
            reg.unregister(s);
        }
    }
}

/// Which action a pressed shortcut belongs to.
pub fn action_for(saved: &Hotkeys, pressed: &Shortcut) -> Option<Action> {
    Action::ALL.into_iter().find(|a| shortcut(saved.get(*a)).is_some_and(|s| s.id() == pressed.id()))
}

struct Plugin<'a, R: Runtime>(&'a AppHandle<R>);

impl<R: Runtime> Registrar for Plugin<'_, R> {
    fn register(&mut self, s: Shortcut) -> Result<(), String> {
        self.0.global_shortcut().register(s).map_err(|e| e.to_string())
    }
    fn unregister(&mut self, s: Shortcut) {
        let _ = self.0.global_shortcut().unregister(s);
    }
}

/// Saved shortcuts Windows refused, and whether they're let go while the page records new keys.
struct Live {
    refused: Vec<Action>,
    paused: bool,
}

/// Held for the whole of a change, so two at once can't leave Windows and window.json apart.
static LIVE: Mutex<Live> = Mutex::new(Live { refused: Vec::new(), paused: false });

fn live() -> std::sync::MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn report(saved: &Hotkeys, refused: &[Action]) -> Value {
    json!({
        "toggle": saved.toggle,
        "show": saved.show,
        "refused": refused.iter().map(|a| a.name()).collect::<Vec<_>>(),
        // Wayland gives an app no keys while another one is in front.
        "wayland": cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some(),
    })
}

/// Registers the saved shortcuts at start. Called off the main thread: the plugin waits for it.
pub fn start(app: &AppHandle) {
    let mut g = live();
    g.refused = register_all(&mut Plugin(app), &window_state::get().hotkeys);
}

/// Called by the plugin for every shortcut it holds, on the main thread.
pub fn on_shortcut(app: &AppHandle, pressed: &Shortcut, ev: ShortcutEvent) {
    if ev.state != ShortcutState::Pressed {
        return;
    }
    match action_for(&window_state::get().hotkeys, pressed) {
        Some(Action::Toggle) => crate::tray::toggle(app),
        Some(Action::Show) => crate::show_main(app),
        None => {}
    }
}

#[tauri::command]
pub async fn get_hotkeys() -> Value {
    report(&window_state::get().hotkeys, &live().refused)
}

/// Saves new keys for "toggle" or "show", or turns it off with none. Fails with a Problem code.
#[tauri::command]
pub async fn set_hotkey(app: AppHandle, action: String, keys: Option<String>) -> Result<Value, String> {
    let action = Action::parse(&action).ok_or("Unknown action")?;
    let mut g = live();
    let saved = window_state::get().hotkeys;
    // Keys Windows refused at start aren't held, so trying them again must register them afresh.
    let mut cur = saved.clone();
    if g.refused.contains(&action) && !g.paused {
        cur.set(action, None);
    }
    let next = if g.paused {
        // Nothing is registered while the page records keys. The new set goes in when it's done.
        let mut free = FreeWhilePaused;
        change(&mut free, &cur, action, keys.as_deref())
    } else {
        change(&mut Plugin(&app), &cur, action, keys.as_deref())
    }
    .map_err(|p| p.code().to_string())?;
    g.refused.retain(|a| *a != action && next.get(*a).is_some());
    window_state::update(|s| s.hotkeys = next.clone());
    Ok(report(&next, &g.refused))
}

/// While the page records keys, the shortcuts are let go, so pressing one records it instead of running it.
#[tauri::command]
pub async fn pause_hotkeys(app: AppHandle, paused: bool) -> Value {
    let mut g = live();
    let saved = window_state::get().hotkeys;
    set_paused(&mut Plugin(&app), &mut g, &saved, paused);
    report(&saved, &g.refused)
}

fn set_paused(reg: &mut impl Registrar, g: &mut Live, saved: &Hotkeys, paused: bool) {
    if paused != g.paused {
        g.paused = paused;
        if paused {
            unregister_all(reg, saved);
        } else {
            g.refused = register_all(reg, saved);
        }
    }
}

/// Holds the shortcuts again if the page was hidden or unloaded while it recorded keys, since it
/// can't ask for that itself then. Called off the main thread, like every other registration.
pub fn resume(app: &AppHandle) {
    let mut g = live();
    set_paused(&mut Plugin(app), &mut g, &window_state::get().hotkeys, false);
}

/// Stands in for Windows while paused: everything is free, and the real check runs on resume.
struct FreeWhilePaused;

impl Registrar for FreeWhilePaused {
    fn register(&mut self, _: Shortcut) -> Result<(), String> {
        Ok(())
    }
    fn unregister(&mut self, _: Shortcut) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows as a list of what's held. `taken` stands for keys another app already holds.
    #[derive(Default)]
    struct Fake {
        held: Vec<u32>,
        taken: Vec<u32>,
    }

    impl Registrar for Fake {
        fn register(&mut self, s: Shortcut) -> Result<(), String> {
            if self.taken.contains(&s.id()) || self.held.contains(&s.id()) {
                return Err("taken".into());
            }
            self.held.push(s.id());
            Ok(())
        }
        fn unregister(&mut self, s: Shortcut) {
            self.held.retain(|h| *h != s.id());
        }
    }

    fn id(keys: &str) -> u32 {
        parse(keys).unwrap().0.id()
    }

    #[test]
    fn keys_read_in_either_spelling_and_save_one_way() {
        assert_eq!(parse("Ctrl+Alt+V").unwrap().1, "Ctrl+Alt+V");
        assert_eq!(parse("control+alt+KeyV").unwrap().1, "Ctrl+Alt+V");
        assert_eq!(parse("Shift+Win+Ctrl+Digit1").unwrap().1, "Ctrl+Shift+Win+1");
        assert_eq!(parse("Alt+F5").unwrap().1, "Alt+F5");
        assert_eq!(parse("Ctrl+Alt+ArrowUp").unwrap().1, "Ctrl+Alt+ArrowUp");
        assert_eq!(id("Ctrl+Alt+V"), id("Control+Alt+KeyV"));
    }

    #[test]
    fn keys_need_ctrl_alt_or_win() {
        assert_eq!(parse("V").unwrap_err(), Problem::NeedsModifier);
        assert_eq!(parse("Shift+V").unwrap_err(), Problem::NeedsModifier);
        assert_eq!(parse("F5").unwrap_err(), Problem::NeedsModifier);
        assert!(parse("Win+F5").is_ok());
    }

    #[test]
    fn broken_keys_are_refused() {
        for bad in ["", "Ctrl+", "Ctrl+Alt", "Ctrl+V+B", "Ctrl+Nope", "Ctrl++V"] {
            assert_eq!(parse(bad).unwrap_err(), Problem::Invalid, "{bad}");
        }
    }

    #[test]
    fn a_change_lets_go_of_the_old_keys() {
        let mut win = Fake::default();
        let one = change(&mut win, &Hotkeys::default(), Action::Toggle, Some("Ctrl+Alt+V")).unwrap();
        assert_eq!(one.toggle.as_deref(), Some("Ctrl+Alt+V"));
        assert_eq!(win.held, [id("Ctrl+Alt+V")]);
        let two = change(&mut win, &one, Action::Toggle, Some("Ctrl+Alt+B")).unwrap();
        assert_eq!(two.toggle.as_deref(), Some("Ctrl+Alt+B"));
        assert_eq!(win.held, [id("Ctrl+Alt+B")]);
        let off = change(&mut win, &two, Action::Toggle, None).unwrap();
        assert_eq!(off, Hotkeys::default());
        assert!(win.held.is_empty());
    }

    #[test]
    fn keys_another_app_holds_keep_the_old_ones() {
        let mut win = Fake { taken: vec![id("Ctrl+Alt+T")], ..Default::default() };
        let cur = change(&mut win, &Hotkeys::default(), Action::Show, Some("Ctrl+Alt+S")).unwrap();
        assert_eq!(change(&mut win, &cur, Action::Show, Some("Ctrl+Alt+T")), Err(Problem::InUse));
        assert_eq!(win.held, [id("Ctrl+Alt+S")], "the old keys are held again");
    }

    #[test]
    fn both_actions_cannot_share_keys() {
        let mut win = Fake::default();
        let cur = change(&mut win, &Hotkeys::default(), Action::Toggle, Some("Ctrl+Alt+V")).unwrap();
        assert_eq!(change(&mut win, &cur, Action::Show, Some("Alt+Ctrl+KeyV")), Err(Problem::SameAsOther));
        assert_eq!(win.held, [id("Ctrl+Alt+V")]);
    }

    #[test]
    fn the_same_keys_again_change_nothing_in_windows() {
        let mut win = Fake::default();
        let cur = change(&mut win, &Hotkeys::default(), Action::Toggle, Some("Ctrl+Alt+V")).unwrap();
        // Registering it twice would fail in the fake, as it does in Windows.
        assert_eq!(change(&mut win, &cur, Action::Toggle, Some("control+alt+v")), Ok(cur.clone()));
        assert_eq!(change(&mut win, &cur, Action::Toggle, Some("  ")).unwrap().toggle, None);
    }

    #[test]
    fn start_reports_what_windows_refused() {
        let saved = Hotkeys { toggle: Some("Ctrl+Alt+V".into()), show: Some("Ctrl+Alt+S".into()) };
        let mut win = Fake { taken: vec![id("Ctrl+Alt+S")], ..Default::default() };
        assert_eq!(register_all(&mut win, &saved), [Action::Show]);
        assert_eq!(win.held, [id("Ctrl+Alt+V")]);
        unregister_all(&mut win, &saved);
        assert!(win.held.is_empty());
        // A broken saved value is skipped, not reported.
        let broken = Hotkeys { toggle: Some("nonsense".into()), show: None };
        assert!(register_all(&mut Fake::default(), &broken).is_empty());
    }

    #[test]
    fn resuming_holds_the_keys_again_once() {
        let saved = Hotkeys { toggle: Some("Ctrl+Alt+V".into()), show: None };
        let mut win = Fake::default();
        let mut g = Live { refused: register_all(&mut win, &saved), paused: false };
        set_paused(&mut win, &mut g, &saved, true);
        assert!(win.held.is_empty());
        set_paused(&mut win, &mut g, &saved, false);
        assert_eq!(win.held, [id("Ctrl+Alt+V")]);
        // A second resume, as when the window is hidden and then unloaded, registers nothing twice.
        set_paused(&mut win, &mut g, &saved, false);
        assert!(g.refused.is_empty() && !g.paused);
    }

    #[test]
    fn a_press_finds_its_action() {
        let saved = Hotkeys { toggle: Some("Ctrl+Alt+V".into()), show: Some("Ctrl+Alt+S".into()) };
        assert_eq!(action_for(&saved, &parse("Ctrl+Alt+V").unwrap().0), Some(Action::Toggle));
        assert_eq!(action_for(&saved, &parse("Ctrl+Alt+S").unwrap().0), Some(Action::Show));
        assert_eq!(action_for(&saved, &parse("Ctrl+Alt+X").unwrap().0), None);
    }

    #[test]
    fn an_older_window_json_has_no_shortcuts() {
        let s: window_state::Stored = serde_json::from_str(r#"{"recent":[]}"#).unwrap();
        assert_eq!(s.hotkeys, Hotkeys::default());
    }
}
