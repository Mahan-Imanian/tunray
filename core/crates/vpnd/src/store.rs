// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! The engine's JSON data files (servers, results, settings, subscriptions, local password).
//!
//! A file that exists but can't be loaded is "held": it is never written for the rest of the session, so the
//! user's bytes stay on disk. Saves go through a synced temp file and a rename, and keep the previous good
//! version as `<stem>.bak`, so a crash or a full disk leaves either the old or the new complete file.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;

/// Why a file is left alone for the rest of the session.
#[derive(Debug, Clone)]
pub struct Held {
    /// One or two plain sentences saying what went wrong.
    pub reason: String,
    /// Where a copy of the file was kept, when one could be made.
    pub copy: Option<PathBuf>,
}

#[derive(Debug)]
pub enum SaveError {
    Held(Held),
    Io(io::Error),
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
enum Fault {
    /// Every write stops after this many bytes with a disk-full error.
    DiskFullAfter(usize),
    /// The save stops after the temp file is written and synced, as if the engine were killed there.
    StopBeforeRename,
}

pub struct Store {
    dir: PathBuf,
    // One lock for loads and saves, so two saves never write the same temp file at once.
    state: Mutex<State>,
    /// The last ticket handed out. Outside `state`, whose lock is held while a file is written.
    ticket: AtomicU64,
    #[cfg(test)]
    fault: Mutex<Option<Fault>>,
}

#[derive(Default)]
struct State {
    held: HashMap<String, Held>,
    /// Files whose bytes on disk are known to load, so the old version is worth keeping as `.bak`.
    good: HashSet<String>,
    /// The newest ticket saved for each file.
    saved: HashMap<String, u64>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            state: Mutex::new(State::default()),
            ticket: AtomicU64::new(0),
            #[cfg(test)]
            fault: Mutex::new(None),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Loads `name`. `None` means there is nothing to load (the file is missing with no backup) or the file is held.
    /// Either way the caller starts from defaults. What happened is added to `notes`, for the engine's log.
    pub fn load<T: DeserializeOwned>(&self, name: &str, notes: &mut Vec<String>) -> Option<T> {
        let mut st = self.state();
        let path = self.dir.join(name);
        match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<T>(&bytes) {
                Ok(v) => {
                    st.good.insert(name.into());
                    Some(v)
                }
                Err(e) => {
                    let reason = if bytes.iter().all(u8::is_ascii_whitespace) {
                        format!("{name} was empty when TunRay started.")
                    } else {
                        format!("{name} couldn't be read when TunRay started. It may be damaged or saved by a newer TunRay ({e}).")
                    };
                    let copy = keep_copy(&path, &bytes);
                    let recovered = recover::<T>(&path);
                    match (&copy, recovered) {
                        (Ok(c), Some((v, from))) => {
                            notes.push(format!("{reason} It was kept as {} and TunRay loaded the last good version from {}.", c.display(), from.display()));
                            Some(v)
                        }
                        (Ok(c), None) => {
                            notes.push(format!("{reason} It was kept as {} and TunRay won't save over it until it is fixed and TunRay restarts.", c.display()));
                            st.held.insert(name.into(), Held { reason, copy: Some(c.clone()) });
                            None
                        }
                        (Err(c), _) => {
                            notes.push(format!("{reason} Keeping a copy failed too ({c}), so TunRay won't save over it until it is fixed and TunRay restarts."));
                            st.held.insert(name.into(), Held { reason, copy: None });
                            None
                        }
                    }
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let (v, from) = recover::<T>(&path)?;
                notes.push(format!("{name} was missing, so TunRay loaded the last good version from {}.", from.display()));
                Some(v)
            }
            Err(e) => {
                // Locked by another app, access denied, or a disk error. A copy rarely works then, but try.
                let kept = copy_name(&path);
                let copy = match fs::copy(&path, &kept) {
                    Ok(_) => Some(kept),
                    Err(_) => {
                        let _ = fs::remove_file(&kept);
                        None
                    }
                };
                let reason = format!("{name} couldn't be opened when TunRay started ({e}). Another app may be using it, or its permissions changed.");
                notes.push(match &copy {
                    Some(c) => format!("{reason} It was kept as {} and TunRay won't save over it until TunRay restarts.", c.display()),
                    None => format!("{reason} TunRay won't save over it until TunRay restarts."),
                });
                st.held.insert(name.into(), Held { reason, copy });
                None
            }
        }
    }

    /// The file couldn't be loaded at start-up, so the engine runs on defaults for it and won't save over it.
    pub fn is_held(&self, name: &str) -> bool {
        self.state().held.contains_key(name)
    }

    /// A place in the order of saves, taken while the data is copied. A save made later with an older ticket than
    /// the file already has is skipped, so a slow one can't bring old data back.
    pub fn ticket(&self) -> u64 {
        self.ticket.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Writes `name` so that a crash or a failed write at any point leaves either the old or the new complete file.
    pub fn save(&self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.save_as(name, bytes, self.ticket())
    }

    /// `save` with a ticket taken earlier.
    pub fn save_as(&self, name: &str, bytes: &[u8], ticket: u64) -> Result<(), SaveError> {
        let mut st = self.state();
        if st.saved.get(name).is_some_and(|&t| t > ticket) {
            return Ok(());
        }
        if let Some(h) = st.held.get(name) {
            return Err(SaveError::Held(h.clone()));
        }
        fs::create_dir_all(&self.dir).map_err(SaveError::Io)?;
        let path = self.dir.join(name);
        let old = fs::read(&path).ok();
        if old.as_deref() == Some(bytes) {
            st.good.insert(name.into());
            st.saved.insert(name.into(), ticket);
            return Ok(());
        }
        let tmp = path.with_extension("tmp");
        if let Err(e) = self.write_synced(&tmp, bytes) {
            let _ = fs::remove_file(&tmp);
            return Err(SaveError::Io(e));
        }
        if let (Some(old), true) = (old, st.good.contains(name)) {
            // Losing this only loses the older generation, so a failure here doesn't stop the save.
            let bak_tmp = path.with_extension("bak.tmp");
            if self.write_synced(&bak_tmp, &old).and_then(|_| fs::rename(&bak_tmp, path.with_extension("bak"))).is_err() {
                let _ = fs::remove_file(&bak_tmp);
            }
        }
        #[cfg(test)]
        if matches!(*self.fault.lock().unwrap(), Some(Fault::StopBeforeRename)) {
            return Err(SaveError::Io(io::Error::new(io::ErrorKind::Interrupted, "stopped before the rename")));
        }
        // Replaces the old file in one step on Windows too (MoveFileEx with MOVEFILE_REPLACE_EXISTING).
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(SaveError::Io(e));
        }
        st.good.insert(name.into());
        st.saved.insert(name.into(), ticket);
        Ok(())
    }

    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut f = File::create(path)?;
        let room = self.room(bytes.len());
        f.write_all(&bytes[..room])?;
        if room < bytes.len() {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "There is not enough space on the disk."));
        }
        f.sync_all()
    }

    #[cfg(not(test))]
    fn room(&self, len: usize) -> usize {
        len
    }

    #[cfg(test)]
    fn room(&self, len: usize) -> usize {
        match *self.fault.lock().unwrap() {
            Some(Fault::DiskFullAfter(n)) => n.min(len),
            _ => len,
        }
    }
}

/// A complete `.tmp` left by a save that stopped before its rename is newer than `.bak`, so it's tried first.
fn recover<T: DeserializeOwned>(path: &Path) -> Option<(T, PathBuf)> {
    ["tmp", "bak"].into_iter().map(|ext| path.with_extension(ext)).find_map(|p| fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).map(|v| (v, p)))
}

fn copy_name(path: &Path) -> PathBuf {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    path.with_extension(format!("unreadable-{ms}.json"))
}

/// Keeps `bytes` next to `path`. A file that stays broken across launches reuses the copy it already has.
fn keep_copy(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let prefix = format!("{stem}.unreadable-");
    if let Some(dir) = path.parent()
        && let Ok(entries) = fs::read_dir(dir)
    {
        for p in entries.flatten().map(|e| e.path()) {
            let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if n.starts_with(&prefix) && n.ends_with(".json") && fs::read(&p).is_ok_and(|b| b == bytes) {
                return Ok(p);
            }
        }
    }
    let kept = copy_name(path);
    let written = File::create(&kept).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&kept);
        return Err(e);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::Settings;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tunray-store-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn kept(d: &Path) -> Vec<PathBuf> {
        fs::read_dir(d).unwrap().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains(".unreadable-")).collect()
    }

    #[test]
    fn an_unreadable_file_is_kept_before_the_defaults_replace_it() {
        let d = dir("bad");
        let bad = br#"[{"id":"a","name":"x","protocol":{"type":"from-a-newer-version"}}]"#;
        fs::write(d.join("profiles.json"), bad).unwrap();
        let mut notes = Vec::new();
        let loaded: Option<Vec<vpn_core::Profile>> = Store::new(d.clone()).load("profiles.json", &mut notes);
        assert!(loaded.is_none());
        let copies = kept(&d);
        assert_eq!(copies.len(), 1);
        assert_eq!(fs::read(&copies[0]).unwrap(), bad);
        assert!(notes.len() == 1 && notes[0].contains("profiles.unreadable-"), "{notes:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_or_good_file_keeps_no_copy() {
        let d = dir("good");
        let mut notes = Vec::new();
        let missing: Option<Settings> = Store::new(d.clone()).load("settings.json", &mut notes);
        assert!(missing.is_none());
        fs::write(d.join("settings.json"), serde_json::to_vec(&Settings { socks_port: 20808, ..Settings::default() }).unwrap()).unwrap();
        let good: Settings = Store::new(d.clone()).load("settings.json", &mut notes).unwrap();
        assert_eq!(good.socks_port, 20808);
        assert!(kept(&d).is_empty() && notes.is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    const GOOD: &[u8] = br#"[{"id":"a","name":"Home","url":"https://example.com/sub"}]"#;
    const NEWER: &[u8] = br#"[{"id":"b","name":"Work","url":"https://example.com/work"}]"#;

    type Subs = Vec<crate::subs::Subscription>;

    /// Loads `name` with a fresh store (as at launch), then tries to save over it the way `persist` does.
    fn load_then_save(d: &Path, name: &str) -> (Store, Option<Subs>, Vec<String>, Result<(), SaveError>) {
        let store = Store::new(d.to_path_buf());
        let mut notes = Vec::new();
        let loaded: Option<Subs> = store.load(name, &mut notes);
        let saved = store.save(name, b"[]");
        (store, loaded, notes, saved)
    }

    fn assert_held(d: &Path, name: &str, original: &[u8]) {
        let (_, loaded, notes, saved) = load_then_save(d, name);
        assert!(loaded.is_none());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(matches!(saved, Err(SaveError::Held(_))), "{saved:?}");
        assert_eq!(fs::read(d.join(name)).unwrap(), original, "the user's file changed");
        assert!(kept(d).iter().any(|c| fs::read(c).unwrap() == original), "no copy of the original was kept");
    }

    #[test]
    fn malformed_json_is_held_and_never_overwritten() {
        let d = dir("malformed");
        let bad = br#"[{"id":"a","name":"Home",,}]"#;
        fs::write(d.join("subscriptions.json"), bad).unwrap();
        assert_held(&d, "subscriptions.json", bad);
        // A second launch with the same broken file reuses its copy instead of piling up new ones.
        assert_held(&d, "subscriptions.json", bad);
        assert_eq!(kept(&d).len(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_file_is_held() {
        let d = dir("empty");
        fs::write(d.join("subscriptions.json"), b"").unwrap();
        assert_held(&d, "subscriptions.json", b"");
        let (_, _, notes, _) = load_then_save(&d, "subscriptions.json");
        assert!(notes[0].contains("was empty"), "{notes:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_truncated_file_is_held() {
        let d = dir("truncated");
        let cut = &GOOD[..GOOD.len() / 2];
        fs::write(d.join("subscriptions.json"), cut).unwrap();
        assert_held(&d, "subscriptions.json", cut);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_held() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("locked");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(fs::read(&path).is_err(), "the lock didn't stop reads");
        let (store, loaded, notes, saved) = load_then_save(&d, "subscriptions.json");
        assert!(loaded.is_none());
        assert!(notes[0].contains("couldn't be opened"), "{notes:?}");
        assert!(matches!(saved, Err(SaveError::Held(_))), "{saved:?}");
        drop(lock);
        // Still held after the other app lets go: the session's data is the defaults, not the file's.
        assert!(matches!(store.save("subscriptions.json", b"[]"), Err(SaveError::Held(_))));
        assert_eq!(fs::read(&path).unwrap(), GOOD);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_locked_at_save_time_is_reported_and_left_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("locked-save");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let store = Store::new(d.clone());
        assert!(store.load::<Subs>("subscriptions.json", &mut Vec::new()).is_some());
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(matches!(store.save("subscriptions.json", NEWER), Err(SaveError::Io(_))));
        drop(lock);
        assert_eq!(fs::read(&path).unwrap(), GOOD);
        assert!(!path.with_extension("tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// Denies the current user read access to a file, and puts it back when dropped.
    #[cfg(windows)]
    struct DenyRead {
        path: PathBuf,
        user: String,
    }

    /// Without a console, so it also starts when the one this test runs in is gone.
    #[cfg(windows)]
    fn quiet(program: &str) -> std::process::Command {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new(program);
        c.creation_flags(0x0000_0008);
        c
    }

    #[cfg(windows)]
    impl DenyRead {
        fn new(path: &Path) -> Self {
            let who = quiet("whoami").output().unwrap();
            let user = String::from_utf8_lossy(&who.stdout).trim().to_string();
            let me = Self { path: path.to_path_buf(), user };
            let ok = quiet("icacls").arg(&me.path).arg("/deny").arg(format!("{}:(R)", me.user)).output().unwrap();
            assert!(ok.status.success(), "icacls /deny failed: {}", String::from_utf8_lossy(&ok.stdout));
            me
        }
    }

    #[cfg(windows)]
    impl Drop for DenyRead {
        fn drop(&mut self) {
            let _ = quiet("icacls").arg(&self.path).arg("/remove:d").arg(&self.user).output();
        }
    }

    #[cfg(windows)]
    #[test]
    fn an_access_denied_file_is_held() {
        let d = dir("denied");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        {
            let _deny = DenyRead::new(&path);
            let err = fs::read(&path).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::PermissionDenied, "{err}");
            let (_, loaded, notes, saved) = load_then_save(&d, "subscriptions.json");
            assert!(loaded.is_none());
            assert!(notes[0].contains("couldn't be opened"), "{notes:?}");
            assert!(matches!(saved, Err(SaveError::Held(_))), "{saved:?}");
        }
        assert_eq!(fs::read(&path).unwrap(), GOOD);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_interrupted_save_recovers_from_the_backup() {
        let d = dir("interrupted");
        let path = d.join("subscriptions.json");
        let torn = &NEWER[..10];
        fs::write(&path, torn).unwrap();
        fs::write(path.with_extension("tmp"), torn).unwrap();
        fs::write(path.with_extension("bak"), GOOD).unwrap();
        let store = Store::new(d.clone());
        let mut notes = Vec::new();
        let loaded: Subs = store.load("subscriptions.json", &mut notes).unwrap();
        assert_eq!(loaded[0].id, "a");
        assert!(notes[0].contains("last good version") && notes[0].contains("subscriptions.bak"), "{notes:?}");
        assert!(kept(&d).iter().any(|c| fs::read(c).unwrap() == torn));
        // The recovered list can be saved, and the good backup isn't replaced by the torn file.
        store.save("subscriptions.json", NEWER).unwrap();
        assert_eq!(fs::read(&path).unwrap(), NEWER);
        assert_eq!(fs::read(path.with_extension("bak")).unwrap(), GOOD);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_file_recovers_from_the_backup() {
        let d = dir("missing");
        let path = d.join("subscriptions.json");
        fs::write(path.with_extension("tmp"), &NEWER[..10]).unwrap();
        fs::write(path.with_extension("bak"), GOOD).unwrap();
        let mut notes = Vec::new();
        let loaded: Subs = Store::new(d.clone()).load("subscriptions.json", &mut notes).unwrap();
        assert_eq!(loaded[0].id, "a");
        assert!(notes[0].contains("was missing"), "{notes:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_full_disk_leaves_the_original_whole() {
        let d = dir("full");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let store = Store::new(d.clone());
        assert!(store.load::<Subs>("subscriptions.json", &mut Vec::new()).is_some());
        *store.fault.lock().unwrap() = Some(Fault::DiskFullAfter(7));
        match store.save("subscriptions.json", NEWER) {
            Err(SaveError::Io(e)) => assert_eq!(e.kind(), io::ErrorKind::StorageFull),
            other => panic!("{other:?}"),
        }
        assert_eq!(fs::read(&path).unwrap(), GOOD);
        assert!(!path.with_extension("tmp").exists());
        *store.fault.lock().unwrap() = None;
        store.save("subscriptions.json", NEWER).unwrap();
        assert_eq!(fs::read(&path).unwrap(), NEWER);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn stopping_before_the_rename_keeps_the_old_file() {
        let d = dir("stopped");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let store = Store::new(d.clone());
        assert!(store.load::<Subs>("subscriptions.json", &mut Vec::new()).is_some());
        *store.fault.lock().unwrap() = Some(Fault::StopBeforeRename);
        assert!(store.save("subscriptions.json", NEWER).is_err());
        drop(store);
        // Next launch: the old file is complete and loads as it was.
        assert_eq!(fs::read(&path).unwrap(), GOOD);
        let again: Subs = Store::new(d.clone()).load("subscriptions.json", &mut Vec::new()).unwrap();
        assert_eq!(again[0].id, "a");
        // If the main file was lost as well, the complete temp file is the newest good copy.
        fs::write(&path, b"").unwrap();
        let mut notes = Vec::new();
        let newest: Subs = Store::new(d.clone()).load("subscriptions.json", &mut notes).unwrap();
        assert_eq!(newest[0].id, "b");
        assert!(notes[0].contains("subscriptions.tmp"), "{notes:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_save_keeps_the_previous_version_as_bak() {
        let d = dir("bak");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let store = Store::new(d.clone());
        assert!(store.load::<Subs>("subscriptions.json", &mut Vec::new()).is_some());
        store.save("subscriptions.json", NEWER).unwrap();
        assert_eq!(fs::read(&path).unwrap(), NEWER);
        assert_eq!(fs::read(path.with_extension("bak")).unwrap(), GOOD);
        assert!(!path.with_extension("tmp").exists() && !path.with_extension("bak.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn concurrent_saves_leave_one_complete_file() {
        let d = dir("concurrent");
        let path = d.join("subscriptions.json");
        fs::write(&path, GOOD).unwrap();
        let store = std::sync::Arc::new(Store::new(d.clone()));
        assert!(store.load::<Subs>("subscriptions.json", &mut Vec::new()).is_some());
        let payload = |t: usize, i: usize| serde_json::to_vec_pretty(&serde_json::json!([{ "id": format!("{t}-{i}"), "name": "x".repeat(4000), "url": "u" }])).unwrap();
        let threads: Vec<_> = (0..16)
            .map(|t| {
                let store = store.clone();
                std::thread::spawn(move || {
                    for i in 0..25 {
                        store.save("subscriptions.json", &payload(t, i)).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        for p in [path.clone(), path.with_extension("bak")] {
            let v: Subs = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
            assert_eq!(v.len(), 1);
        }
        assert!(!path.with_extension("tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_held_local_password_is_not_replaced() {
        let d = dir("auth");
        let bad = br#"["user", "pa"#;
        fs::write(d.join("local-auth.json"), bad).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            drop(crate::daemon::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores"))));
        });
        assert_eq!(fs::read(d.join("local-auth.json")).unwrap(), bad);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_subscription_update_leaves_a_held_server_list_alone() {
        use std::io::Read;
        let d = dir("sub-update");
        let bad = br#"[{"id":"a","name":"Mine","protocol":{"type":"from-a-newer-version"}}]"#;
        fs::write(d.join("profiles.json"), bad).unwrap();
        // A subscription server on loopback that hands out one Shadowsocks server.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let _ = c.read(&mut buf);
                let body = "ss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8388#Fetched\n";
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let subs = serde_json::json!([{ "id": "s1", "name": "Provider", "url": format!("http://127.0.0.1:{port}/sub") }]);
        fs::write(d.join("subscriptions.json"), serde_json::to_vec(&subs).unwrap()).unwrap();
        let daemon = crate::daemon::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let mut events = daemon.events.subscribe();
        let notices = |events: &mut tokio::sync::broadcast::Receiver<vpn_ipc::Event>| {
            let mut n = 0;
            while let Ok(e) = events.try_recv() {
                n += matches!(e, vpn_ipc::Event::Notice { ref title, .. } if title == "Your server list wasn't saved") as usize;
            }
            n
        };
        let up = daemon.update_sub("s1").await;
        assert_eq!((up.error.as_deref(), up.added), (None, 1), "{up:?}");
        assert_eq!(fs::read(d.join("profiles.json")).unwrap(), bad, "the held server list was written");
        let saved: Subs = serde_json::from_slice(&fs::read(d.join("subscriptions.json")).unwrap()).unwrap();
        assert!(saved[0].updated_at.is_some(), "the subscription file should still be saved");
        assert_eq!(notices(&mut events), 1);
        // Later saves don't repeat the notice, and still leave the file alone.
        daemon.update_sub("s1").await;
        assert_eq!(notices(&mut events), 0);
        assert_eq!(fs::read(d.join("profiles.json")).unwrap(), bad);
        drop(daemon);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_late_save_of_older_data_is_skipped() {
        let dir = dir("ticket");
        let store = Store::new(dir.clone());
        let early = store.ticket();
        store.save("settings.json", b"2").unwrap();
        store.save_as("settings.json", b"1", early).unwrap();
        assert_eq!(fs::read(dir.join("settings.json")).unwrap(), b"2");
        // Another file's newer save doesn't hold this one back.
        store.save_as("results.json", b"1", early).unwrap();
        assert_eq!(fs::read(dir.join("results.json")).unwrap(), b"1");
    }
}
