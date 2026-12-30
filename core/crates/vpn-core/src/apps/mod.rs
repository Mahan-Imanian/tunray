// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Importers for other desktop proxy clients and pasted configs. Each source is turned into share links and fed
//! through the link parser, so protocol handling lives in one place. HTTP proxies, which have no share link, go
//! through the parser's importer-only HTTP form.

pub mod clash;
pub mod nekoray;
pub mod singbox;
mod spec;
pub mod xray;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

pub use spec::Spec;

use crate::parse::{ImportReport, Skipped, parse_link, scheme_of};

pub enum Item {
    Link(String),
    Profile(Box<crate::model::Profile>),
}

pub struct Entry {
    pub item: Result<Item, String>,
    pub group: String,
}

impl Entry {
    pub fn new(link: Result<String, String>, group: impl Into<String>) -> Self {
        Entry { item: link.map(Item::Link), group: group.into() }
    }

    pub fn from_spec(spec: Result<Spec, String>, group: impl Into<String>) -> Self {
        Entry { item: spec.and_then(|sp| sp.item()), group: group.into() }
    }
}

/// `base`, or `base 2`, `base 3` and so on when that name is taken.
pub fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_string();
    let mut n = 2;
    while taken(&name) {
        name = format!("{base} {n}");
        n += 1;
    }
    name
}

/// One of the source app's server groups. `url` is empty for a group that isn't a subscription.
pub(crate) struct Group {
    pub id: String,
    pub name: String,
    pub url: String,
}

/// Group names by id, and the subscriptions as name and address. TunRay tells a subscription's servers by their group
/// name, while v2rayN and NekoRay allow the same name twice, so a repeated name gets a number.
pub(crate) fn name_groups(groups: Vec<Group>) -> (HashMap<String, String>, Vec<(String, String)>) {
    let (mut names, mut subs, mut taken) = (HashMap::new(), Vec::new(), HashSet::new());
    for g in groups {
        let url = Some(g.url.trim()).filter(|u| u.starts_with("http"));
        let base = match (g.name.trim(), url) {
            ("", None) => continue,
            ("", Some(u)) => url::Url::parse(u).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_else(|| "Subscription".into()),
            (name, _) => name.to_string(),
        };
        let name = free_name(&base, |n| taken.contains(n));
        taken.insert(name.clone());
        names.insert(g.id, name.clone());
        subs.extend(url.map(|u| (name, u.to_string())));
    }
    (names, subs)
}

pub fn report_from(entries: Vec<Entry>, source: &str) -> ImportReport {
    let mut report = ImportReport::default();
    let mut seen = HashSet::new();
    for (i, e) in entries.into_iter().enumerate() {
        let line = i + 1;
        let parsed = match e.item {
            Err(reason) => Err(Skipped { line, scheme: source.to_string(), reason }),
            Ok(Item::Profile(p)) => Ok(*p),
            Ok(Item::Link(link)) => parse_link(&link).map_err(|err| Skipped { line, scheme: scheme_of(&link), reason: err.to_string() }),
        };
        match parsed {
            Err(s) => report.skipped.push(s),
            Ok(mut p) => {
                if seen.insert(p.id.clone()) {
                    p.group = e.group;
                    report.profiles.push(p);
                } else {
                    report.duplicates += 1;
                }
            }
        }
    }
    report
}

/// Recognises a pasted whole config (Clash YAML, Xray JSON or sing-box JSON). Returns None for link lists.
pub fn detect_text(text: &str) -> Option<ImportReport> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if t.starts_with('[') {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        return xray::looks_like(&v).then(|| xray::report(&v, "From Xray"));
    }
    if t.starts_with('{') {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        // Xray outbounds name their kind in "protocol", sing-box ones in "type".
        if xray::looks_like(&v) {
            return Some(xray::report(&v, "From Xray"));
        }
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
    /// The key to pass back when importing: v2rayn or nekoray.
    pub app: &'static str,
    pub name: String,
    pub path: PathBuf,
    pub profiles: usize,
    pub skipped: usize,
    pub note: Option<String>,
}

fn counted(app: &'static str, name: String, path: PathBuf, r: Result<ImportReport>) -> DetectedApp {
    match r {
        Ok(r) => DetectedApp { app, name, path, profiles: r.profiles.len(), skipped: r.skipped.len(), note: None },
        Err(e) => DetectedApp { app, name, path, profiles: 0, skipped: 0, note: Some(format!("{e:#}")) },
    }
}

pub fn detect() -> Vec<DetectedApp> {
    let mut out = Vec::new();
    for db in crate::v2rayn::default_db_paths().into_iter().filter(|p| p.exists()) {
        let r = crate::v2rayn::import(&db);
        out.push(counted("v2rayn", "v2rayN".into(), db, r));
    }
    // Throne is NekoRay's later name and its forks keep the same layout, so all show as NekoRay.
    for inst in nekoray::find() {
        let r = nekoray::import_install(&inst);
        let mut d = counted("nekoray", "NekoRay".into(), inst.root.clone(), r);
        if d.note.is_none() {
            d.note = inst.note.clone();
        }
        out.push(d);
    }
    out
}

/// Imports from an app. Without a path, the first install of that app holding profiles is used.
pub fn import(app: &str, path: Option<&Path>) -> Result<ImportReport> {
    match app {
        "v2rayn" => {
            let db = match path {
                Some(p) if p.is_dir() => [p.join("guiConfigs").join("guiNDB.db"), p.join("guiNDB.db")].into_iter().find(|x| x.exists()).unwrap_or_else(|| p.to_path_buf()),
                Some(p) => p.to_path_buf(),
                None => match crate::v2rayn::find_db() {
                    Some(db) => db,
                    None => bail!("v2rayN was not found. Choose its guiConfigs{}guiNDB.db file", std::path::MAIN_SEPARATOR),
                },
            };
            crate::v2rayn::import(&db)
        }
        "nekoray" | "nekobox" | "throne" => match path {
            Some(p) => nekoray::import_path(p),
            None => first(nekoray::find(), nekoray::import_install, "NekoRay was not found. Choose its folder"),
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

/// Where desktop apps on Linux and macOS keep their data, the usual folder first.
#[cfg(not(windows))]
pub(crate) fn unix_data_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    if cfg!(target_os = "macos") {
        return vec![home.join("Library/Application Support"), home.join("Library/Preferences")];
    }
    let set = |var: &str, usual: &str| std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(usual));
    vec![set("XDG_DATA_HOME", ".local/share"), set("XDG_CONFIG_HOME", ".config"), home]
}

/// Top-level folders on C:\ and D:\ whose names start with one of `prefixes`.
#[cfg(windows)]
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

#[cfg(windows)]
pub(crate) fn env_dir(var: &str, rel: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|p| PathBuf::from(p).join(rel))
}
