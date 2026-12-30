// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! A diagnostics report that is safe to share: versions, mode, the shape of each server, other VPNs
//! seen, and recent logs, with addresses, IDs, server names and hostnames removed.

use std::io::Write;
use std::path::{Path, PathBuf};

use vpn_core::model::Profile;

pub fn scrub_tokens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_inclusive(|c: char| c.is_whitespace() || "()[]{}\"',;=<>".contains(c)) {
        let (core, tail) = match word.char_indices().last() {
            Some((i, c)) if c.is_whitespace() || "()[]{}\"',;=<>".contains(c) => (&word[..i], &word[i..]),
            _ => (word, ""),
        };
        out.push_str(&scrub_word(core));
        out.push_str(tail);
    }
    out
}

fn scrub_word(w: &str) -> String {
    let bare = w.trim_matches(|c: char| c == '.' || c == ':');
    let (host, port) = match bare.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !h.contains("::") => (h, Some(p)),
        _ => (bare, None),
    };
    let host = host.trim_start_matches("tcp:").trim_start_matches("udp:").trim_start_matches("//");
    let is_v4 = host.split('.').count() == 4 && host.split('.').all(|o| !o.is_empty() && o.len() <= 3 && o.chars().all(|c| c.is_ascii_digit()));
    let is_v6 = host.matches(':').count() >= 2 && host.trim_matches(['[', ']']).chars().all(|c| c.is_ascii_hexdigit() || c == ':');
    let is_uuid = host.len() == 36 && host.chars().filter(|&c| c == '-').count() == 4 && host.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if is_v4 || is_v6 {
        return match port {
            Some(p) => w.replace(bare, &format!("<ip>:{p}")),
            None => w.replace(bare, "<ip>"),
        };
    }
    if is_uuid {
        return w.replace(bare, "<id>");
    }
    w.to_string()
}

fn secrets_of(p: &Profile) -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) if s.len() >= 4 => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            serde_json::Value::Object(o) => o.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(v) = serde_json::to_value(p) {
        walk(&v, &mut out);
    }
    // Protocol and transport words are not secrets and appear in normal log text.
    let common = [
        "none",
        "auto",
        "chrome",
        "firefox",
        "safari",
        "random",
        "packet-up",
        "stream-up",
        "stream-one",
        "xtls-rprx-vision",
        "aes-128-gcm",
        "aes-256-gcm",
        "chacha20-poly1305",
        "2022-blake3-aes-128-gcm",
        "2022-blake3-aes-256-gcm",
    ];
    out.retain(|s| !common.contains(&s.to_ascii_lowercase().as_str()));
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out.dedup();
    out
}

/// Server names become "server N" so a reader can still follow which one a line is about.
pub fn scrub_line(line: &str, profiles: &[Profile]) -> String {
    let mut s = line.to_string();
    for (i, p) in profiles.iter().enumerate() {
        if p.name.len() >= 2 {
            s = s.replace(&p.name, &format!("server {}", i + 1));
        }
        for secret in secrets_of(p) {
            s = s.replace(&secret, "<redacted>");
        }
    }
    scrub_tokens(&s)
}

pub fn system_version() -> String {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;
        if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
            let name: String = k.get_value("ProductName").unwrap_or_default();
            let display: String = k.get_value("DisplayVersion").unwrap_or_default();
            let build: String = k.get_value("CurrentBuild").unwrap_or_default();
            return format!("{name} {display} (build {build})").trim().to_string();
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
        let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim_matches('"').to_string());
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        return format!("{} (kernel {}, desktop {desktop})", get("PRETTY_NAME").unwrap_or_default(), kernel.trim());
    }
    #[cfg(target_os = "macos")]
    if let Some(v) = vpn_core::unixnet::output("/usr/bin/sw_vers", &["-productVersion"]) {
        return format!("{} ({})", v.trim(), std::env::consts::ARCH);
    }
    #[allow(unreachable_code)]
    std::env::consts::OS.to_string()
}

pub fn downloads_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    return vpn_core::android::exports();
    #[cfg(target_os = "linux")]
    if let Some(d) = vpn_core::unixnet::output("xdg-user-dir", &["DOWNLOAD"]).map(|d| PathBuf::from(d.trim())).filter(|d| d.is_absolute() && d.is_dir()) {
        return d;
    }
    #[cfg(not(target_os = "android"))]
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| PathBuf::from(h).join("Downloads")).filter(|p| p.exists()).unwrap_or_else(std::env::temp_dir)
}

/// Appends log lines to `vpnd.log` in the data folder, rotating at about 1 MB and keeping one old file.
pub struct LogFile {
    path: PathBuf,
    file: std::sync::Mutex<Option<std::fs::File>>,
}

const ROTATE_AT: u64 = 1024 * 1024;

impl LogFile {
    pub fn open(dir: &Path) -> Self {
        let dir = dir.join("logs");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("vpnd.log");
        let me = Self { path, file: std::sync::Mutex::new(None) };
        me.reopen();
        me
    }

    fn reopen(&self) {
        if std::fs::metadata(&self.path).map(|m| m.len() > ROTATE_AT).unwrap_or(false) {
            let _ = std::fs::rename(&self.path, self.path.with_extension("1.log"));
        }
        let f = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).ok();
        if let Ok(mut g) = self.file.lock() {
            *g = f;
        }
    }

    pub fn write(&self, at_ms: u64, level: &str, source: &str, line: &str) {
        let rotate = {
            let Ok(mut g) = self.file.lock() else { return };
            let Some(f) = g.as_mut() else { return };
            let _ = writeln!(f, "{at_ms} {level} {source} {line}");
            f.metadata().map(|m| m.len() > ROTATE_AT).unwrap_or(false)
        };
        if rotate {
            self.reopen();
        }
    }

    pub fn tail(&self, n: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for p in [self.path.with_extension("1.log"), self.path.clone()] {
            if let Ok(text) = std::fs::read_to_string(p) {
                lines.extend(text.lines().map(String::from));
            }
        }
        let skip = lines.len().saturating_sub(n);
        lines.split_off(skip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_ids_are_removed_but_ports_and_words_stay() {
        let line = "failed to dial 203.0.113.9:443 via tcp:203.0.113.9:8443 for 1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10 and [2001:db8::1]:443 (timeout)";
        let out = scrub_tokens(line);
        assert!(!out.contains("203.0.113.9") && !out.contains("1f9d2b38") && !out.contains("2001:db8"), "{out}");
        assert!(out.contains("<ip>:443") && out.contains("<id>") && out.contains("failed to dial") && out.contains("(timeout)"), "{out}");
    }

    #[test]
    fn server_names_hosts_and_sni_are_removed() {
        let p = vpn_core::parse::parse_link(
            "vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@edge.example.net:443?security=tls&type=ws&host=cdn.example.org&path=%2Fsecret-path&sni=cdn.example.org#My%20Home%20Server",
        )
        .unwrap();
        let out = scrub_line("My Home Server: dial edge.example.net via cdn.example.org/secret-path failed", &[p]);
        assert_eq!(out, "server 1: dial <redacted> via <redacted><redacted> failed");
    }
}
