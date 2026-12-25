// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! NekoRay, NekoBox and Throne. The classic layout keeps one JSON file per profile in
//! `config/profiles` and group names in `config/groups`. Current Throne keeps the same data in
//! `config/throne.db`, with each profile's outbound stored as sing-box JSON.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use super::spec::{Spec, b, list, port, s};
use super::{Entry, report_from, singbox};
use crate::parse::ImportReport;

#[derive(Debug, Clone)]
pub enum Layout {
    Json {
        profiles: PathBuf,
        groups: PathBuf,
    },
    ThroneDb(PathBuf),
    /// Newer NekoBox forks keep profiles in a LevelDB store in their own binary format.
    LevelDb,
}

#[derive(Debug, Clone)]
pub struct Install {
    pub name: String,
    pub root: PathBuf,
    pub layout: Layout,
    pub note: Option<String>,
}

fn has_profile_files(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| is_profile_file(&e.path()))).unwrap_or(false)
}

fn is_profile_file(p: &Path) -> bool {
    p.is_file() && matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("json" | "cfg"))
}

fn app_name(root: &Path, throne: bool) -> String {
    let lower = root.to_string_lossy().to_ascii_lowercase();
    if throne || lower.contains("throne") || root.join("Throne.exe").exists() {
        "Throne".into()
    } else if lower.contains("nekobox") || root.join("nekobox.exe").exists() {
        "NekoBox".into()
    } else {
        "NekoRay".into()
    }
}

/// Works out the layout from an app folder, its config folder, its profiles folder or throne.db.
pub fn resolve(p: &Path) -> Option<Install> {
    if p.is_file() {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("db")) {
            let root = p.parent().map(|d| if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("config")) { d.parent().unwrap_or(d) } else { d }).unwrap_or(p);
            return Some(Install { name: "Throne".into(), root: root.to_path_buf(), layout: Layout::ThroneDb(p.to_path_buf()), note: None });
        }
        return None;
    }
    let mut bases = vec![p.join("config"), p.join("settings"), p.to_path_buf()];
    if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("profiles"))
        && let Some(parent) = p.parent()
    {
        bases.insert(0, parent.to_path_buf());
    }
    for base in &bases {
        let db = base.join("throne.db");
        if db.is_file() {
            return Some(Install { name: "Throne".into(), root: p.to_path_buf(), layout: Layout::ThroneDb(db), note: None });
        }
        let profiles = base.join("profiles");
        if has_profile_files(&profiles) {
            return Some(Install { name: app_name(p, false), root: p.to_path_buf(), layout: Layout::Json { profiles, groups: base.join("groups") }, note: None });
        }
    }
    if p.join("settings").join("iblis.leveldb").is_dir() {
        return Some(Install {
            name: app_name(p, false),
            root: p.to_path_buf(),
            layout: Layout::LevelDb,
            note: Some("This NekoBox version keeps its profiles in a LevelDB database that can't be read. In NekoBox, select the profiles, copy them as share links and paste them here.".into()),
        });
    }
    None
}

#[cfg(not(windows))]
pub fn candidate_dirs() -> Vec<PathBuf> {
    super::unix_data_dirs().iter().flat_map(|d| ["nekoray", "nekobox", "Throne"].map(|n| d.join(n))).collect()
}

#[cfg(windows)]
pub fn candidate_dirs() -> Vec<PathBuf> {
    use super::{env_dir, top_level_dirs};
    let mut v = top_level_dirs(&["nekoray", "nekobox", "throne"]);
    for var in ["APPDATA", "LOCALAPPDATA", "ProgramFiles"] {
        for name in ["nekoray", "nekobox", "Throne"] {
            v.extend(env_dir(var, name));
        }
    }
    v
}

pub fn find() -> Vec<Install> {
    let mut out: Vec<Install> = Vec::new();
    for dir in candidate_dirs() {
        if let Some(i) = resolve(&dir)
            && !out.iter().any(|o| o.root == i.root)
        {
            out.push(i);
        }
    }
    out
}

pub fn import_path(p: &Path) -> Result<ImportReport> {
    let inst = resolve(p).with_context(|| format!("No NekoRay, NekoBox or Throne profiles were found in {}", p.display()))?;
    import_install(&inst)
}

pub fn import_install(inst: &Install) -> Result<ImportReport> {
    let fallback = format!("From {}", inst.name);
    let entries = match &inst.layout {
        Layout::Json { profiles, groups } => json_entries(profiles, groups, &fallback)?,
        Layout::ThroneDb(db) => throne_entries(db, &fallback)?,
        Layout::LevelDb => bail!("{}", inst.note.clone().unwrap_or_default()),
    };
    let mut report = report_from(entries, &inst.name);
    report.subscriptions = match &inst.layout {
        Layout::Json { groups, .. } => group_subscriptions(groups),
        Layout::ThroneDb(db) => throne_subscriptions(db),
        Layout::LevelDb => Vec::new(),
    };
    Ok(report)
}

fn read_json(p: &Path) -> std::result::Result<Value, String> {
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    if bytes.starts_with(b"NekoBox") {
        return Err("stored in NekoBox's binary format".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("not valid JSON: {e}"))
}

fn group_names(dir: &Path) -> HashMap<i64, String> {
    let mut m = HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return m };
    for e in rd.flatten() {
        let p = e.path();
        if !is_profile_file(&p) {
            continue;
        }
        if let Ok(v) = read_json(&p)
            && let Some(id) = v.get("id").and_then(Value::as_i64)
        {
            let name = s(&v, "name");
            if !name.is_empty() {
                m.insert(id, name);
            }
        }
    }
    m
}

/// Groups that are subscriptions carry their address in `url`.
fn group_subscriptions(dir: &Path) -> Vec<(String, String)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| is_profile_file(&e.path()))
        .filter_map(|e| read_json(&e.path()).ok())
        .filter_map(|v| {
            let url = s(&v, "url");
            url.starts_with("http").then(|| (s(&v, "name"), url))
        })
        .collect()
}

fn throne_subscriptions(db: &Path) -> Vec<(String, String)> {
    let Ok(conn) = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { return Vec::new() };
    let Ok(mut st) = conn.prepare("select name, url from groups") else { return Vec::new() };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) else { return Vec::new() };
    rows.flatten().filter(|(_, u)| u.starts_with("http")).collect()
}

fn json_entries(profiles: &Path, groups: &Path, fallback: &str) -> Result<Vec<Entry>> {
    let names = group_names(groups);
    let mut files: Vec<(i64, PathBuf)> = std::fs::read_dir(profiles)
        .with_context(|| format!("reading {}", profiles.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_profile_file(p))
        .map(|p| (p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse().ok()).unwrap_or(i64::MAX), p))
        .collect();
    files.sort();
    Ok(files
        .into_iter()
        .map(|(_, p)| match read_json(&p) {
            Ok(v) => {
                let group = v.get("gid").and_then(Value::as_i64).and_then(|g| names.get(&g).cloned()).unwrap_or_else(|| fallback.to_string());
                Entry::new(spec_of(&v).and_then(|sp| sp.to_link()), group)
            }
            Err(e) => Entry::new(Err(e), fallback),
        })
        .collect())
}

pub fn spec_of(v: &Value) -> std::result::Result<Spec, String> {
    let kind = s(v, "type").to_ascii_lowercase();
    let bean = v.get("bean").ok_or("profile has no bean")?;
    let mut sp = Spec { name: s(bean, "name"), server: s(bean, "addr"), port: port(bean, "port"), ..Default::default() };
    match kind.as_str() {
        "vless" | "trojan" => {
            sp.kind = kind.clone();
            sp.user = s(bean, "pass");
            sp.flow = s(bean, "flow");
        }
        "vmess" => {
            sp.kind = kind.clone();
            sp.user = s(bean, "id");
            sp.alter_id = s(bean, "aid").parse().unwrap_or(0);
            sp.method = s(bean, "sec");
        }
        "shadowsocks" => {
            sp.kind = "ss".into();
            sp.method = s(bean, "method");
            sp.user = s(bean, "pass");
            let plugin = s(bean, "plugin");
            let opts = s(bean, "plugin_opts");
            sp.plugin = if opts.is_empty() { plugin } else { format!("{plugin};{opts}") };
            return Ok(sp);
        }
        "hysteria2" => {
            sp.kind = kind.clone();
            sp.user = s(bean, "password");
            sp.sni = s(bean, "sni");
            sp.insecure = b(bean, "allowInsecure");
            sp.obfs_password = s(bean, "obfsPassword");
            return Ok(sp);
        }
        "" => return Err("profile has no type".into()),
        other => return Err(format!("{other} profiles are not supported yet")),
    }
    if let Some(st) = bean.get("stream") {
        sp.net = s(st, "net");
        sp.host = s(st, "host");
        sp.path = s(st, "path");
        sp.header_type = s(st, "h_type");
        sp.sni = s(st, "sni");
        sp.alpn = list(st, "alpn");
        sp.insecure = b(st, "insecure");
        sp.fp = s(st, "utls");
        sp.pbk = s(st, "pbk");
        sp.sid = s(st, "sid");
        sp.spx = s(st, "spx");
        sp.mode = s(st, "xhttp_mode");
        sp.xhttp_extra = s(st, "xhttp_extra");
        // NekoRay marks REALITY as "tls" with a public key set.
        sp.security = match s(st, "sec").as_str() {
            _ if !sp.pbk.is_empty() => "reality".into(),
            "" | "none" => "none".into(),
            other => other.to_string(),
        };
    } else if kind == "trojan" {
        sp.security = "tls".into();
    }
    Ok(sp)
}

fn throne_entries(db: &Path, fallback: &str) -> Result<Vec<Entry>> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).with_context(|| format!("opening {}", db.display()))?;
    let mut groups = HashMap::new();
    if let Ok(mut st) = conn.prepare("select id, name from groups") {
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for (id, name) in rows.flatten() {
            if !name.is_empty() {
                groups.insert(id, name);
            }
        }
    }
    let mut st = conn.prepare("select type, name, gid, outbound_json from profiles order by id")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(3)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (kind, name, gid, outbound) = row?;
        let group = gid.and_then(|g| groups.get(&g).cloned()).unwrap_or_else(|| fallback.to_string());
        let link = match outbound.as_deref().map(serde_json::from_str::<Value>) {
            Some(Ok(mut v)) => {
                if s(&v, "type").is_empty()
                    && let (Some(obj), Some(k)) = (v.as_object_mut(), kind.as_ref())
                {
                    obj.insert("type".into(), Value::String(k.clone()));
                }
                singbox::spec_of(&v).and_then(|o| o.ok_or_else(|| format!("{} profiles are not supported yet", s(&v, "type")))).map(|mut sp| {
                    if let Some(n) = name.filter(|n| !n.is_empty()) {
                        sp.name = n;
                    }
                    sp
                })
            }
            Some(Err(e)) => Err(format!("outbound is not valid JSON: {e}")),
            None => Err("profile has no outbound".into()),
        };
        out.push(Entry::from_spec(link, group));
    }
    Ok(out)
}
