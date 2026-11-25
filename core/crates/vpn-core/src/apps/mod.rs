//! Importers for other desktop proxy clients. Each source is turned into share links and fed
//! through the link parser, so protocol handling lives in one place.

pub mod clash;
pub mod nekoray;
pub mod singbox;
mod spec;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

pub use spec::Spec;

use crate::parse::{ImportReport, Skipped, parse_link, scheme_of};

/// One profile found in another app: a share link, or the reason it could not become one.
pub struct Entry {
    pub link: Result<String, String>,
    pub group: String,
}

impl Entry {
    pub fn new(link: Result<String, String>, group: impl Into<String>) -> Self {
        Entry { link, group: group.into() }
    }
}

/// Parses each entry's link, tags it with the entry's group and drops duplicates.
pub fn report_from(entries: Vec<Entry>, source: &str) -> ImportReport {
    let mut report = ImportReport::default();
    let mut seen = HashSet::new();
    for (i, e) in entries.into_iter().enumerate() {
        let line = i + 1;
        match e.link {
            Err(reason) => report.skipped.push(Skipped { line, scheme: source.to_string(), reason }),
            Ok(link) => match parse_link(&link) {
                Ok(mut p) => {
                    if seen.insert(p.id.clone()) {
                        p.group = e.group;
                        report.profiles.push(p);
                    } else {
                        report.duplicates += 1;
                    }
                }
                Err(err) => report.skipped.push(Skipped { line, scheme: scheme_of(&link), reason: err.to_string() }),
            },
        }
    }
    report
}

/// Recognises a pasted whole config (Clash YAML or sing-box JSON). Returns None for link lists.
pub fn detect_text(text: &str) -> Option<ImportReport> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if t.starts_with('{') {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        if v.get("outbounds").is_some_and(|o| o.is_array()) {
            return Some(report_from(singbox::entries(&v, "From sing-box"), "sing-box"));
        }
        return None;
    }
    if clash::looks_like(t) {
        return clash::entries_from_text(t, "From Clash").ok().map(|e| report_from(e, "Clash"));
    }
    None
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DetectedApp {
    /// The key to pass back when importing: v2rayn, nekoray, clash or singbox.
    pub app: &'static str,
    /// Display name, e.g. "NekoBox" or "Clash Verge Rev".
    pub name: String,
    pub path: PathBuf,
    /// Profiles that would be imported.
    pub profiles: usize,
    /// Profiles that would be skipped (unsupported types, broken entries).
    pub skipped: usize,
    /// Why nothing can be read from this install, when that is the case.
    pub note: Option<String>,
}

fn counted(app: &'static str, name: String, path: PathBuf, r: Result<ImportReport>) -> DetectedApp {
    match r {
        Ok(r) => DetectedApp { app, name, path, profiles: r.profiles.len(), skipped: r.skipped.len(), note: None },
        Err(e) => DetectedApp { app, name, path, profiles: 0, skipped: 0, note: Some(format!("{e:#}")) },
    }
}

/// Every supported app found on this PC, with what an import would bring in.
pub fn detect() -> Vec<DetectedApp> {
    let mut out = Vec::new();
    for db in crate::v2rayn::default_db_paths().into_iter().filter(|p| p.exists()) {
        let r = crate::v2rayn::import(&db);
        out.push(counted("v2rayn", "v2rayN".into(), db, r));
    }
    for inst in nekoray::find() {
        let r = nekoray::import_install(&inst);
        let mut d = counted("nekoray", inst.name.clone(), inst.root.clone(), r);
        if d.note.is_none() {
            d.note = inst.note.clone();
        }
        out.push(d);
    }
    for inst in clash::find() {
        let r = clash::import_install(&inst);
        out.push(counted("clash", inst.name.to_string(), inst.root.clone(), r));
    }
    for inst in singbox::find() {
        let r = singbox::import_install(&inst);
        out.push(counted("singbox", inst.name.to_string(), inst.root.clone(), r));
    }
    out
}

/// Imports from an app. Without a path, the first install of that app holding profiles is used.
pub fn import(app: &str, path: Option<&Path>) -> Result<ImportReport> {
    match app {
        "v2rayn" => {
            let db = match path {
                Some(p) if p.is_dir() => [p.join(r"guiConfigs\guiNDB.db"), p.join("guiNDB.db")].into_iter().find(|x| x.exists()).unwrap_or_else(|| p.to_path_buf()),
                Some(p) => p.to_path_buf(),
                None => match crate::v2rayn::find_db() {
                    Some(db) => db,
                    None => bail!("v2rayN was not found. Choose its guiConfigs\\guiNDB.db file"),
                },
            };
            crate::v2rayn::import(&db)
        }
        "nekoray" | "nekobox" | "throne" => match path {
            Some(p) => nekoray::import_path(p),
            None => first(nekoray::find(), nekoray::import_install, "NekoRay, NekoBox or Throne was not found. Choose its folder"),
        },
        "clash" => match path {
            Some(p) => clash::import_path(p),
            None => first(clash::find(), clash::import_install, "No Clash Verge Rev, FlClash or Clash Party profiles were found. Choose a profile file or folder"),
        },
        "singbox" | "hiddify" => match path {
            Some(p) => singbox::import_path(p),
            None => first(singbox::find(), singbox::import_install, "No Hiddify profiles were found. Choose a sing-box config file"),
        },
        other => bail!("Importing from `{other}` is not supported"),
    }
}

fn first<I>(installs: Vec<I>, f: fn(&I) -> Result<ImportReport>, missing: &str) -> Result<ImportReport> {
    let mut last = None;
    for inst in &installs {
        match f(inst) {
            Ok(r) if !r.profiles.is_empty() => return Ok(r),
            other => last = Some(other),
        }
    }
    match last {
        Some(r) => r,
        None => bail!("{missing}"),
    }
}

/// Top-level folders on C:\ and D:\ whose names start with one of `prefixes`.
pub(crate) fn top_level_dirs(prefixes: &[&str]) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for drive in [r"C:\", r"D:\"] {
        let Ok(rd) = std::fs::read_dir(drive) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if prefixes.iter().any(|p| name.starts_with(p)) && e.path().is_dir() {
                v.push(e.path());
            }
        }
    }
    v
}

pub(crate) fn env_dir(var: &str, rel: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|p| PathBuf::from(p).join(rel))
}
