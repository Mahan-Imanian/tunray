// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! OpenVPN client configs (.ovpn). The service runs OpenVPN as SYSTEM, so a config is reduced to an allow-list of
//! client directives: anything that runs commands, reads or writes files, or takes control of OpenVPN is dropped and
//! reported, and file references must be inline. Certificate and key files picked together with the .ovpn file are put
//! inline at import. The service sanitises again before every start.

use std::collections::BTreeMap;
use std::fmt;

use crate::model::{OvpnAuth, Profile, Protocol, Security, Transport};

const MAX_CONFIG: usize = 64 * 1024;
const MAX_LINE: usize = 4096;
/// Largest certificate or key file taken from next to a .ovpn file.
pub const MAX_FILE: usize = 64 * 1024;

/// A file picked together with a .ovpn file. Only files the config names, by bare file name, are read.
#[derive(Debug, Clone, PartialEq)]
pub struct OvpnFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Directives kept as they are (their arguments are still checked for control characters).
const SAFE: &[&str] = &[
    "client",
    "tls-client",
    "pull",
    "nobind",
    "persist-key",
    "persist-tun",
    "resolv-retry",
    "remote-random",
    "remote-random-hostname",
    "cipher",
    "data-ciphers",
    "data-ciphers-fallback",
    "ncp-ciphers",
    "auth",
    "auth-nocache",
    "key-direction",
    "remote-cert-tls",
    "remote-cert-ku",
    "remote-cert-eku",
    "verify-x509-name",
    "ns-cert-type",
    "tls-version-min",
    "tls-version-max",
    "tls-cipher",
    "tls-ciphersuites",
    "tls-groups",
    "tls-cert-profile",
    "peer-fingerprint",
    "comp-lzo",
    "compress",
    "allow-compression",
    "mute",
    "mute-replay-warnings",
    "ping",
    "ping-restart",
    "ping-exit",
    "keepalive",
    "connect-retry",
    "connect-retry-max",
    "connect-timeout",
    "server-poll-timeout",
    "hand-window",
    "tran-window",
    "tls-timeout",
    "reneg-sec",
    "reneg-bytes",
    "reneg-pkts",
    "tun-mtu",
    "tun-mtu-extra",
    "link-mtu",
    "mssfix",
    "fragment",
    "sndbuf",
    "rcvbuf",
    "float",
    "port",
    "rport",
    "explicit-exit-notify",
    "redirect-gateway",
    "redirect-private",
    "route",
    "route-ipv6",
    "route-metric",
    "route-delay",
    "route-method",
    "block-outside-dns",
    "block-ipv6",
    "dhcp-option",
    "pull-filter",
    "ignore-unknown-option",
    "push-peer-info",
    "tun-ipv6",
    "http-proxy-option",
    "inactive",
    "key-method",
    "proto",
    "remote",
    "auth-retry",
];

/// Directives that take a file. Only the inline form (`[inline]` or a `<tag>` block) can work, and only these.
const INLINE_FILES: &[&str] = &["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs", "pkcs12", "crl-verify"];

/// Dropped with "runs commands or writes files" so the import report says why.
const DANGEROUS: &[&str] = &[
    "script-security",
    "up",
    "down",
    "route-up",
    "route-pre-down",
    "ipchange",
    "tls-verify",
    "auth-user-pass-verify",
    "client-connect",
    "client-disconnect",
    "learn-address",
    "plugin",
    "log",
    "log-append",
    "status",
    "writepid",
    "cd",
    "chroot",
    "config",
    "daemon",
    "service",
    "askpass",
    "tmp-dir",
    "syslog",
    "replay-persist",
    "tls-export-cert",
    "machine-readable-output",
    "echo",
    "setenv",
    "setenv-safe",
    "up-delay",
    "down-pre",
    "up-restart",
    "x509-track",
    "tls-export-cert",
];

/// Set by TunRay itself, so a config's own value is dropped.
const OWNED: &[&str] = &["dev", "dev-type", "dev-node", "windows-driver", "verb", "register-dns", "lladdr", "mtu-test", "disable-dco"];

/// Server options that turn up in client configs. Clients don't use them, so they're dropped with that reason.
const SERVER_OPTIONS: &[&str] = &["client-cert-not-required", "verify-client-cert", "username-as-common-name", "ifconfig-pool-persist", "max-clients", "keepalive-server", "topology"];

const SERVER_ONLY: &[&str] = &["server", "server-bridge", "mode", "ifconfig-pool", "client-to-client", "duplicate-cn", "push", "dh"];

#[derive(Debug, Clone, PartialEq)]
pub enum OvpnError {
    TooLarge,
    NoRemote,
    ServerConfig,
    StaticKey,
    Tap,
    FileReference(String),
    /// A file named with a folder, as (directive, path).
    FileOutside(String, String),
    FileTooLarge(String),
    NotKeyFile(String),
    BadValue(String),
    Unclosed(String),
    NotClean,
}

impl fmt::Display for OvpnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OvpnError::TooLarge => write!(f, "The OpenVPN config is too large"),
            OvpnError::NoRemote => write!(f, "The OpenVPN config names no server (no `remote` line)"),
            OvpnError::ServerConfig => write!(f, "This is an OpenVPN server config, not a client config"),
            OvpnError::StaticKey => write!(f, "OpenVPN static-key configs aren't supported"),
            OvpnError::Tap => write!(f, "This is a TAP (bridged) OpenVPN config, and TunRay only works with `dev tun` ones"),
            OvpnError::FileReference(d) => write!(f, "`{d}` points to a separate file. Pick that file together with the .ovpn file, or put its contents inline in the .ovpn file"),
            OvpnError::FileOutside(d, p) => {
                write!(f, "`{d}` points to {p}, which includes a folder. TunRay only reads files picked together with the .ovpn file, so change the line to the file name alone")
            }
            OvpnError::FileTooLarge(p) => write!(f, "{p} is larger than 64 KB, which is too large for a certificate or key"),
            OvpnError::NotKeyFile(p) => write!(f, "{p} isn't a certificate or key file TunRay can read"),
            OvpnError::BadValue(d) => write!(f, "`{d}` has a value TunRay can't use"),
            OvpnError::Unclosed(t) => write!(f, "The <{t}> block is never closed"),
            OvpnError::NotClean => write!(f, "TunRay hasn't checked this config yet. Import the .ovpn file again"),
        }
    }
}

impl std::error::Error for OvpnError {}

#[derive(Debug, Clone, PartialEq)]
pub struct OvpnImport {
    pub profile: Profile,
    /// Directives left out, as "name: reason", for the import report.
    pub dropped: Vec<String>,
}

/// A loose check, so pasted text can be told apart from share links.
pub fn looks_like_ovpn(text: &str) -> bool {
    let mut remote = false;
    let mut client = false;
    for l in text.lines().map(str::trim) {
        let first = l.split_whitespace().next().unwrap_or("").trim_start_matches("--").to_ascii_lowercase();
        remote |= first == "remote";
        client |= matches!(first.as_str(), "client" | "tls-client" | "<ca>" | "dev" | "proto");
    }
    remote && client && !text.contains("://")
}

struct Out {
    lines: Vec<String>,
    dropped: Vec<String>,
    remotes: Vec<(String, Option<u16>, Option<String>)>,
    proto: Option<String>,
    port: Option<u16>,
    needs_auth: bool,
    auth: Option<OvpnAuth>,
    has_client: bool,
}

fn drop_note(out: &mut Out, name: &str, why: &str) {
    let note = format!("{name}: {why}");
    if !out.dropped.contains(&note) {
        out.dropped.push(note);
    }
}

fn clean_arg(s: &str) -> bool {
    !s.chars().any(|c| c.is_control()) && s.len() <= MAX_LINE
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_' | '[' | ']'))
}

/// Quoted arguments are kept whole. OpenVPN's own quoting rules are close enough for the checks here.
fn split_args(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in line.chars() {
        // A comment can follow the options on the same line.
        if quote.is_none() && !started && matches!(c, '#' | ';') {
            break;
        }
        started = quote.is_some() || !c.is_whitespace();
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

fn directive(out: &mut Out, raw: &str, in_connection: bool, files: &[OvpnFile]) -> Result<(), OvpnError> {
    let args = split_args(raw);
    let Some(first) = args.first() else { return Ok(()) };
    let name = first.trim_start_matches("--").to_ascii_lowercase();
    let rest = &args[1..];
    if !rest.iter().all(|a| clean_arg(a)) {
        return Err(OvpnError::BadValue(name));
    }
    let keep = |out: &mut Out| out.lines.push(std::iter::once(name.clone()).chain(rest.iter().map(|a| quote(a))).collect::<Vec<_>>().join(" "));
    match name.as_str() {
        n if SERVER_ONLY.contains(&n) => Err(OvpnError::ServerConfig),
        n if SERVER_OPTIONS.contains(&n) => {
            drop_note(out, n, "a server option; clients don't use it");
            Ok(())
        }
        "secret" => Err(OvpnError::StaticKey),
        "dev" | "dev-type" if rest.first().is_some_and(|d| d.to_ascii_lowercase().starts_with("tap")) => Err(OvpnError::Tap),
        n if OWNED.contains(&n) => {
            drop_note(out, n, "set by TunRay");
            Ok(())
        }
        // Values the server asks the client to send along, named UV_..., and options a newer OpenVPN may know.
        "setenv" | "setenv-safe" if rest.len() == 2 && rest[0].starts_with("UV_") && rest[0].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
            out.lines.push(format!("setenv {} {}", rest[0], quote(&rest[1])));
            Ok(())
        }
        "setenv" if rest.len() > 1 && rest[0] == "opt" => {
            let option = rest[1..].iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
            if directive(out, &option, in_connection, files).is_err() {
                drop_note(out, &rest[1], "an optional setting TunRay can't use");
            }
            Ok(())
        }
        n if DANGEROUS.contains(&n) || n.starts_with("management") => {
            drop_note(out, n, "runs commands or writes files");
            Ok(())
        }
        "auth-user-pass" => {
            // The service supplies its own file at connect time.
            out.needs_auth = true;
            // A sign-in file picked together with the config: the username on its first line, the password on its second.
            let picked = rest.first().and_then(|f| files.iter().find(|p| bare_name(f) && p.name.eq_ignore_ascii_case(f)));
            if let Some(text) = picked.filter(|p| p.bytes.len() <= MAX_LINE).and_then(|p| std::str::from_utf8(&p.bytes).ok())
                && out.auth.is_none()
            {
                out.auth = sign_in(text.trim_start_matches('\u{feff}').lines());
            }
            Ok(())
        }
        "static-challenge" | "auth-token-user" => {
            drop_note(out, &name, "needs an interactive prompt TunRay doesn't offer");
            Ok(())
        }
        n if INLINE_FILES.contains(&n) => match rest.first().map(String::as_str) {
            Some("[inline]") => {
                keep(out);
                Ok(())
            }
            Some(file) => inline_file(out, &name, file, &rest[1..], files),
            None => Err(OvpnError::FileReference(name)),
        },
        "http-proxy" | "socks-proxy" => {
            // A third argument is a credentials file (or a mode for http-proxy), and files can't work.
            match rest.get(2).map(|s| s.to_ascii_lowercase()) {
                None => {}
                Some(m) if name == "http-proxy" && matches!(m.as_str(), "auto" | "auto-nct" | "none") => {}
                Some(_) => return Err(OvpnError::FileReference(name)),
            }
            if !rest.first().is_some_and(|h| valid_host(h)) {
                return Err(OvpnError::BadValue(name));
            }
            keep(out);
            Ok(())
        }
        "remote" => {
            let host = rest.first().ok_or(OvpnError::BadValue(name.clone()))?;
            if !valid_host(host) {
                return Err(OvpnError::BadValue(name));
            }
            let port = match rest.get(1) {
                Some(p) => Some(p.parse::<u16>().map_err(|_| OvpnError::BadValue(name.clone()))?),
                None => None,
            };
            let proto = match rest.get(2) {
                Some(p) => Some(client_proto(p).ok_or(OvpnError::BadValue(name.clone()))?),
                None => None,
            };
            out.remotes.push((host.clone(), port, proto.clone()));
            let mut line = vec![name.clone(), quote(host)];
            line.extend(rest.get(1).cloned());
            line.extend(proto);
            out.lines.push(line.join(" "));
            Ok(())
        }
        "proto" => {
            let p = rest.first().and_then(|p| client_proto(p)).ok_or(OvpnError::BadValue(name.clone()))?;
            if !in_connection && out.proto.is_none() {
                out.proto = Some(p.clone());
            }
            out.lines.push(format!("proto {p}"));
            Ok(())
        }
        "port" | "rport" => {
            let p = rest.first().and_then(|p| p.parse::<u16>().ok()).ok_or(OvpnError::BadValue(name.clone()))?;
            if !in_connection {
                out.port = Some(p);
            }
            keep(out);
            Ok(())
        }
        "providers" => {
            // Only OpenSSL's own providers, which ship next to openvpn.exe.
            if rest.is_empty() || !rest.iter().all(|p| matches!(p.as_str(), "legacy" | "default")) {
                drop_note(out, &name, "not on TunRay's list of safe options");
                return Ok(());
            }
            keep(out);
            Ok(())
        }
        "auth-retry" => {
            // "interact" would wait on a management prompt. TunRay wants to fail fast.
            out.lines.push("auth-retry none".into());
            Ok(())
        }
        n if SAFE.contains(&n) => {
            out.has_client |= matches!(n, "client" | "tls-client");
            keep(out);
            Ok(())
        }
        n => {
            drop_note(out, n, "not on TunRay's list of safe options");
            Ok(())
        }
    }
}

/// The username and password, one per line. Blank lines are skipped.
fn sign_in<'a>(lines: impl Iterator<Item = &'a str>) -> Option<OvpnAuth> {
    let mut it = lines.map(str::trim).filter(|l| !l.is_empty());
    Some(OvpnAuth { username: it.next()?.to_string(), password: it.next()?.to_string() })
}

/// A file name with no folder in it, so it can only mean a file next to the .ovpn file.
fn bare_name(f: &str) -> bool {
    !f.is_empty() && f.len() <= 255 && f != "." && f != ".." && !f.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
}

/// Puts a file the config names (`ca ca.crt`) into the config as a `<ca>` block. The file must have been picked
/// together with the .ovpn file, and is matched by name without regard to case. Nothing is read from disk here.
fn inline_file(out: &mut Out, name: &str, file: &str, args: &[String], files: &[OvpnFile]) -> Result<(), OvpnError> {
    if !bare_name(file) {
        return Err(OvpnError::FileOutside(name.into(), file.into()));
    }
    let picked = files.iter().find(|f| f.name.eq_ignore_ascii_case(file)).ok_or_else(|| OvpnError::FileReference(name.into()))?;
    if picked.bytes.len() > MAX_FILE {
        return Err(OvpnError::FileTooLarge(file.into()));
    }
    // tls-auth's key direction moves to its own line, as OpenVPN wants for inline keys. Other arguments, such as
    // crl-verify's "dir", name more files, so they can't be kept.
    let direction = match (name, args) {
        (_, []) => None,
        ("tls-auth", [d]) if d == "0" || d == "1" => Some(d.clone()),
        _ => return Err(OvpnError::BadValue(name.into())),
    };
    let body = if name == "pkcs12" {
        // OpenVPN reads an inline PKCS#12 bundle as base64.
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&picked.bytes);
        b64.as_bytes().chunks(64).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>()
    } else {
        let text = std::str::from_utf8(&picked.bytes).map_err(|_| OvpnError::NotKeyFile(file.into()))?;
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let lines: Vec<String> = text.trim().lines().map(|l| l.trim_end().to_string()).collect();
        // A line starting with "<" would close the block early and smuggle options in.
        let bad = |l: &String| l.len() > MAX_LINE || l.trim_start().starts_with('<') || l.chars().any(|c| c.is_control() && c != '\t');
        if !text.contains("-----BEGIN ") || lines.iter().any(bad) {
            return Err(OvpnError::NotKeyFile(file.into()));
        }
        lines
    };
    out.lines.push(format!("<{name}>"));
    out.lines.extend(body);
    out.lines.push(format!("</{name}>"));
    if let Some(d) = direction {
        out.lines.push(format!("key-direction {d}"));
    }
    Ok(())
}

/// The protocol as OpenVPN 2.6 spells it for a client. Configs from other apps write `udp-client`, `UDP` or a
/// server form such as `tcp-server`, which OpenVPN refuses in a client.
fn client_proto(p: &str) -> Option<String> {
    let p = p.to_ascii_lowercase();
    match p.as_str() {
        "udp" | "udp4" | "udp6" | "tcp" | "tcp4" | "tcp6" | "tcp-client" | "tcp4-client" | "tcp6-client" => Some(p),
        "udp-client" | "udp4-client" | "udp6-client" | "udp-server" | "udp4-server" | "udp6-server" | "tcp-server" | "tcp4-server" | "tcp6-server" => {
            p.rsplit_once('-').map(|(base, _)| base.to_string())
        }
        _ => None,
    }
}

fn quote(a: &str) -> String {
    if a.is_empty() || a.starts_with(['#', ';']) || a.chars().any(|c| c.is_whitespace() || c == '"' || c == '\'') {
        format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        a.to_string()
    }
}

const BLOCKS: &[&str] = &["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs", "pkcs12", "peer-fingerprint", "crl-verify"];

fn walk(out: &mut Out, text: &str, in_connection: bool, files: &[OvpnFile]) -> Result<(), OvpnError> {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.len() > MAX_LINE {
            return Err(OvpnError::TooLarge);
        }
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some(tag) = t.strip_prefix('<').and_then(|r| r.strip_suffix('>')).filter(|r| !r.starts_with('/')) {
            let tag = tag.trim().to_ascii_lowercase();
            let close = format!("</{tag}>");
            let mut body = Vec::new();
            let mut closed = false;
            for l in lines.by_ref() {
                if l.trim().eq_ignore_ascii_case(&close) {
                    closed = true;
                    break;
                }
                body.push(l.trim_end());
            }
            if !closed {
                return Err(OvpnError::Unclosed(tag));
            }
            if body.iter().any(|l| l.chars().any(|c| c.is_control() && c != '\t')) {
                return Err(OvpnError::BadValue(tag));
            }
            match tag.as_str() {
                "connection" if !in_connection => {
                    let mut inner = Out { lines: Vec::new(), dropped: Vec::new(), remotes: Vec::new(), proto: None, port: None, needs_auth: false, auth: None, has_client: false };
                    walk(&mut inner, &body.join("\n"), true, files)?;
                    out.dropped.extend(inner.dropped);
                    out.remotes.extend(inner.remotes);
                    out.lines.push("<connection>".into());
                    out.lines.extend(inner.lines);
                    out.lines.push("</connection>".into());
                }
                "auth-user-pass" => {
                    // Inline sign-in details: taken out of the config and stored protected by the engine.
                    out.auth = sign_in(body.iter().copied()).or(out.auth.take());
                    out.needs_auth = true;
                }
                t if BLOCKS.contains(&t) => {
                    out.lines.push(format!("<{t}>"));
                    out.lines.extend(body.iter().map(|l| l.to_string()));
                    out.lines.push(format!("</{t}>"));
                }
                t => drop_note(out, &format!("<{t}>"), "not on TunRay's list of safe options"),
            }
            continue;
        }
        directive(out, t, in_connection, files)?;
    }
    Ok(())
}

/// Rewrites a config written for older OpenVPN so 2.6 accepts it, as the OpenVPN 2.6 release notes advise.
fn compat(out: &mut Out) {
    let first = |l: &str| l.split_whitespace().next().unwrap_or("").to_string();
    // ns-cert-type is gone in 2.6, remote-cert-tls replaces it.
    for l in out.lines.iter_mut() {
        if first(l) == "ns-cert-type" {
            let role = l.split_whitespace().nth(1).unwrap_or("server").to_string();
            *l = format!("remote-cert-tls {role}");
        }
    }
    // 2.6 no longer falls back to --cipher by itself, so a server without cipher negotiation (older OpenVPN, many free
    // servers) fails. The config's cipher joins the negotiable list and is the fallback.
    let cipher = out.lines.iter().find(|l| first(l) == "cipher").and_then(|l| l.split_whitespace().nth(1)).map(str::to_string);
    if let Some(c) = cipher.clone().filter(|c| !c.eq_ignore_ascii_case("none")) {
        let has_list = out.lines.iter().any(|l| matches!(first(l).as_str(), "data-ciphers" | "ncp-ciphers"));
        if !has_list {
            let mut list = vec!["AES-256-GCM", "AES-128-GCM", "CHACHA20-POLY1305"];
            if !list.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
                list.push(&c);
            }
            out.lines.push(format!("data-ciphers {}", list.join(":")));
        } else {
            for l in out.lines.iter_mut().filter(|l| matches!(first(l).as_str(), "data-ciphers" | "ncp-ciphers")) {
                if !l.split_whitespace().nth(1).unwrap_or("").split(':').any(|x| x.eq_ignore_ascii_case(&c)) {
                    l.push_str(&format!(":{c}"));
                }
            }
        }
        if !out.lines.iter().any(|l| first(l) == "data-ciphers-fallback") {
            out.lines.push(format!("data-ciphers-fallback {c}"));
        }
    } else if cipher.is_none() && !out.lines.iter().any(|l| first(l) == "data-ciphers-fallback") {
        // Without a cipher line, servers older than 2.4 expect BF-CBC, the old default. Newer servers negotiate.
        out.lines.push("data-ciphers-fallback BF-CBC".into());
    }
    // BF-CBC and the other old ciphers live in OpenSSL's legacy provider, which OpenVPN 2.6 doesn't load by itself.
    let legacy = out.lines.iter().filter(|l| matches!(first(l).as_str(), "cipher" | "data-ciphers" | "ncp-ciphers" | "data-ciphers-fallback")).any(|l| {
        l.split_whitespace().nth(1).unwrap_or("").split(':').any(|c| {
            let c = c.to_ascii_uppercase();
            ["BF-", "CAST", "DES-CBC", "DES-CFB", "DES-OFB", "DESX", "IDEA", "RC2", "RC4", "SEED"].iter().any(|p| c.starts_with(p))
        })
    });
    if legacy && !out.lines.iter().any(|l| first(l) == "providers") {
        out.lines.push("providers legacy default".into());
    }
}

fn strip_block(lines: &mut Vec<String>, tag: &str) {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::with_capacity(lines.len());
    let mut skipping = false;
    for l in lines.drain(..) {
        if l == open {
            skipping = true;
        } else if skipping && l == close {
            skipping = false;
        } else if !skipping && !l.starts_with(&format!("{tag} [inline]")) {
            out.push(l);
        }
    }
    *lines = out;
}

/// Parses and sanitises a client config. `name` is usually the file name without `.ovpn`.
pub fn parse_ovpn(text: &str, name: Option<&str>) -> Result<OvpnImport, OvpnError> {
    parse_ovpn_with(text, name, &[])
}

/// Like [`parse_ovpn`], with the files picked together with the .ovpn file. Certificate and key files the config
/// names are put inline from these, so the saved config never points to a file.
pub fn parse_ovpn_with(text: &str, name: Option<&str>, files: &[OvpnFile]) -> Result<OvpnImport, OvpnError> {
    let text = text.trim_start_matches('\u{feff}');
    if text.len() > MAX_CONFIG {
        return Err(OvpnError::TooLarge);
    }
    let text = text.replace("\r\n", "\n");
    let mut out = Out { lines: Vec::new(), dropped: Vec::new(), remotes: Vec::new(), proto: None, port: None, needs_auth: false, auth: None, has_client: false };
    walk(&mut out, &text, false, files)?;
    compat(&mut out);
    // OpenVPN refuses a certificate without its key (or a key without its certificate). Other clients ignore the odd
    // one out, and such configs sign in with a username and password, so the lone half is left out.
    let has = |out: &Out, tag: &str| out.lines.iter().any(|l| l == &format!("<{tag}>") || l.starts_with(&format!("{tag} [inline]")));
    let pkcs12 = has(&out, "pkcs12");
    for (half, other) in [("cert", "key"), ("key", "cert")] {
        if !pkcs12 && has(&out, half) && !has(&out, other) {
            strip_block(&mut out.lines, half);
            drop_note(&mut out, &format!("<{half}>"), &format!("has no matching <{other}>, so it isn't used"));
        }
    }
    let (host, rport, rproto) = out.remotes.first().cloned().ok_or(OvpnError::NoRemote)?;
    if !out.has_client {
        out.lines.insert(0, "client".into());
    }
    let proto = rproto.or(out.proto.clone()).unwrap_or_else(|| "udp".into()).to_ascii_lowercase();
    let port = rport.or(out.port).unwrap_or(1194);
    let transport = if proto.starts_with("tcp") { Transport::Tcp { header: None, host: None, path: None } } else { Transport::Udp };
    let config = out.lines.join("\n") + "\n";
    // Inlined files can push the config past what the service accepts.
    if config.len() > MAX_CONFIG {
        return Err(OvpnError::TooLarge);
    }
    let display = name.map(str::trim).filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| format!("OpenVPN {host}"));
    let mut profile = Profile {
        id: String::new(),
        name: display,
        address: host,
        port,
        protocol: Protocol::OpenVpn { config, auth: out.auth, needs_auth: out.needs_auth },
        transport,
        security: Security::Tls { sni: None, alpn: Vec::new(), fingerprint: None, allow_insecure: false },
        extra: BTreeMap::new(),
        group: String::new(),
    };
    profile.id = profile.compute_id();
    Ok(OvpnImport { profile, dropped: out.dropped })
}

/// The service's check: the config it was handed must already be clean, so sanitising it changes nothing.
pub fn verify_clean(config: &str) -> Result<(), OvpnError> {
    let again = parse_ovpn(config, None)?;
    match &again.profile.protocol {
        Protocol::OpenVpn { config: c, .. } if c.trim() == config.trim() && again.dropped.is_empty() => Ok(()),
        _ => Err(OvpnError::NotClean),
    }
}
