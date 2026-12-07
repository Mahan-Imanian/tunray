// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Where the window was and how big, kept in window.json with the tray's labels and recent servers.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Physical pixels, the outer frame of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn right(&self) -> i64 {
        self.x as i64 + self.width as i64
    }
    fn bottom(&self) -> i64 {
        self.y as i64 + self.height as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// The last normal rect. A maximized window keeps the one it had before.
    pub rect: Rect,
    pub maximized: bool,
    /// The monitor's scale factor when the rect was saved.
    pub scale: f64,
}

/// A monitor's work area (the screen minus the taskbar) and its scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub rect: Rect,
    pub scale: f64,
}

/// How much of the title bar must show on a monitor, in logical pixels, for the saved place to be used.
const SEEN_WIDTH: f64 = 100.0;
const SEEN_HEIGHT: f64 = 50.0;
/// Windows draws an invisible resize border of about 7 px outside the frame, so a window flush with
/// a screen edge sits a little past it. That much is left alone instead of being pulled in.
const BORDER: f64 = 8.0;

fn overlap(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> i64 {
    (a_end.min(b_end) - a_start.max(b_start)).max(0)
}

/// Where to put the window, or None when too little of its title bar would show on any monitor
/// (a monitor was unplugged, say). The window moves onto its monitor's work area and shrinks to fit,
/// and its size follows a change in that monitor's scale factor. Also gives that monitor's scale factor.
pub fn restore(saved: &Saved, areas: &[Area], min: (f64, f64)) -> Option<(Rect, f64)> {
    let r = saved.rect;
    if r.width == 0 || r.height == 0 || !saved.scale.is_finite() || saved.scale <= 0.0 {
        return None;
    }
    let band = (SEEN_HEIGHT * saved.scale).round() as i64;
    let title_bottom = r.y as i64 + band.min(r.height as i64);
    // The monitor that shows the most of the title bar.
    let (area, seen) = areas
        .iter()
        .map(|a| {
            let w = overlap(r.x as i64, r.right(), a.rect.x as i64, a.rect.right());
            let h = overlap(r.y as i64, title_bottom, a.rect.y as i64, a.rect.bottom());
            (a, (w, h))
        })
        .max_by_key(|(_, (w, h))| w * h)?;
    let need_w = (SEEN_WIDTH * area.scale).round() as i64;
    let need_h = ((SEEN_HEIGHT * area.scale).round() as i64).min(band) / 2;
    if seen.0 < need_w || seen.1 < need_h.max(1) {
        return None;
    }
    let a = area.rect;
    let ratio = if (area.scale - saved.scale).abs() > 0.001 { area.scale / saved.scale } else { 1.0 };
    let scaled = |v: u32| (v as f64 * ratio).round() as u32;
    let min_w = ((min.0 * area.scale).round() as u32).min(a.width);
    let min_h = ((min.1 * area.scale).round() as u32).min(a.height);
    let width = scaled(r.width).max(min_w).min(a.width);
    let height = scaled(r.height).max(min_h).min(a.height);
    let slack = (BORDER * area.scale).round() as i64;
    let clamp = |pos: i64, size: u32, start: i32, len: u32, top: bool| -> i32 {
        let lo = start as i64 - if top { 0 } else { slack };
        let hi = start as i64 + len as i64 - size as i64 + slack;
        pos.min(hi).max(lo) as i32
    };
    Some((Rect { x: clamp(r.x as i64, width, a.x, a.width, false), y: clamp(r.y as i64, height, a.y, a.height, true), width, height }, area.scale))
}

/// What window.json holds. Unknown or broken parts fall back to nothing, never to an error.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    pub window: Option<Saved>,
    /// The tray's text in the app's language, sent by the page.
    pub tray: Option<Value>,
    /// Servers connected to lately, newest first.
    pub recent: Vec<String>,
    /// Global shortcuts. They live only here, so they work before the page loads.
    pub hotkeys: crate::hotkeys::Hotkeys,
    /// The tray tooltip shows the live speed while connected.
    pub tray_speed: bool,
}

static STORED: Mutex<Option<Stored>> = Mutex::new(None);

fn path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("app.tunray.desktop").join("window.json")
}

fn load(g: &mut Option<Stored>) -> &mut Stored {
    g.get_or_insert_with(|| std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
}

pub fn get() -> Stored {
    load(&mut STORED.lock().unwrap_or_else(|e| e.into_inner())).clone()
}

/// Changes and writes the file, only when something changed. The lock is held throughout, so two
/// changes at once (a window move and new tray labels, say) can't undo each other or race on the file.
pub fn update(f: impl FnOnce(&mut Stored)) {
    let mut g = STORED.lock().unwrap_or_else(|e| e.into_inner());
    let cur = load(&mut g);
    let before = cur.clone();
    f(cur);
    if *cur == before {
        return;
    }
    let bytes = serde_json::to_vec_pretty(cur).unwrap_or_default();
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Written beside it and moved in place, so a crash mid-write can't leave half a file.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: (f64, f64) = (960.0, 600.0);

    fn restore_rect(saved: &Saved, areas: &[Area], min: (f64, f64)) -> Option<Rect> {
        restore(saved, areas, min).map(|(r, _)| r)
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect { x, y, width, height }
    }

    fn area(x: i32, y: i32, width: u32, height: u32, scale: f64) -> Area {
        Area { rect: rect(x, y, width, height), scale }
    }

    fn saved(r: Rect, scale: f64) -> Saved {
        Saved { rect: r, maximized: false, scale }
    }

    #[test]
    fn the_same_monitor_gives_back_what_was_saved() {
        let s = saved(rect(200, 100, 1300, 820), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), Some(rect(200, 100, 1300, 820)));
    }

    #[test]
    fn an_unplugged_monitor_gives_none() {
        // Saved on a second monitor to the right that is gone now.
        let s = saved(rect(2100, 100, 1300, 820), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), None);
    }

    #[test]
    fn a_window_partly_off_screen_is_pulled_back() {
        // Most of it past the right edge, the title bar still showing by 300 px.
        let s = saved(rect(1620, 200, 1300, 820), 1.0);
        let r = restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN).unwrap();
        assert_eq!(r, rect(1920 - 1300 + 8, 200, 1300, 820));
        // Past the bottom: pulled up so the whole window fits above the taskbar.
        let s = saved(rect(100, 600, 1300, 820), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN).unwrap().y, 1040 - 820 + 8);
    }

    #[test]
    fn the_title_bar_never_goes_above_the_screen() {
        let s = saved(rect(100, -20, 1300, 820), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN).unwrap().y, 0);
    }

    #[test]
    fn a_window_flush_with_the_edge_stays_put() {
        // Snapped to the left edge, its invisible border sits 7 px off screen.
        let s = saved(rect(-7, 0, 974, 1047), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), Some(rect(-7, 0, 974, 1040)));
    }

    #[test]
    fn a_window_bigger_than_the_screen_shrinks() {
        let s = saved(rect(0, 0, 2400, 1500), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1366, 728, 1.0)], MIN), Some(rect(0, 0, 1366, 728)));
    }

    #[test]
    fn a_scale_change_resizes() {
        // Saved at 150%, the monitor is at 100% now.
        let s = saved(rect(100, 100, 1500, 1200), 1.5);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), Some(rect(100, 100, 1000, 800)));
        // And back up.
        let s = saved(rect(100, 100, 1000, 800), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 2560, 1400, 1.5)], MIN), Some(rect(100, 100, 1500, 1200)));
    }

    #[test]
    fn the_minimum_size_holds_unless_the_screen_is_smaller() {
        let s = saved(rect(0, 0, 500, 300), 1.0);
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), Some(rect(0, 0, 960, 600)));
        assert_eq!(restore_rect(&s, &[area(0, 0, 800, 560, 1.0)], MIN), Some(rect(0, 0, 800, 560)));
    }

    #[test]
    fn a_monitor_left_of_the_main_one_works() {
        let areas = [area(-1920, 0, 1920, 1040, 1.0), area(0, 0, 2560, 1400, 1.25)];
        let s = saved(rect(-1700, 150, 1300, 820), 1.0);
        assert_eq!(restore_rect(&s, &areas, MIN), Some(rect(-1700, 150, 1300, 820)));
    }

    #[test]
    fn the_monitor_showing_most_of_the_title_bar_wins() {
        // Straddling two monitors, mostly on the right one at 125%.
        let areas = [area(0, 0, 1920, 1040, 1.0), area(1920, 0, 2560, 1400, 1.25)];
        let s = saved(rect(1800, 100, 1250, 1000), 1.25);
        let r = restore_rect(&s, &areas, MIN).unwrap();
        assert_eq!((r.x, r.width, r.height), (1920 - 10, 1250, 1000));
    }

    #[test]
    fn a_maximized_window_keeps_its_normal_rect() {
        let s = Saved { rect: rect(300, 200, 1200, 760), maximized: true, scale: 1.0 };
        assert_eq!(restore_rect(&s, &[area(0, 0, 1920, 1040, 1.0)], MIN), Some(rect(300, 200, 1200, 760)));
    }

    #[test]
    fn a_broken_save_gives_none() {
        assert_eq!(restore_rect(&saved(rect(0, 0, 0, 0), 1.0), &[area(0, 0, 1920, 1040, 1.0)], MIN), None);
        assert_eq!(restore_rect(&saved(rect(0, 0, 1200, 800), 0.0), &[area(0, 0, 1920, 1040, 1.0)], MIN), None);
        assert_eq!(restore_rect(&saved(rect(0, 0, 1200, 800), 1.0), &[], MIN), None);
    }

    #[test]
    fn a_stored_file_from_an_older_version_still_reads() {
        let s: Stored = serde_json::from_str(r#"{"recent":["a"],"other":1}"#).unwrap();
        assert_eq!(s.recent, vec!["a".to_string()]);
        assert!(s.window.is_none());
    }
}
