// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OpenFlags};

use crate::apps::{Entry, Group, Spec, name_groups, report_from};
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

/// Current v2rayN keeps protocol and transport details as JSON in ProtoExtra and TransportExtra. Rows from older
/// versions have a column of their own for each, some shared between protocols.
fn spec_of(r: &Row) -> Result<Spec, String> {
    let col = |k: &str| get(r, k).unwrap_or_default().to_string();
    let proto = |k: &str, old: &str| json_field(r, "ProtoExtra", k).unwrap_or_else(|| col(old));
    let transport = |k: &str, old: &str| json_field(r, "TransportExtra", k).unwrap_or_else(|| col(old));
    let mut sp = Spec {
        name: col("Remarks"),
        server: get(r, "Address").ok_or("no address")?.to_string(),
        port: get(r, "Port").and_then(|p| p.parse().ok()).ok_or("no port")?,
        user: get(r, "Password").or_else(|| get(r, "Id")).unwrap_or_default().to_string(),
        security: col("StreamSecurity"),
        sni: col("Sni"),
        fp: col("Fingerprint"),
        alpn: col("Alpn").split(',').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect(),
        insecure: get(r, "AllowInsecure") == Some("true"),
        ..Default::default()
    };
    for (key, from) in [("pcs", "CertSha"), ("vcn", "VerifyPeerCertByName"), ("ech", "EchConfigList"), ("fm", "Finalmask")] {
        sp.extra.push((key.into(), col(from)));
    }
    match get(r, "ConfigType").unwrap_or("0") {
        "1" => {
            sp.kind = "vmess".into();
            sp.method = proto("VmessSecurity", "Security");
            sp.alter_id = proto("AlterId", "AlterId").parse().unwrap_or(0);
        }
        "3" => {
            sp.kind = "ss".into();
            sp.method = proto("SsMethod", "Security");
            return if sp.method.is_empty() { Err("no cipher".into()) } else { Ok(sp) };
        }
        kind @ ("4" | "10") => {
            sp.kind = if kind == "4" { "socks" } else { "http" }.into();
            sp.pass = sp.user;
            sp.user = get(r, "Username").or_else(|| get(r, "Security")).filter(|u| *u != "none").unwrap_or_default().to_string();
            return Ok(sp);
        }
        "5" => {
            sp.kind = "vless".into();
            sp.encryption = proto("VlessEncryption", "Security");
            sp.flow = proto("Flow", "Flow");
        }
        "6" => sp.kind = "trojan".into(),
        "7" => {
            sp.kind = "hysteria2".into();
            sp.obfs_password = proto("SalamanderPass", "Path");
            // v2rayN has no field for the kind of obfuscation. Packet sizes are what makes it gecko.
            for (key, from) in [("minPacketSize", "GeckoMinPacketSize"), ("maxPacketSize", "GeckoMaxPacketSize")] {
                if let Some(v) = json_field(r, "ProtoExtra", from) {
                    sp.obfs = "gecko".into();
                    sp.extra.push((key.into(), v));
                }
            }
            sp.extra.push(("mport".into(), proto("Ports", "Ports").replace(':', "-")));
            sp.extra.push(("hop-interval".into(), json_field(r, "ProtoExtra", "HopInterval").unwrap_or_default()));
            return Ok(sp);
        }
        "9" => {
            sp.kind = "wireguard".into();
            sp.extra = vec![
                ("publickey".into(), proto("WgPublicKey", "PublicKey")),
                ("address".into(), proto("WgInterfaceAddress", "RequestHost")),
                ("reserved".into(), proto("WgReserved", "Path")),
                ("mtu".into(), proto("WgMtu", "ShortId")),
            ];
            return Ok(sp);
        }
        other => return Err(format!("v2rayN profile type {other} is not supported yet")),
    }
    sp.net = col("Network");
    sp.pbk = col("PublicKey");
    sp.sid = col("ShortId");
    sp.spx = col("SpiderX");
    sp.pqv = col("Mldsa65Verify");
    sp.host = transport("Host", "RequestHost");
    match sp.net.as_str() {
        "grpc" => {
            sp.service_name = json_field(r, "TransportExtra", "GrpcServiceName").unwrap_or_else(|| transport("Path", "Path"));
            sp.authority = transport("GrpcAuthority", "RequestHost");
            sp.mode = Some(transport("GrpcMode", "HeaderType")).filter(|m| m == "multi").unwrap_or_default();
            sp.host.clear();
        }
        "kcp" | "mkcp" => {
            sp.seed = transport("KcpSeed", "Path");
            sp.header_type = transport("KcpHeaderType", "HeaderType");
        }
        "xhttp" => {
            sp.path = transport("Path", "Path");
            sp.mode = transport("XhttpMode", "HeaderType");
            sp.xhttp_extra = Some(transport("XhttpExtra", "Extra")).filter(|e| e.starts_with('{') && e.len() > 2).unwrap_or_default();
        }
        _ => {
            sp.path = transport("Path", "Path");
            sp.header_type = transport("RawHeaderType", "HeaderType");
        }
    }
    Ok(sp)
}

pub fn import(db: &Path) -> Result<ImportReport> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).with_context(|| format!("opening {}", db.display()))?;
    let subs = rows(&conn, "select * from SubItem").unwrap_or_default();
    let off: Vec<&str> = subs.iter().filter(|r| get(r, "Enabled") == Some("0")).filter_map(|r| get(r, "Url")).map(str::trim).collect();
    let (names, mut subscriptions) = name_groups(
        subs.iter().filter_map(|r| Some(Group { id: r.get("Id")?.clone(), name: get(r, "Remarks").unwrap_or("Subscription").into(), url: get(r, "Url").unwrap_or_default().into() })).collect(),
    );
    subscriptions.retain(|(_, url)| !off.contains(&url.as_str()));
    let entries =
        rows(&conn, "select * from ProfileItem")?.iter().map(|r| Entry::from_spec(spec_of(r), r.get("Subid").and_then(|s| names.get(s)).cloned().unwrap_or_else(|| "From v2rayN".into()))).collect();
    let mut report = report_from(entries, "v2rayN");
    report.subscriptions = subscriptions;
    Ok(report)
}
