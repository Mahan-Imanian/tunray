// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The page, group and server tab the window shows, kept in view.json. The page's own storage is written to disk late,
//! so a pick made shortly before Windows shuts down would be lost there.

use std::path::{Path, PathBuf};

const MAX: usize = 4096;

fn path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("app.tunray.desktop").join("view.json")
}

fn read(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    (text.len() <= MAX).then_some(text)
}

fn write(path: &Path, view: &str) {
    if view.len() > MAX {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Written beside it and moved in place, so a crash mid-write can't leave half a file.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, view).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Null when nothing was saved. The page checks what it gets.
#[tauri::command]
pub fn load_view() -> Option<String> {
    read(&path())
}

// Not async: Tauri runs it on the main thread, so quick picks are written in the order they were made.
#[tauri::command]
pub fn save_view(view: String) {
    write(&path(), &view);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_view_comes_back() {
        let dir = std::env::temp_dir().join(format!("tunray-view-{}", std::process::id()));
        let file = dir.join("app").join("view.json");
        assert_eq!(read(&file), None);
        write(&file, r#"{"group":"a"}"#);
        write(&file, r#"{"group":"b"}"#);
        assert_eq!(read(&file).as_deref(), Some(r#"{"group":"b"}"#));
        write(&file, &"x".repeat(MAX + 1));
        assert_eq!(read(&file).as_deref(), Some(r#"{"group":"b"}"#));
        let _ = std::fs::remove_dir_all(dir);
    }
}
