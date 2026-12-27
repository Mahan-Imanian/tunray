// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Routes, resolvers and the leak guard on Linux and macOS, for a running session.

use std::net::{IpAddr, Ipv4Addr};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use vpn_core::netenv::is_own;

fn run(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).output().with_context(|| format!("running {program}"))?;
    if !out.status.success() {
        bail!("{program} {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The word after `key` in a tool's answer.
fn after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.split_whitespace().skip_while(|w| *w != key).nth(1)
}

/// Adds a route to one address through the way out it has now. False when there was one already.
#[cfg(target_os = "linux")]
pub fn add_host_route(ip: IpAddr) -> Result<bool> {
    let (family, dest) = if ip.is_ipv4() { ("-4", format!("{ip}/32")) } else { ("-6", format!("{ip}/128")) };
    let now = run("ip", &[family, "route", "get", &ip.to_string()])?;
    let dev = after(&now, "dev").with_context(|| format!("no route to the server {ip}"))?;
    if is_own(dev) {
        bail!("the server {ip} is already reached through TunRay's own adapter");
    }
    let mut args = vec![family, "route", "add", &dest];
    if let Some(via) = after(&now, "via") {
        args.extend(["via", via]);
    }
    args.extend(["dev", dev]);
    match run("ip", &args) {
        Ok(_) => Ok(true),
        Err(e) if format!("{e}").contains("File exists") => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(target_os = "linux")]
pub fn remove_host_route(ip: IpAddr) {
    let (family, dest) = if ip.is_ipv4() { ("-4", format!("{ip}/32")) } else { ("-6", format!("{ip}/128")) };
    let _ = run("ip", &[family, "route", "del", &dest]);
}

#[cfg(target_os = "macos")]
const ROUTE: &str = "/sbin/route";

#[cfg(target_os = "macos")]
pub fn add_host_route(ip: IpAddr) -> Result<bool> {
    let family = if ip.is_ipv4() { "-inet" } else { "-inet6" };
    let now = run(ROUTE, &["-n", "get", family, &ip.to_string()])?;
    let dev = after(&now, "interface:").with_context(|| format!("no route to the server {ip}"))?;
    if is_own(dev) {
        bail!("the server {ip} is already reached through TunRay's own adapter");
    }
    let to = ip.to_string();
    let mut args = vec!["-n", "add", family, "-host", &to];
    match after(&now, "gateway:") {
        Some(gateway) => args.push(gateway),
        None => args.extend(["-interface", dev]),
    }
    match run(ROUTE, &args) {
        // route says it exists on stderr and still ends with 0 on some versions.
        Ok(text) if text.contains("File exists") => Ok(false),
        Ok(_) => Ok(true),
        Err(e) if format!("{e}").contains("File exists") => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(target_os = "macos")]
pub fn remove_host_route(ip: IpAddr) {
    let _ = run(ROUTE, &["-n", "delete", if ip.is_ipv4() { "-inet" } else { "-inet6" }, "-host", &ip.to_string()]);
}

/// A default route that only sockets bound to this adapter use. It goes with the adapter.
#[cfg(target_os = "macos")]
pub fn add_own_default(adapter: &str) -> Result<()> {
    run(ROUTE, &["-n", "add", "-inet", "default", "-interface", adapter, "-ifscope", adapter]).map(|_| ())
}

/// Whether systemd-resolved answers this system's lookups, so it can be pointed at the tunnel.
#[cfg(target_os = "linux")]
pub fn has_resolver() -> bool {
    std::fs::read_to_string("/etc/resolv.conf").is_ok_and(|t| t.lines().any(|l| l.split_whitespace().take(2).eq(["nameserver", "127.0.0.53"]))) && run("resolvectl", &["status"]).is_ok()
}

#[cfg(target_os = "macos")]
pub fn has_resolver() -> bool {
    false
}

/// Sends every lookup to `servers` through this adapter. The adapter takes the setting with it when it goes.
#[cfg(target_os = "linux")]
pub fn set_dns(adapter: &str, servers: &[String]) -> Result<()> {
    let mut args = vec!["dns", adapter];
    args.extend(servers.iter().map(String::as_str));
    run("resolvectl", &args)?;
    run("resolvectl", &["domain", adapter, "~."])?;
    run("resolvectl", &["default-route", adapter, "true"])?;
    Ok(())
}

/// The adapter is usually gone by now, and its setting with it.
#[cfg(target_os = "linux")]
pub fn unset_dns(adapter: &str) {
    let _ = run("resolvectl", &["revert", adapter]);
}

#[cfg(target_os = "macos")]
const DNS_KEY: &str = "State:/Network/Service/TunRay/DNS";

/// A resolver of TunRay's own for every name, in macOS' live settings only, so a restart can't leave it behind.
#[cfg(target_os = "macos")]
pub fn set_dns(_adapter: &str, servers: &[String]) -> Result<()> {
    scutil(&format!("d.init\nd.add ServerAddresses * {}\nd.add SupplementalMatchDomains * \"\"\nd.add SearchOrder 1\nset {DNS_KEY}\n", servers.join(" ")))
}

#[cfg(target_os = "macos")]
pub fn unset_dns(_adapter: &str) {
    let _ = scutil(&format!("remove {DNS_KEY}\n"));
}

#[cfg(target_os = "macos")]
fn scutil(script: &str) -> Result<()> {
    use std::io::Write;
    let mut c = Command::new("/usr/sbin/scutil").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().context("running scutil")?;
    c.stdin.take().context("no stdin")?.write_all(script.as_bytes())?;
    anyhow::ensure!(c.wait()?.success(), "macOS didn't take the resolver setting");
    Ok(())
}

pub fn flush_dns() {
    #[cfg(target_os = "linux")]
    let _ = run("resolvectl", &["flush-caches"]);
    #[cfg(target_os = "macos")]
    {
        let _ = run("/usr/bin/dscacheutil", &["-flushcache"]);
        let _ = run("/usr/bin/killall", &["-HUP", "mDNSResponder"]);
    }
}

/// The address inside Xray's adapter that answers lookups. On Linux the adapter holds the first address of its subnet
/// and Xray answers on the next, on macOS the other way round.
pub fn tunnel_resolver(subnet: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(subnet) + if cfg!(target_os = "macos") { 1 } else { 2 })
}

/// Holds lookups, and IPv6 when the adapter has none, inside the tunnel while a session is up. Dropping it lets go.
pub struct LeakGuard {
    adapter: &'static str,
}

impl LeakGuard {
    /// Lookups go to `resolver` through `adapter`. What can't be held is logged, and the session goes on.
    pub fn hold(adapter: &'static str, resolver: Ipv4Addr, ipv6: bool) -> Self {
        let pointed = has_resolver()
            && match set_dns(adapter, &[resolver.to_string()]) {
                Ok(()) => true,
                Err(e) => {
                    tracing::warn!("the system's resolver couldn't be pointed at the tunnel: {e:#}");
                    false
                }
            };
        if let Err(e) = (crate::firewall::Guard { dns: true, ipv6, redirect_dns: (!pointed).then_some(resolver) }).apply() {
            tracing::warn!("traffic outside the tunnel couldn't be held back: {e:#}");
        }
        Self { adapter }
    }
}

impl Drop for LeakGuard {
    fn drop(&mut self) {
        unset_dns(self.adapter);
        crate::firewall::Guard::clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_read_by_their_words() {
        let t = "198.51.100.7 via 192.168.1.1 dev eth0 src 192.168.1.20 uid 0\n    cache";
        assert_eq!((after(t, "via"), after(t, "dev"), after(t, "table")), (Some("192.168.1.1"), Some("eth0"), None));
    }

    #[test]
    fn lookups_go_to_the_address_xray_answers_on() {
        let want = if cfg!(target_os = "macos") { 1 } else { 2 };
        assert_eq!(tunnel_resolver(Ipv4Addr::new(172, 19, 0, 0)), Ipv4Addr::new(172, 19, 0, want));
    }
}
