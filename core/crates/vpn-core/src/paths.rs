use std::path::PathBuf;

/// Matches the app's bundle identifier, so the uninstaller's "delete app data" option covers it.
pub const DATA_DIR_NAME: &str = "app.vpn-app.desktop";
const OLD_DATA_DIR_NAME: &str = "vpn-app";
const FILES: &[&str] = &["profiles.json", "results.json", "sysproxy.journal.json"];

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Where the engine keeps servers, results and the system-proxy journal.
/// Moves data from the old folder, which a per-user install would now use as its program folder.
pub fn data_dir() -> PathBuf {
    let dir = local_app_data().join(DATA_DIR_NAME);
    let old = local_app_data().join(OLD_DATA_DIR_NAME);
    for f in FILES {
        let (from, to) = (old.join(f), dir.join(f));
        if from.exists() && !to.exists() {
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::rename(&from, &to).is_err() && std::fs::copy(&from, &to).is_ok() {
                let _ = std::fs::remove_file(&from);
            }
        }
    }
    dir
}
