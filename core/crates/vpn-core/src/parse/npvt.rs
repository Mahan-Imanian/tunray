//! NPV Tunnel files (.npvt), only where they are plain data. A locked file is encrypted by its author's choice;
//! TunRay doesn't decrypt it and says so instead. Readable files are searched for share links TunRay supports,
//! as text, as JSON values, or as base64 of either; everything else is listed as skipped.

use super::{ImportReport, Skipped, decode_b64, import_text, parse_link};

pub const LOCKED: &str = "This NPV Tunnel file is locked or in a format TunRay can't read. Copy the share link from NPV Tunnel and paste it here instead.";

/// Keys whose values describe connection types TunRay has no engine for.
const UNSUPPORTED_KEYS: &[(&str, &str)] = &[("ssh", "SSH"), ("dnstt", "DNSTT"), ("slowdns", "SlowDNS"), ("psiphon", "Psiphon"), ("udpgw", "UDPGW")];

fn links_in_json(v: &serde_json::Value, out: &mut Vec<String>, kinds: &mut Vec<&'static str>, depth: usize) {
    if depth > 16 {
        return;
    }
    match v {
        serde_json::Value::String(s) => {
            let s = s.trim();
            if s.contains("://") {
                out.extend(s.lines().map(str::trim).filter(|l| l.contains("://")).map(String::from));
            } else if s.len() >= 16
                && let Some(text) = decode_b64(s).and_then(|b| String::from_utf8(b).ok())
                && text.contains("://")
            {
                out.extend(text.lines().map(str::trim).filter(|l| l.contains("://")).map(String::from));
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| links_in_json(x, out, kinds, depth + 1)),
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                let lower = k.to_ascii_lowercase();
                for (key, name) in UNSUPPORTED_KEYS {
                    if lower.contains(key) && !x.is_null() && x != &serde_json::Value::Bool(false) && !kinds.contains(name) {
                        kinds.push(name);
                    }
                }
                links_in_json(x, out, kinds, depth + 1);
            }
        }
        _ => {}
    }
}

fn from_text(text: &str) -> Option<ImportReport> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if t.starts_with('{') || t.starts_with('[') {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        let (mut links, mut kinds) = (Vec::new(), Vec::new());
        links_in_json(&v, &mut links, &mut kinds, 0);
        let mut report = ImportReport::default();
        let mut seen = std::collections::HashSet::new();
        for (i, l) in links.iter().enumerate() {
            match parse_link(l) {
                Ok(p) if seen.insert(p.id.clone()) => report.profiles.push(p),
                Ok(_) => report.duplicates += 1,
                Err(e) => report.skipped.push(Skipped { line: i + 1, scheme: super::scheme_of(l), reason: e.to_string() }),
            }
        }
        report.notes.extend(kinds.iter().map(|k| format!("{k}: TunRay can't connect this kind of server")));
        return (!report.profiles.is_empty() || !report.skipped.is_empty() || !report.notes.is_empty()).then_some(report);
    }
    if t.lines().any(|l| l.contains("://")) {
        let r = import_text(t);
        return (!r.profiles.is_empty()).then_some(r);
    }
    None
}

pub fn import_npvt(bytes: &[u8]) -> ImportReport {
    let found = std::str::from_utf8(bytes).ok().and_then(|text| from_text(text).or_else(|| decode_b64(text.trim()).and_then(|b| String::from_utf8(b).ok()).and_then(|inner| from_text(&inner))));
    match found {
        Some(mut r) if !r.profiles.is_empty() => {
            if r.notes.is_empty() && !r.skipped.is_empty() {
                r.notes.push(format!("{} entries in the NPV Tunnel file were skipped", r.skipped.len()));
            }
            r
        }
        Some(r) => {
            // Readable, but nothing TunRay can connect.
            let mut out = ImportReport { notes: r.notes, ..Default::default() };
            out.skipped.push(Skipped { line: 1, scheme: "npvt".into(), reason: "The NPV Tunnel file has no server TunRay can connect".into() });
            out.skipped.extend(r.skipped);
            out
        }
        None => {
            let mut out = ImportReport::default();
            out.skipped.push(Skipped { line: 1, scheme: "npvt".into(), reason: LOCKED.into() });
            out
        }
    }
}
