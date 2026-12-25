// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use base64::Engine;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OpenFlags};
use url::form_urlencoded;

use crate::apps::{Entry, report_from};
use crate::parse::ImportReport;

#[cfg(not(windows))]
pub fn default_db_paths() -> Vec<PathBuf> {
    crate::apps::unix_data_dirs().into_iter().map(|d| d.join("v2rayN/guiConfigs/guiNDB.db")).collect()
}

#[cfg(windows)]
pub fn default_db_paths() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from(r"D:\v2rayN\guiConfigs\guiNDB.db"), PathBuf::from(r"C:\v2rayN\guiConfigs\guiNDB.db")];
    if let Some(p) = std::env::var_os("USERPROFILE") {
        v.push(PathBuf::from(p).join(r"v2rayN\guiConfigs\guiNDB.db"));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        v.push(PathBuf::from(p).join(r"v2rayN\guiConfigs\guiNDB.db"));
    }
    v
}

pub fn find_db() -> Option<PathBuf> {
    default_db_paths().into_iter().find(|p| p.exists())
}

type Row = HashMap<String, String>;

fn rows(conn: &Connection, sql: &str) -> Result<Vec<Row>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    let out = stmt
        .query_map([], |r| {
            let mut m = HashMap::new();
            for (i, n) in names.iter().enumerate() {
                let v: SqlValue = r.get(i)?;
                let s = match v {
                    SqlValue::Null => continue,
                    SqlValue::Integer(i) => i.to_string(),
                    SqlValue::Real(f) => f.to_string(),
                    SqlValue::Text(t) => t,
                    SqlValue::Blob(_) => continue,
                };
                if !s.is_empty() {
                    m.insert(n.clone(), s);
                }
            }
            Ok(m)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(out)
}

fn json_field(r: &Row, col: &str, key: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(r.get(col)?).ok()?;
    match v.get(key)? {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Null => None,
        other if !other.is_string() => Some(other.to_string()),
        _ => None,
    }
}

fn get<'a>(r: &'a Row, k: &str) -> Option<&'a str> {
    r.get(k).map(String::as_str)
}

fn stream_query(r: &Row, q: &mut form_urlencoded::Serializer<String>) {
    let net = get(r, "Network").unwrap_or("tcp");
    q.append_pair("type", if net == "raw" { "tcp" } else { net });
    q.append_pair("security", get(r, "StreamSecurity").unwrap_or("none"));
    for (col, key) in [("Sni", "sni"), ("Fingerprint", "fp"), ("Alpn", "alpn"), ("PublicKey", "pbk"), ("ShortId", "sid"), ("SpiderX", "spx"), ("Mldsa65Verify", "pqv")] {
        if let Some(v) = get(r, col) {
            q.append_pair(key, v);
        }
    }
    if get(r, "AllowInsecure") == Some("true") {
        q.append_pair("allowInsecure", "1");
    }
    let host = json_field(r, "TransportExtra", "Host").or_else(|| r.get("RequestHost").cloned());
    let path = json_field(r, "TransportExtra", "Path").or_else(|| r.get("Path").cloned());
    if let Some(h) = host {
        q.append_pair("host", &h);
    }
    if let Some(p) = path {
        if net == "grpc" {
            q.append_pair("serviceName", &p);
        } else {
            q.append_pair("path", &p);
        }
    }
    let header = json_field(r, "TransportExtra", "RawHeaderType").or_else(|| r.get("HeaderType").cloned());
    match net {
        "xhttp" => {
            if let Some(m) = json_field(r, "TransportExtra", "XhttpMode").or_else(|| r.get("HeaderType").cloned()) {
                q.append_pair("mode", &m);
            }
            if let Some(e) = json_field(r, "TransportExtra", "XhttpExtra").or_else(|| r.get("Extra").cloned().filter(|e| e.starts_with('{') && e.len() > 2)) {
                q.append_pair("extra", &e);
            }
        }
        "grpc" => {
            if let Some(m) = header.filter(|h| h == "multi") {
                q.append_pair("mode", &m);
            }
        }
        _ => {
            if let Some(h) = header.filter(|h| h != "none") {
                q.append_pair("headerType", &h);
            }
        }
    }
}

fn host_part(addr: &str) -> String {
    if addr.contains(':') { format!("[{addr}]") } else { addr.to_string() }
}

fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn to_link(r: &Row) -> std::result::Result<String, String> {
    let kind = get(r, "ConfigType").unwrap_or("0");
    let addr = get(r, "Address").ok_or("no address")?;
    let port = get(r, "Port").ok_or("no port")?;
    let name = get(r, "Remarks").unwrap_or(addr);
    let user = get(r, "Password").or_else(|| get(r, "Id")).unwrap_or_default();
    let mut q = form_urlencoded::Serializer::new(String::new());
    let link = match kind {
        "5" => {
            q.append_pair("encryption", &json_field(r, "ProtoExtra", "VlessEncryption").or_else(|| r.get("Security").cloned()).unwrap_or_else(|| "none".into()));
            if let Some(f) = json_field(r, "ProtoExtra", "Flow").or_else(|| r.get("Flow").cloned()) {
                q.append_pair("flow", &f);
            }
            stream_query(r, &mut q);
            format!("vless://{}@{}:{port}?{}#{}", enc(user), host_part(addr), q.finish(), enc(name))
        }
        "6" => {
            stream_query(r, &mut q);
            format!("trojan://{}@{}:{port}?{}#{}", enc(user), host_part(addr), q.finish(), enc(name))
        }
        "3" => {
            let method = get(r, "Security").ok_or("no cipher")?;
            let ui = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{method}:{user}"));
            format!("ss://{ui}@{}:{port}#{}", host_part(addr), enc(name))
        }
        "1" => {
            let net = get(r, "Network").unwrap_or("tcp");
            let v = serde_json::json!({
                "v": "2", "ps": name, "add": addr, "port": port, "id": user, "aid": get(r, "AlterId").unwrap_or("0"),
                "scy": get(r, "Security").unwrap_or("auto"), "net": if net == "raw" { "tcp" } else { net },
                "type": get(r, "HeaderType").unwrap_or("none"), "host": json_field(r, "TransportExtra", "Host").or_else(|| r.get("RequestHost").cloned()).unwrap_or_default(),
                "path": json_field(r, "TransportExtra", "Path").or_else(|| r.get("Path").cloned()).unwrap_or_default(),
                "tls": get(r, "StreamSecurity").unwrap_or(""), "sni": get(r, "Sni").unwrap_or(""), "fp": get(r, "Fingerprint").unwrap_or(""),
            });
            format!("vmess://{}", base64::engine::general_purpose::STANDARD.encode(v.to_string()))
        }
        "7" => format!("hysteria2://{}@{}:{port}?sni={}#{}", enc(user), host_part(addr), enc(get(r, "Sni").unwrap_or("")), enc(name)),
        other => return Err(format!("v2rayN profile type {other} is not supported yet")),
    };
    Ok(link)
}

pub fn import(db: &Path) -> Result<ImportReport> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).with_context(|| format!("opening {}", db.display()))?;
    let subs: HashMap<String, String> =
        rows(&conn, "select * from SubItem").unwrap_or_default().into_iter().filter_map(|r| Some((r.get("Id")?.clone(), r.get("Remarks").cloned().unwrap_or_else(|| "Subscription".into())))).collect();
    let entries = rows(&conn, "select * from ProfileItem")?.iter().map(|r| Entry::new(to_link(r), r.get("Subid").and_then(|s| subs.get(s)).cloned().unwrap_or_else(|| "From v2rayN".into()))).collect();
    let mut report = report_from(entries, "v2rayN");
    report.subscriptions = rows(&conn, "select * from SubItem")
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.get("Enabled").is_none_or(|e| e != "0"))
        .filter_map(|r| {
            let url = r.get("Url")?.trim().to_string();
            url.starts_with("http").then(|| (r.get("Remarks").cloned().unwrap_or_else(|| "Subscription".into()), url))
        })
        .collect();
    Ok(report)
}
