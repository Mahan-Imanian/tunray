//! sing-box configs (an `outbounds` array), as pasted or as stored by Hiddify. Hiddify keeps
//! each profile's content in `configs/<id>.json` under its data folder; that content is
//! whatever the subscription served, so it goes through the general text importer.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use super::spec::{Spec, b, header, list, port, s};
use super::{Entry, env_dir};
use crate::parse::{ImportReport, import_text};

/// Outbound types that route traffic but are not servers; they are left out quietly.
const NOT_SERVERS: &[&str] = &["selector", "urltest", "direct", "block", "dns", "loadbalance", "fallback"];

/// One sing-box outbound as a spec. Ok(None) for selectors and other non-server outbounds.
pub fn spec_of(o: &Value) -> std::result::Result<Option<Spec>, String> {
    let kind = s(o, "type").to_ascii_lowercase();
    if NOT_SERVERS.contains(&kind.as_str()) {
        return Ok(None);
    }
    let mut sp = Spec { name: s(o, "tag"), server: s(o, "server"), port: port(o, "server_port"), ..Default::default() };
    match kind.as_str() {
        "vless" => {
            sp.user = s(o, "uuid");
            sp.flow = s(o, "flow");
        }
        "vmess" => {
            sp.user = s(o, "uuid");
            sp.method = s(o, "security");
            sp.alter_id = s(o, "alter_id").parse().unwrap_or(0);
        }
        "trojan" | "hysteria2" => sp.user = s(o, "password"),
        "shadowsocks" => {
            sp.method = s(o, "method");
            sp.user = s(o, "password");
            let plugin = s(o, "plugin");
            let opts = s(o, "plugin_opts");
            sp.plugin = if opts.is_empty() { plugin } else { format!("{plugin};{opts}") };
        }
        "" => return Err("outbound has no type".into()),
        other => return Err(format!("{other} outbounds are not supported yet")),
    }
    sp.kind = if kind == "shadowsocks" { "ss".into() } else { kind.clone() };
    let tls = o.get("tls").filter(|t| b(t, "enabled"));
    if let Some(t) = tls {
        sp.security = "tls".into();
        sp.sni = s(t, "server_name");
        sp.insecure = b(t, "insecure");
        sp.alpn = list(t, "alpn");
        if let Some(u) = t.get("utls").filter(|u| b(u, "enabled")) {
            sp.fp = s(u, "fingerprint");
        }
        if let Some(r) = t.get("reality").filter(|r| b(r, "enabled")) {
            sp.security = "reality".into();
            sp.pbk = s(r, "public_key");
            sp.sid = s(r, "short_id");
        }
    } else {
        sp.security = "none".into();
    }
    if kind == "hysteria2"
        && let Some(ob) = o.get("obfs")
    {
        sp.obfs = s(ob, "type");
        sp.obfs_password = s(ob, "password");
    }
    if let Some(tr) = o.get("transport") {
        sp.net = s(tr, "type");
        sp.path = s(tr, "path");
        sp.service_name = s(tr, "service_name");
        sp.host = tr.get("headers").map(|h| header(h, "Host")).unwrap_or_default();
        if sp.host.is_empty() {
            sp.host = match tr.get("host") {
                Some(Value::Array(a)) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(),
                Some(Value::String(h)) => h.clone(),
                _ => String::new(),
            };
        }
        if sp.net == "http" && tls.is_none() {
            // Plain HTTP transport is the TCP header obfuscation in Xray terms.
            sp.net = "tcp".into();
            sp.header_type = "http".into();
        }
    }
    Ok(Some(sp))
}

pub fn entries(config: &Value, group: &str) -> Vec<Entry> {
    let Some(obs) = config.get("outbounds").and_then(Value::as_array) else { return Vec::new() };
    obs.iter()
        .filter_map(|o| match spec_of(o) {
            Ok(None) => None,
            Ok(Some(sp)) => Some(Entry::new(sp.to_link(), group)),
            Err(e) => Some(Entry::new(Err(e), group)),
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct Install {
    pub name: &'static str,
    pub root: PathBuf,
    pub configs: PathBuf,
}

pub fn find() -> Vec<Install> {
    let mut out = Vec::new();
    if let Some(root) = env_dir("APPDATA", r"Hiddify\hiddify") {
        let configs = root.join("configs");
        if configs.is_dir() {
            out.push(Install { name: "Hiddify", root, configs });
        }
    }
    out
}

fn import_file(p: &Path, group: &str) -> Result<ImportReport> {
    let text = std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    let mut r = import_text(&text);
    r.profiles.iter_mut().filter(|x| x.group.is_empty() || x.group.starts_with("From ")).for_each(|x| x.group = group.to_string());
    Ok(r)
}

fn merge(into: &mut ImportReport, r: ImportReport) {
    for p in r.profiles {
        if into.profiles.iter().any(|x| x.id == p.id) {
            into.duplicates += 1;
        } else {
            into.profiles.push(p);
        }
    }
    into.duplicates += r.duplicates;
    into.skipped.extend(r.skipped);
}

fn import_dir(dir: &Path, group: &str) -> Result<ImportReport> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    let mut report = ImportReport::default();
    for f in files {
        if let Ok(r) = import_file(&f, group) {
            merge(&mut report, r);
        }
    }
    Ok(report)
}

pub fn import_install(inst: &Install) -> Result<ImportReport> {
    import_dir(&inst.configs, &format!("From {}", inst.name))
}

/// A sing-box config file, a Hiddify data folder or its configs folder.
pub fn import_path(p: &Path) -> Result<ImportReport> {
    if p.is_file() {
        return import_file(p, "From sing-box");
    }
    let configs = if p.join("configs").is_dir() { p.join("configs") } else { p.to_path_buf() };
    import_dir(&configs, "From Hiddify")
}
