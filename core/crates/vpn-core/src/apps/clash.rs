//! Clash and Mihomo YAML (a `proxies:` list), as pasted or as stored by Clash Verge Rev,
//! FlClash and Clash Party (formerly Mihomo Party).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use super::spec::{Spec, b, header, list, port, s};
use super::{Entry, env_dir, report_from};
use crate::parse::ImportReport;

pub fn looks_like(text: &str) -> bool {
    text.lines().any(|l| l.trim_start_matches('\u{feff}').starts_with("proxies:"))
}

fn parse_yaml(text: &str) -> Result<Value> {
    let y: yaml_serde::Value = yaml_serde::from_str(text.trim_start_matches('\u{feff}')).context("not valid YAML")?;
    serde_json::to_value(y).context("YAML has values that can't be read")
}

/// One Clash proxy entry as a spec.
pub fn spec_of(p: &Value) -> std::result::Result<Spec, String> {
    let kind = s(p, "type").to_ascii_lowercase();
    let mut sp = Spec { name: s(p, "name"), server: s(p, "server"), port: port(p, "port"), ..Default::default() };
    match kind.as_str() {
        "vless" => {
            sp.user = s(p, "uuid");
            sp.flow = s(p, "flow");
        }
        "vmess" => {
            sp.user = s(p, "uuid");
            sp.alter_id = s(p, "alterId").parse().unwrap_or(0);
            sp.method = s(p, "cipher");
        }
        "trojan" => sp.user = s(p, "password"),
        "ss" => {
            sp.kind = "ss".into();
            sp.method = s(p, "cipher");
            sp.user = s(p, "password");
            let plugin = s(p, "plugin");
            if !plugin.is_empty() {
                let opts: Vec<String> = p.get("plugin-opts").and_then(Value::as_object).map(|o| o.iter().map(|(k, v)| if v.is_string() { format!("{k}={}", v.as_str().unwrap_or_default()) } else { format!("{k}={v}") }).collect()).unwrap_or_default();
                sp.plugin = std::iter::once(plugin).chain(opts).collect::<Vec<_>>().join(";");
            }
            return Ok(sp);
        }
        "hysteria2" | "hy2" => {
            sp.kind = "hysteria2".into();
            sp.user = s(p, "password");
            sp.sni = s(p, "sni");
            sp.insecure = b(p, "skip-cert-verify");
            sp.obfs = s(p, "obfs");
            sp.obfs_password = s(p, "obfs-password");
            return Ok(sp);
        }
        "" => return Err("proxy has no type".into()),
        other => return Err(format!("{other} proxies are not supported yet")),
    }
    sp.kind = kind.clone();
    let reality = p.get("reality-opts").filter(|r| r.is_object());
    let tls = kind == "trojan" || b(p, "tls") || reality.is_some();
    if tls {
        sp.security = "tls".into();
        sp.sni = s(p, "servername");
        if sp.sni.is_empty() {
            sp.sni = s(p, "sni");
        }
        sp.fp = s(p, "client-fingerprint");
        sp.alpn = list(p, "alpn");
        sp.insecure = b(p, "skip-cert-verify");
        if let Some(r) = reality {
            sp.security = "reality".into();
            sp.pbk = s(r, "public-key");
            sp.sid = s(r, "short-id");
        }
    } else {
        sp.security = "none".into();
    }
    sp.net = s(p, "network");
    match sp.net.as_str() {
        "ws" | "httpupgrade" => {
            if let Some(o) = p.get("ws-opts") {
                sp.path = s(o, "path");
                sp.host = o.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
                if b(o, "v2ray-http-upgrade") {
                    sp.net = "httpupgrade".into();
                }
            }
        }
        "grpc" => {
            if let Some(o) = p.get("grpc-opts") {
                sp.service_name = s(o, "grpc-service-name");
            }
        }
        "xhttp" | "splithttp" => {
            sp.net = "xhttp".into();
            if let Some(o) = p.get("xhttp-opts") {
                sp.path = s(o, "path");
                sp.host = s(o, "host");
                sp.mode = s(o, "mode");
            }
        }
        "http" => {
            sp.net = "tcp".into();
            sp.header_type = "http".into();
            if let Some(o) = p.get("http-opts") {
                sp.path = list(o, "path").into_iter().next().unwrap_or_default();
                sp.host = o.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
            }
        }
        "h2" => {
            if let Some(o) = p.get("h2-opts") {
                sp.path = s(o, "path");
                sp.host = list(o, "host").into_iter().next().unwrap_or_default();
            }
        }
        _ => {}
    }
    Ok(sp)
}

pub fn entries_from_value(v: &Value, group: &str) -> Vec<Entry> {
    let Some(proxies) = v.get("proxies").and_then(Value::as_array) else { return Vec::new() };
    proxies.iter().map(|p| Entry::new(spec_of(p).and_then(|sp| sp.to_link()), group)).collect()
}

pub fn entries_from_text(text: &str, group: &str) -> Result<Vec<Entry>> {
    Ok(entries_from_value(&parse_yaml(text)?, group))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Flavor {
    VergeRev,
    FlClash,
    Party,
}

#[derive(Debug, Clone)]
pub struct Install {
    pub name: &'static str,
    pub flavor: Flavor,
    pub root: PathBuf,
}

impl Flavor {
    fn name(self) -> &'static str {
        match self {
            Flavor::VergeRev => "Clash Verge Rev",
            Flavor::FlClash => "FlClash",
            Flavor::Party => "Clash Party",
        }
    }
}

fn known_roots() -> Vec<(Flavor, PathBuf)> {
    let mut v = Vec::new();
    v.extend(env_dir("APPDATA", "io.github.clash-verge-rev.clash-verge-rev").map(|p| (Flavor::VergeRev, p)));
    v.extend(env_dir("APPDATA", r"com.follow\clash").map(|p| (Flavor::FlClash, p)));
    v.extend(env_dir("APPDATA", "mihomo-party").map(|p| (Flavor::Party, p)));
    v
}

pub fn find() -> Vec<Install> {
    known_roots().into_iter().filter(|(_, root)| root.join("profiles").is_dir()).map(|(flavor, root)| Install { name: flavor.name(), flavor, root }).collect()
}

/// Profile display names from the app's index file, keyed by file stem.
fn profile_names(inst: &Install) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let index = match inst.flavor {
        Flavor::VergeRev => inst.root.join("profiles.yaml"),
        Flavor::Party => inst.root.join("profile.yaml"),
        // FlClash keeps names in its own database.
        Flavor::FlClash => return m,
    };
    let Ok(text) = std::fs::read_to_string(index) else { return m };
    let Ok(v) = parse_yaml(&text) else { return m };
    for item in v.get("items").and_then(Value::as_array).into_iter().flatten() {
        let name = s(item, "name");
        if name.is_empty() {
            continue;
        }
        let file = s(item, "file");
        let stem = if !file.is_empty() {
            Path::new(&file).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()
        } else {
            let id = s(item, "uid");
            if id.is_empty() { s(item, "id") } else { id }
        };
        if !stem.is_empty() {
            m.insert(stem, name);
        }
    }
    m
}

pub fn import_install(inst: &Install) -> Result<ImportReport> {
    let names = profile_names(inst);
    let fallback = format!("From {}", inst.name);
    let dir = inst.root.join("profiles");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort();
    let mut entries = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        // Clash Verge Rev also keeps merge and script files here; they have no proxies list.
        if !looks_like(&text) {
            continue;
        }
        let stem = f.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let group = names.get(&stem).cloned().unwrap_or_else(|| fallback.clone());
        if let Ok(e) = entries_from_text(&text, &group) {
            entries.extend(e);
        }
    }
    Ok(report_from(entries, inst.name))
}

/// A Clash YAML file, or an app data folder from one of the supported Clash clients.
pub fn import_path(p: &Path) -> Result<ImportReport> {
    if p.is_file() {
        let text = std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
        return Ok(report_from(entries_from_text(&text, "From Clash")?, "Clash"));
    }
    let root = if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("profiles")) { p.parent().unwrap_or(p).to_path_buf() } else { p.to_path_buf() };
    if !root.join("profiles").is_dir() {
        bail!("No Clash profiles folder was found in {}", p.display());
    }
    let flavor = if root.join("profiles.yaml").is_file() {
        Flavor::VergeRev
    } else if root.join("profile.yaml").is_file() {
        Flavor::Party
    } else {
        known_roots().into_iter().find(|(_, r)| *r == root).map(|(f, _)| f).unwrap_or(Flavor::FlClash)
    };
    import_install(&Install { name: flavor.name(), flavor, root })
}
