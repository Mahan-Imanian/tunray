// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The system proxy on Linux (GNOME and its relatives, and KDE) and macOS, for `sysproxy`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::sysproxy::ProxySettings;
use crate::unixnet::output;

/// One setting as it was: which tool holds it, where, and its value. None when it wasn't set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub store: String,
    pub key: String,
    pub value: Option<String>,
}

fn saved(store: &str, key: &str, value: Option<String>) -> Saved {
    Saved { store: store.into(), key: key.into(), value }
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let out = std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).output().with_context(|| format!("running {program}"))?;
    if !out.status.success() {
        bail!("{program} failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Windows' exception list as plain hosts and networks: `localhost;127.*;<local>` becomes `localhost`, `127.0.0.0/8`.
fn exceptions(bypass: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in bypass.split(';').map(str::trim).filter(|e| !e.is_empty() && *e != "<local>") {
        let e = network(e).unwrap_or_else(|| e.to_string());
        if !out.contains(&e) {
            out.push(e);
        }
    }
    if !out.iter().any(|e| e == "::1") {
        out.push("::1".into());
    }
    out
}

/// `192.168.*` as `192.168.0.0/16`. None for anything that isn't whole numbers followed by a star.
fn network(pattern: &str) -> Option<String> {
    // 172.2* is Windows' way to write 172.20 to 172.29, which lie inside 172.16.0.0/12.
    if pattern.starts_with("172.") && pattern.ends_with('*') {
        return Some("172.16.0.0/12".into());
    }
    let parts: Vec<&str> = pattern.strip_suffix(".*")?.split('.').collect();
    if parts.len() > 3 || !parts.iter().all(|p| p.parse::<u8>().is_ok()) {
        return None;
    }
    let mut octets = parts.clone();
    octets.resize(4, "0");
    Some(format!("{}/{}", octets.join("."), parts.len() * 8))
}

/// `key` in `[section]` of a KDE settings file. None when it's missing or empty.
#[cfg(any(target_os = "linux", test))]
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let lines = text.lines().skip_while(|l| l.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')) != Some(section)).skip(1);
    let (_, v) = lines.take_while(|l| !l.starts_with('[')).filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key)?;
    Some(v.trim().to_string()).filter(|v| !v.is_empty())
}

#[cfg(target_os = "linux")]
mod desktop {
    use super::*;

    const GNOME: &str = "gnome";
    const KDE: &str = "kde";
    const GNOME_KEYS: &[&str] = &[
        "org.gnome.system.proxy mode",
        "org.gnome.system.proxy ignore-hosts",
        "org.gnome.system.proxy.http host",
        "org.gnome.system.proxy.http port",
        "org.gnome.system.proxy.https host",
        "org.gnome.system.proxy.https port",
        "org.gnome.system.proxy.socks host",
        "org.gnome.system.proxy.ftp host",
    ];
    const KDE_KEYS: &[&str] = &["ProxyType", "httpProxy", "httpsProxy", "ftpProxy", "socksProxy", "NoProxyFor"];

    fn gsettings_get(key: &str) -> Option<String> {
        let (schema, name) = key.split_once(' ')?;
        output("gsettings", &["get", schema, name]).map(|v| v.trim().to_string())
    }

    fn gsettings_set(key: &str, value: &str) -> Result<()> {
        let (schema, name) = key.split_once(' ').context("not a settings key")?;
        run("gsettings", &["set", schema, name, value])
    }

    fn is_kde() -> bool {
        std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("KDE")))
    }

    /// Plasma 6's tool, or Plasma 5's.
    fn kde_writer() -> Option<&'static str> {
        ["kwriteconfig6", "kwriteconfig5"].into_iter().find(|t| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(t).exists())))
    }

    fn config_dir() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
    }

    /// Read from the file: this runs every few seconds, and KDE's own tool takes a moment to start.
    fn kde_get(key: &str) -> Option<String> {
        ini_value(&std::fs::read_to_string(config_dir()?.join("kioslaverc")).ok()?, "Proxy Settings", key)
    }

    fn kde_set(key: &str, value: Option<&str>) -> Result<()> {
        let tool = kde_writer().context("KDE's settings tool (kwriteconfig) is missing")?;
        let mut args = vec!["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key];
        args.push(value.unwrap_or("--delete"));
        run(tool, &args)
    }

    fn kde_notify() {
        let _ = run("dbus-send", &["--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]);
    }

    pub fn snapshot() -> Result<Vec<Saved>> {
        let mut out = Vec::new();
        if gsettings_get(GNOME_KEYS[0]).is_some() {
            out.extend(GNOME_KEYS.iter().map(|k| saved(GNOME, k, gsettings_get(k))));
        }
        if is_kde() && kde_writer().is_some() {
            out.extend(KDE_KEYS.iter().map(|k| saved(KDE, k, kde_get(k))));
        }
        if out.is_empty() {
            bail!("This desktop has no proxy setting TunRay can change. Use App ports or VPN mode, or set the proxy in your apps");
        }
        Ok(out)
    }

    pub fn set(before: &[Saved], port: u16, bypass: &str) -> Result<()> {
        let hosts = exceptions(bypass);
        let has = |store: &str| before.iter().any(|s| s.store == store);
        if has(GNOME) {
            let list = format!("[{}]", hosts.iter().map(|h| format!("'{}'", h.replace('\'', ""))).collect::<Vec<_>>().join(", "));
            gsettings_set("org.gnome.system.proxy ignore-hosts", &list)?;
            for p in ["http", "https"] {
                gsettings_set(&format!("org.gnome.system.proxy.{p} host"), "'127.0.0.1'")?;
                gsettings_set(&format!("org.gnome.system.proxy.{p} port"), &port.to_string())?;
            }
            for p in ["socks", "ftp"] {
                gsettings_set(&format!("org.gnome.system.proxy.{p} host"), "''")?;
            }
            // Last, so apps never see the new mode with the old address.
            gsettings_set("org.gnome.system.proxy mode", "'manual'")?;
        }
        if has(KDE) {
            let url = format!("http://127.0.0.1 {port}");
            for k in ["httpProxy", "httpsProxy"] {
                kde_set(k, Some(&url))?;
            }
            for k in ["ftpProxy", "socksProxy"] {
                kde_set(k, None)?;
            }
            kde_set("NoProxyFor", Some(&hosts.join(",")))?;
            kde_set("ProxyType", Some("1"))?;
            kde_notify();
        }
        Ok(())
    }

    pub fn put_back(before: &[Saved]) -> Result<()> {
        let mut failed = None;
        for s in before {
            let r = match (s.store.as_str(), &s.value) {
                (GNOME, Some(v)) => gsettings_set(&s.key, v),
                (KDE, v) => kde_set(&s.key, v.as_deref()),
                _ => Ok(()),
            };
            if let Err(e) = r {
                failed.get_or_insert(e);
            }
        }
        if before.iter().any(|s| s.store == KDE) {
            kde_notify();
        }
        failed.map_or(Ok(()), Err)
    }

    /// The proxy apps use now, for spotting one another app has set.
    pub fn current() -> Result<ProxySettings> {
        let text = |k: &str| gsettings_get(k).map(|v| v.trim_matches('\'').to_string()).filter(|v| !v.is_empty());
        let mut s = ProxySettings { enable: 0, server: None, bypass: None, auto_config_url: None };
        if text("org.gnome.system.proxy mode").as_deref() == Some("manual") {
            let at = |p: &str| Some(format!("{}:{}", text(&format!("org.gnome.system.proxy.{p} host"))?, text(&format!("org.gnome.system.proxy.{p} port"))?));
            s.server = at("http").or_else(|| at("socks"));
        }
        if s.server.is_none() && is_kde() && kde_get("ProxyType").as_deref() == Some("1") {
            s.server = kde_get("httpProxy").or_else(|| kde_get("socksProxy")).map(|v| v.trim_start_matches("http://").replace(' ', ":"));
        }
        s.enable = u32::from(s.server.is_some());
        Ok(s)
    }

    /// An autostart entry that runs `command` at the next sign-in.
    pub fn sign_in_entry() -> Option<PathBuf> {
        Some(config_dir()?.join("autostart/tunray-restore-proxy.desktop"))
    }

    pub fn sign_in_text(program: &Path, arg: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName=TunRay proxy restore\nExec=\"{}\" {arg}\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n", program.display())
    }
}

#[cfg(target_os = "macos")]
mod desktop {
    use super::*;

    const TOOL: &str = "/usr/sbin/networksetup";
    const KINDS: &[(&str, &str, &str)] =
        &[("web", "-getwebproxy", "-setwebproxy"), ("secureweb", "-getsecurewebproxy", "-setsecurewebproxy"), ("socksfirewall", "-getsocksfirewallproxy", "-setsocksfirewallproxy")];

    /// Every network service that is on, such as "Wi-Fi".
    fn services() -> Result<Vec<String>> {
        let text = output(TOOL, &["-listallnetworkservices"]).context("macOS didn't list its network services")?;
        Ok(text.lines().skip(1).filter(|l| !l.starts_with('*') && !l.is_empty()).map(str::to_string).collect())
    }

    /// `Enabled`, `Server` and `Port` as `1 127.0.0.1 8080`.
    fn read(service: &str, get: &str) -> Option<String> {
        super::networksetup_proxy(&output(TOOL, &[get, service])?)
    }

    pub fn snapshot() -> Result<Vec<Saved>> {
        let mut out = Vec::new();
        for s in services()? {
            for (kind, get, _) in KINDS {
                out.push(saved(kind, &s, read(&s, get)));
            }
            let bypass = output(TOOL, &["-getproxybypassdomains", &s]).filter(|t| !t.contains("There aren't any"));
            out.push(saved("bypass", &s, bypass.map(|t| t.trim().to_string())));
        }
        if out.is_empty() {
            bail!("macOS has no active network service to set a proxy on");
        }
        Ok(out)
    }

    pub fn set(before: &[Saved], port: u16, bypass: &str) -> Result<()> {
        let hosts = exceptions(bypass);
        for s in before.iter().filter(|s| s.store == "bypass") {
            let mut args = vec!["-setproxybypassdomains", s.key.as_str()];
            args.extend(hosts.iter().map(String::as_str));
            run(TOOL, &args)?;
            for set in ["-setwebproxy", "-setsecurewebproxy"] {
                run(TOOL, &[set, &s.key, "127.0.0.1", &port.to_string()])?;
            }
            run(TOOL, &["-setsocksfirewallproxystate", &s.key, "off"])?;
        }
        Ok(())
    }

    pub fn put_back(before: &[Saved]) -> Result<()> {
        let mut failed = None;
        for s in before {
            let r = if s.store == "bypass" {
                let mut args = vec!["-setproxybypassdomains", s.key.as_str()];
                match &s.value {
                    Some(v) => args.extend(v.lines()),
                    None => args.push("Empty"),
                }
                run(TOOL, &args)
            } else if let Some((_, _, set)) = KINDS.iter().find(|(k, ..)| *k == s.store) {
                let v = s.value.clone().unwrap_or_default();
                let f: Vec<&str> = v.split(' ').collect();
                let on = f.first() == Some(&"1");
                let address = match f.as_slice() {
                    [_, host, port] if !host.is_empty() => run(TOOL, &[set, &s.key, host, port]),
                    _ => Ok(()),
                };
                address.and_then(|()| run(TOOL, &[&format!("{set}state"), &s.key, if on { "on" } else { "off" }]))
            } else {
                Ok(())
            };
            // A service that went away, such as an unplugged dock, has nothing to put back.
            if let Err(e) = r
                && services().is_ok_and(|l| l.contains(&s.key))
            {
                failed.get_or_insert(e);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    pub fn current() -> Result<ProxySettings> {
        let text = output("/usr/sbin/scutil", &["--proxy"]).unwrap_or_default();
        let get = |k: &str| text.lines().filter_map(|l| l.split_once(" : ")).find(|(n, _)| n.trim() == k).map(|(_, v)| v.trim().to_string());
        let at = |p: &str| (get(&format!("{p}Enable")).as_deref() == Some("1")).then(|| Some(format!("{}:{}", get(&format!("{p}Proxy"))?, get(&format!("{p}Port"))?))).flatten();
        let server = at("HTTP").or_else(|| at("SOCKS"));
        Ok(ProxySettings { enable: u32::from(server.is_some()), server, bypass: None, auto_config_url: None })
    }

    /// A launch agent that runs `command` at the next sign-in.
    pub fn sign_in_entry() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/LaunchAgents/app.tunray.restore-proxy.plist"))
    }

    pub fn sign_in_text(program: &Path, arg: &str) -> String {
        let program = program.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>app.tunray.restore-proxy</string><key>ProgramArguments</key><array><string>{program}</string><string>{arg}</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
        )
    }
}

/// `networksetup -getwebproxy`'s answer as `1 127.0.0.1 8080`: on or off, address, port.
#[cfg(any(target_os = "macos", test))]
fn networksetup_proxy(text: &str) -> Option<String> {
    let get = |k: &str| text.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| *n == k).map(|(_, v)| v.trim().to_string());
    Some(format!("{} {} {}", u8::from(get("Enabled")? == "Yes"), get("Server").unwrap_or_default(), get("Port").unwrap_or_default()))
}

pub use desktop::{current, put_back, set, sign_in_entry, sign_in_text, snapshot};

/// Held while the journal and the settings change, across processes. Waits up to 5 s, then goes ahead.
pub struct Lock(#[allow(dead_code)] Option<std::fs::File>);

impl Lock {
    pub fn take(journal: &Path) -> Self {
        use std::os::fd::AsRawFd;
        if let Some(d) = journal.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(journal.with_extension("lock")) else { return Self(None) };
        for _ in 0..100 {
            // SAFETY: an open file's descriptor. The lock goes when the file closes.
            if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                return Self(Some(f));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Self(Some(f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_exceptions_become_networks() {
        let e = exceptions(crate::sysproxy::BYPASS);
        assert_eq!(e, ["localhost", "127.0.0.0/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "::1"]);
        assert_eq!(exceptions("*.bank.ir;intranet"), ["*.bank.ir", "intranet", "::1"]);
    }

    #[test]
    fn kde_settings_are_read() {
        let text = "[$Version]\nhttpProxy=no\n\n[Proxy Settings]\nProxyType=1\nhttpProxy=http://127.0.0.1 10809\nftpProxy=\n\n[Other]\nsocksProxy=no\n";
        let get = |k| ini_value(text, "Proxy Settings", k);
        assert_eq!(get("ProxyType"), Some("1".into()));
        assert_eq!(get("httpProxy"), Some("http://127.0.0.1 10809".into()));
        assert_eq!(get("ftpProxy"), None);
        assert_eq!(get("socksProxy"), None);
        assert_eq!(ini_value("", "Proxy Settings", "ProxyType"), None);
    }

    #[test]
    fn macos_proxy_answers_are_read() {
        assert_eq!(networksetup_proxy("Enabled: Yes\nServer: 127.0.0.1\nPort: 8080\nAuthenticated Proxy Enabled: 0\n"), Some("1 127.0.0.1 8080".into()));
        assert_eq!(networksetup_proxy("Enabled: No\nServer: \nPort: 0\n"), Some("0  0".into()));
    }
}
