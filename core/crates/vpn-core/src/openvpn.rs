// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The pinned OpenVPN build and what TunRay adds to a sanitised config before the service runs it.
//! OpenVPN is GPLv2 (with the OpenSSL exception), shipped as a separate program. See THIRD-PARTY-NOTICES.md.

/// The newest with an official Windows installer. 2.7 has no Wintun driver, which VPN mode uses there.
#[cfg(not(target_os = "macos"))]
pub const VERSION: &str = "2.6.23";
#[cfg(target_os = "macos")]
pub const VERSION: &str = "2.6.24";

/// From OpenVPN Inc.'s signed installers for each processor, OpenVPN-2.6.23-I002-amd64.msi, -x86.msi and -arm64.msi.
/// scripts/fetch-cores.ps1 extracts these and checks the same hashes.
#[cfg(all(windows, target_arch = "x86_64"))]
pub const FILES: &[(&str, &str)] = &[
    ("openvpn.exe", "100c2da3996ddb0da232487cb0bbade3f8289d812370b8efddac7a29f2b45401"),
    ("libcrypto-3-x64.dll", "6d2c2d210a43290020f1ce009bb7982ffff1f2c1ebbfa010d900ae1f460f1295"),
    ("libssl-3-x64.dll", "cb7857512908a494be0d95f627cb4fff6318794ecc659408fafa5922197ebd9d"),
    ("libpkcs11-helper-1.dll", "0f10125b0528792db0876071cf6fd482789c23dc73b14d17a2e198501a194627"),
    ("legacy.dll", "4dfdfd156f6de10e81fb74ccaaec959e857666e816627ee37edb21d39bed4e49"),
    ("vcruntime140.dll", "c51c64dfb7c445ecf0001f69c27e13299ddcfba0780efa72b866a7487b7491c7"),
];
#[cfg(all(windows, target_arch = "x86"))]
pub const FILES: &[(&str, &str)] = &[
    ("openvpn.exe", "3db4c42bc4b5aeaf11e49ebfc54325f491ddc5f1328ffe80d85f0574be2b9085"),
    ("libcrypto-3.dll", "f8090b1e59c121d6ce349d6f606656cdfe9d645e9f0d537917409ea3790f09a8"),
    ("libssl-3.dll", "b4f602ba89fde229e46e2ec3fad45ae9665bfa8a188007e64442ca9560592b7f"),
    ("libpkcs11-helper-1.dll", "3ec619386ce442fe137e69bf4de83f0153ec3f30c3e7b2d3c67ad683011cae33"),
    ("legacy.dll", "25ddddd3f9a8b160901c7733b24ac8fb695685d0c613b3635042e1263ff093b8"),
    ("vcruntime140.dll", "827f03554e5eaccb970bb9e53136a8d96be5fd2748572eee1a1f7616f36d9abe"),
];
#[cfg(all(windows, target_arch = "aarch64"))]
pub const FILES: &[(&str, &str)] = &[
    ("openvpn.exe", "e5bd038526a69c8a08403d19f6ee17135f6afa3bb870c3c616cb128c8ff850f0"),
    ("libcrypto-3-arm64.dll", "473491cd7994e5aa7b5e7fc4197d559d604bd15e307b8428995cd90d17857fda"),
    ("libssl-3-arm64.dll", "92556822745e9017c043ece0e75c15a02b84602747dc80f801bd4e420c059a75"),
    ("libpkcs11-helper-1.dll", "1f69fe85957f1ef6b5ded83c11616f4e19cbfe5c0e95994cf14972bfe338ac48"),
    ("legacy.dll", "df653b730ed0f4ed031700ba2af5711366ff9a1c945d594223fee2cff830693a"),
    ("vcruntime140.dll", "082c82a946ad651b0fe8898a7d4aa28695a98bbf8da42042d5b4123e2db64f3b"),
];

/// OpenVPN's program. On Linux it's the distribution's, on macOS one built from the pinned source.
pub const PROGRAM: &str = if cfg!(windows) { "openvpn.exe" } else { "openvpn" };

/// How long OpenVPN waits for the server's first reply on one address before it moves to the next. A server that
/// never answers then fails in seconds instead of running into the service's whole connect timeout.
pub const FIRST_REPLY_SECS: u32 = 8;

/// How long OpenVPN pauses before it tries the next address or tries again after a refusal.
pub const RETRY_PAUSE_SECS: u32 = 2;

/// The folder name under `cores/`.
pub fn dir_name() -> String {
    format!("openvpn-{VERSION}")
}

/// TunRay's own lines, after the sanitised config: its Wintun adapter, the management socket used only to stop
/// OpenVPN cleanly, the sign-in file, and every route through the tunnel.
pub fn runtime_config(clean: &str, adapter: &str, mgmt_port: u16, mgmt_file: &str, auth_file: Option<&str>, dns: &[String], block_outside_dns: bool) -> String {
    let mut c = clean.trim_end().to_string();
    c.push_str("\n\n# Added by TunRay\n");
    if cfg!(windows) {
        c.push_str("dev tun\nwindows-driver wintun\n");
        c.push_str(&format!("dev-node \"{adapter}\"\n"));
    } else {
        // The adapter stays through a reconnect, so traffic never falls back to the real one. With OpenVPN's kernel
        // driver the firewall couldn't tell whose packets they are.
        // macOS reads the adapter's number from dev-node only.
        let dev = if cfg!(target_os = "macos") { format!("dev tun\ndev-node {adapter}") } else { format!("dev {adapter}\ndev-type tun") };
        c.push_str(&format!("{dev}\npersist-tun\nignore-unknown-option disable-dco\ndisable-dco\n"));
    }
    // Set the address through IP Helper, not netsh. OpenVPN's netsh calls (address, DNS, WINS) stall for about 2.8 s
    // before the tunnel is ready. Lookups don't rely on the adapter's DNS list, a lookup rule sends them to the
    // tunnel's resolver.
    if cfg!(windows) {
        c.push_str("ip-win32 ipapi\n");
    }
    c.push_str("verb 3\n");
    c.push_str(&format!("server-poll-timeout {FIRST_REPLY_SECS}\n"));
    // A reconnect reuses the server's address: the name can't be looked up while the tunnel that answers lookups is
    // down (alone, lookups go to the tunnel's resolver; in front of Xray, to Xray's DNS).
    c.push_str("persist-remote-ip\n");
    c.push_str(&format!("management 127.0.0.1 {mgmt_port} \"{mgmt_file}\"\n"));
    if let Some(f) = auth_file {
        c.push_str(&format!("auth-user-pass \"{f}\"\n"));
    }
    // A refusal is tried again instead of ending OpenVPN. The service decides when to stop.
    c.push_str("auth-retry nointeract\n");
    // With auth-retry OpenVPN pauses 10 s before every restart, or the second connect-retry number if lower. Short pauses
    // keep a refused or silent server from eating the whole connect time.
    c.push_str(&format!("connect-retry 1 {RETRY_PAUSE_SECS}\n"));
    if !clean.lines().any(|l| l.trim_start().starts_with("redirect-gateway")) {
        c.push_str("redirect-gateway def1\n");
    }
    // The tunnel gets a resolver of its own even when the server pushes none.
    for d in dns {
        c.push_str(&format!("dhcp-option DNS {d}\n"));
    }
    // DNS outside the tunnel is blocked.
    if block_outside_dns && cfg!(windows) {
        c.push_str("block-outside-dns\n");
    }
    c
}

/// The runtime config when Xray's TUN sits in front of OpenVPN. OpenVPN still sends all traffic through its tunnel
/// with /1 routes and keeps its own host route to the server, but Xray's /2 routes win, so every connection meets the
/// rules first. Routes and DNS servers the server or config adds are left out: longer routes would skip the rules,
/// and Xray answers lookups itself. On macOS a /1 route from 0.0.0.0 would hide the real default route, so OpenVPN only
/// routes its server there, and its adapter gets a default route of its own once it is up.
pub fn runtime_config_fronted(clean: &str, adapter: &str, mgmt_port: u16, mgmt_file: &str, auth_file: Option<&str>) -> String {
    const DROP: &[&str] = &["redirect-gateway", "redirect-private", "route", "route-ipv6", "dhcp-option", "block-outside-dns", "block-ipv6"];
    let kept: Vec<&str> = clean
        .lines()
        .filter(|l| {
            let mut words = l.split_whitespace();
            let first = words.next().unwrap_or("");
            // A config's own "accept" filters would let the server's routes back in.
            !DROP.contains(&first) && !(first == "pull-filter" && words.next() == Some("accept"))
        })
        .collect();
    let mut c = runtime_config(&kept.join("\n"), adapter, mgmt_port, mgmt_file, auth_file, &[], false);
    if cfg!(target_os = "macos") {
        c = c.replace("redirect-gateway def1\n", "redirect-private def1\n");
    }
    for o in ["redirect-gateway", "route ", "route-ipv6", "dhcp-option", "block-outside-dns", "block-ipv6"] {
        c.push_str(&format!("pull-filter ignore \"{o}\"\n"));
    }
    // No IPv6 routes: on a server without IPv6 they make OpenVPN finish "With Errors". Xray hands out IPv4
    // addresses only in this mode, so apps don't try IPv6.
    c
}

/// One `remote` line of a config: the server's name or address, the port OpenVPN will use for it, and whether over UDP.
#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub host: String,
    pub port: u16,
    pub udp: bool,
}

fn words(clean: &str) -> impl Iterator<Item = Vec<&str>> {
    clean.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|w| !w.is_empty())
}

/// How many `remote` lines the config has, at least one.
pub fn remote_count(clean: &str) -> usize {
    words(clean).filter(|w| w[0] == "remote").count().max(1)
}

/// The config's servers, when every one can be pinned to an IPv4 address before OpenVPN starts. `None` when that
/// isn't safe: a proxy or `<connection>` blocks decide the real first hop, IPv6 transports and literals have no IPv4
/// route, a randomised name can't be looked up ahead, and ports 53 and 853 are blocked outside Xray's adapter.
pub fn pinnable_remotes(clean: &str) -> Option<Vec<Remote>> {
    const BLOCKERS: &[&str] = &["http-proxy", "socks-proxy", "<connection>", "remote-random-hostname"];
    let mut port = 1194u16;
    let mut proto = "udp".to_string();
    let mut lines = Vec::new();
    for w in words(clean) {
        match w[0] {
            b if BLOCKERS.contains(&b) => return None,
            "port" | "rport" => port = w.get(1)?.parse().ok()?,
            "proto" => proto = w.get(1)?.to_ascii_lowercase(),
            "remote" => lines.push(w),
            _ => {}
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines
        .iter()
        .map(|w| {
            let host = w.get(1)?.to_string();
            let port = match w.get(2) {
                Some(p) => p.parse().ok()?,
                None => port,
            };
            let proto = w.get(3).map(|p| p.to_ascii_lowercase()).unwrap_or_else(|| proto.clone());
            if proto.contains('6') || host.parse::<std::net::Ipv6Addr>().is_ok() || matches!(port, 53 | 853) {
                return None;
            }
            Some(Remote { host, port, udp: proto.starts_with("udp") })
        })
        .collect()
}

/// The config with each `remote` line repeated once per IPv4 address its name resolved to, in order, so OpenVPN never
/// looks a name up. A line whose name isn't in `resolved` stays as it is.
pub fn pin_remotes(clean: &str, resolved: &[(String, Vec<std::net::Ipv4Addr>)]) -> String {
    let mut out = Vec::new();
    for line in clean.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let ips = (w.first() == Some(&"remote")).then(|| w.get(1).and_then(|h| resolved.iter().find(|(n, _)| n == h))).flatten();
        match ips {
            Some((_, ips)) if !ips.is_empty() => {
                for ip in ips {
                    let mut l = vec!["remote".to_string(), ip.to_string()];
                    l.extend(w[2..].iter().map(|s| s.to_string()));
                    out.push(l.join(" "));
                }
            }
            _ => out.push(line.to_string()),
        }
    }
    out.join("\n")
}

/// The config to run with its servers pinned to addresses, and those addresses, or `None` when some server can't be
/// pinned or has no IPv4 address in `resolved`.
pub fn pin_plan(clean: &str, resolved: &[(String, Vec<std::net::IpAddr>)]) -> Option<(String, Vec<std::net::Ipv4Addr>)> {
    let mut map: Vec<(String, Vec<std::net::Ipv4Addr>)> = Vec::new();
    let mut all = Vec::new();
    for r in pinnable_remotes(clean)? {
        let v4: Vec<std::net::Ipv4Addr> = resolved
            .iter()
            .find(|(h, _)| *h == r.host)?
            .1
            .iter()
            .filter_map(|ip| match ip {
                std::net::IpAddr::V4(v4) => Some(*v4),
                std::net::IpAddr::V6(_) => None,
            })
            .collect();
        if v4.is_empty() {
            return None;
        }
        for ip in &v4 {
            if !all.contains(ip) {
                all.push(*ip);
            }
        }
        map.push((r.host, v4));
    }
    Some((pin_remotes(clean, &map), all))
}

/// The config with its `nth` `remote` line (from 0) moved ahead of the others, which keep their order, and without
/// `remote-random`, so OpenVPN tries the address that answered first before any other. Out of range changes nothing.
pub fn put_first(clean: &str, nth: usize) -> String {
    let is_remote = |l: &str| l.split_whitespace().next() == Some("remote");
    let mut remotes: Vec<&str> = clean.lines().filter(|l| is_remote(l)).collect();
    if nth >= remotes.len() {
        return clean.to_string();
    }
    let first = remotes.remove(nth);
    remotes.insert(0, first);
    let mut next = remotes.into_iter();
    clean.lines().filter(|l| l.split_whitespace().next() != Some("remote-random")).map(|l| if is_remote(l) { next.next().unwrap_or(l) } else { l }).collect::<Vec<_>>().join("\n")
}

/// How many server addresses OpenVPN will try in one round: each name counts once per address it resolved to.
pub fn attempts(clean: &str, resolved: &[(String, Vec<std::net::IpAddr>)]) -> usize {
    let by_address: usize = words(clean).filter(|w| w[0] == "remote").map(|w| w.get(1).and_then(|h| resolved.iter().find(|(n, _)| n == h)).map_or(1, |(_, ips)| ips.len().max(1))).sum();
    by_address.max(1)
}

/// Whether OpenVPN sends all IPv4 traffic into its tunnel: a `redirect-gateway` without `!ipv4` in the config it runs,
/// or one the server pushed (`push_reply`, the options after "PUSH_REPLY,") that the config doesn't filter out. Flags
/// such as `local`, `block-local` or `bypass-dhcp` still send the rest of the traffic through, so they count.
pub fn redirects_ipv4(runtime: &str, push_reply: Option<&str>) -> bool {
    let full = |opt: &str| {
        let mut w = opt.split_whitespace();
        w.next() == Some("redirect-gateway") && !w.any(|f| f == "!ipv4")
    };
    let lines: Vec<&str> = runtime.lines().map(str::trim).filter(|l| !l.starts_with('#') && !l.starts_with(';')).collect();
    if lines.iter().any(|l| full(l)) {
        return true;
    }
    let Some(reply) = push_reply else { return false };
    // route-nopull drops every pushed route option, redirect-gateway among them.
    if lines.contains(&"route-nopull") {
        return false;
    }
    // The first pull-filter whose text starts the option decides it.
    let filters: Vec<(&str, &str)> = lines
        .iter()
        .filter_map(|l| {
            let rest = l.strip_prefix("pull-filter ")?.trim();
            let (action, text) = rest.split_once(char::is_whitespace)?;
            Some((action, text.trim().trim_matches(['"', '\''])))
        })
        .collect();
    let kept = |opt: &str| filters.iter().find(|(_, text)| opt.starts_with(text)).is_none_or(|(action, _)| *action == "accept");
    reply.trim_end_matches(['\'', ' ']).split(',').map(str::trim).any(|o| full(o) && kept(o))
}

/// The options of a pushed reply in one line of OpenVPN's output, if the line has one.
pub fn push_reply(line: &str) -> Option<&str> {
    line.split("PUSH_REPLY,").nth(1).map(|r| r.trim_end_matches(['\'', ' ']))
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineState {
    Ready,
    /// The server refused the sign-in, with any reason it gave.
    AuthFailed(Option<String>),
    /// A fatal error, with OpenVPN's own words.
    Fatal(String),
    /// The server sent its first reply, so OpenVPN goes on to the TLS handshake and the sign-in.
    Answered,
    /// The address OpenVPN connected to, for the host route cleanup after a crash.
    Remote(String),
    /// One server address gave no answer within the first-reply time, refused the connection or reset it, and OpenVPN
    /// moved on. Only the start reads it: once live, a reset is a reconnect OpenVPN handles itself.
    NoAnswer,
}

/// Reads one line of OpenVPN's output (`verb 3`, with or without its timestamp).
pub fn classify(line: &str) -> Option<LineState> {
    let l = line.trim();
    // "With Errors" means a route or setting failed while the tunnel itself is up. Other OpenVPN apps count it as
    // connected, and the traffic check after it shows whether the tunnel carries traffic.
    if l.contains("Initialization Sequence Completed") {
        return Some(LineState::Ready);
    }
    if let Some(i) = l.find("AUTH_FAILED") {
        let reason = l[i + "AUTH_FAILED".len()..].trim_start_matches([',', ':']).trim_end_matches(['\'', ' ']).trim();
        // A busy server's "not now" says nothing about the sign-in, and OpenVPN tries again by itself.
        if reason.starts_with("TEMP") {
            return None;
        }
        return Some(LineState::AuthFailed(Some(reason).filter(|r| !r.is_empty()).map(String::from)));
    }
    // "SIGUSR1[soft,server_poll] received", "SIGUSR1[connection failed(soft),connection-failed] received" and
    // "SIGUSR1[soft,connection-reset] received", which a firewall that resets the connection causes.
    if [",server_poll]", ",connection-failed]", ",connection-reset]"].iter().any(|m| l.contains(m)) {
        return Some(LineState::NoAnswer);
    }
    // OpenVPN skips a bad option the server pushed and goes on connecting.
    if l.contains("[PUSH-OPTIONS]") {
        return None;
    }
    for marker in ["Options error:", "Exiting due to fatal error", "Cannot load", "Error opening configuration file", "Failed to open"] {
        if let Some(i) = l.find(marker) {
            return Some(LineState::Fatal(l[i..].to_string()));
        }
    }
    if l.contains("TLS: Initial packet from") {
        return Some(LineState::Answered);
    }
    if let Some(i) = l.find("[AF_INET]") {
        let rest = &l[i + "[AF_INET]".len()..];
        let ip: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if ip.parse::<std::net::Ipv4Addr>().is_ok() && (l.contains("link remote") || l.contains("connection established")) {
            return Some(LineState::Remote(ip));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_is_read_from_the_config_or_the_push() {
        // TunRay adds `redirect-gateway def1` itself when the config has none.
        let alone = runtime_config("client\nremote a 1194\n", "TunRay", 1, "m", None, &[], true);
        assert!(redirects_ipv4(&alone, None));
        for flags in ["def1", "def1 bypass-dhcp", "local def1", "block-local", "def1 ipv6", ""] {
            assert!(redirects_ipv4(&format!("client\nredirect-gateway {flags}\n"), None), "{flags}");
        }
        assert!(!redirects_ipv4("client\nredirect-gateway ipv6 !ipv4\n", None));
        assert!(!redirects_ipv4("client\n# redirect-gateway def1\n", None));
        assert!(!redirects_ipv4("client\n", None));
        let line = "2026-12-07 10:00:01 PUSH: Received control message: 'PUSH_REPLY,route-gateway 10.8.0.1,redirect-gateway def1 bypass-dhcp,ifconfig 10.8.0.2 255.255.255.0,peer-id 0'";
        let pushed = push_reply(line);
        assert_eq!(pushed, Some("route-gateway 10.8.0.1,redirect-gateway def1 bypass-dhcp,ifconfig 10.8.0.2 255.255.255.0,peer-id 0"));
        assert!(redirects_ipv4("client\n", pushed));
        assert!(!redirects_ipv4("client\nroute-nopull\n", pushed));
        assert!(!redirects_ipv4("client\npull-filter ignore \"redirect-gateway\"\n", pushed));
        assert!(redirects_ipv4("client\npull-filter accept \"redirect-gateway def1\"\npull-filter ignore \"redirect-gateway\"\n", pushed));
        assert!(!redirects_ipv4("client\n", push_reply("PUSH_REPLY,route 10.0.0.0 255.0.0.0,ifconfig 10.8.0.2 255.255.255.0")));
        // Behind Xray the config's own redirect is dropped, and TunRay's def1 goes in, for Xray's /2 routes to win over.
        let fronted = runtime_config_fronted("client\nremote a 1194\nredirect-gateway ipv6 !ipv4\n", "TunRay OpenVPN", 1, "m", None);
        assert_eq!(redirects_ipv4(&fronted, None), !cfg!(target_os = "macos"));
    }

    #[test]
    fn reads_openvpns_progress() {
        assert_eq!(classify("2026-12-02 17:26:23 Initialization Sequence Completed"), Some(LineState::Ready));
        assert_eq!(classify("Initialization Sequence Completed With Errors ( see http://openvpn.net/faq.html#dhcpclientserv )"), Some(LineState::Ready));
        assert_eq!(classify("2026-12-02 AUTH: Received control message: AUTH_FAILED"), Some(LineState::AuthFailed(None)));
        assert_eq!(classify("AUTH: Received control message: AUTH_FAILED,Account expired"), Some(LineState::AuthFailed(Some("Account expired".into()))));
        assert_eq!(classify("AUTH: Received control message: AUTH_FAILED,TEMP[backoff 10,advance addr]:server full"), None);
        assert_eq!(classify("2026-12-02 17:26:16 TCP connection established with [AF_INET]219.100.37.207:443"), Some(LineState::Remote("219.100.37.207".into())));
        assert!(matches!(classify("Options error: Unrecognized option or missing parameter(s)"), Some(LineState::Fatal(_))));
        assert_eq!(classify("2026-12-07 01:30:27 Options error: option 'tcp-nodelay' cannot be used in this context ([PUSH-OPTIONS])"), None);
        assert_eq!(classify("Options error: Unrecognized option or missing parameter(s) in [PUSH-OPTIONS]:3: foo (2.6.23)"), None);
        assert_eq!(classify("2026-12-02 17:26:23 Data Channel: cipher 'AES-128-CBC'"), None);
        assert_eq!(classify("2026-12-04 10:00:08 SIGUSR1[soft,server_poll] received, process restarting"), Some(LineState::NoAnswer));
        assert_eq!(classify("SIGUSR1[connection failed(soft),connection-failed] received, process restarting"), Some(LineState::NoAnswer));
        assert_eq!(classify("2026-12-17 21:04:11 SIGUSR1[soft,connection-reset] received, process restarting"), Some(LineState::NoAnswer));
        assert_eq!(classify("Connection reset, restarting [0]"), None);
        assert_eq!(classify("SIGUSR1[soft,ping-restart] received, process restarting"), None);
        assert_eq!(classify("Server poll timeout, restarting"), None);
        assert_eq!(classify("2026-12-18 09:12:03 TLS: Initial packet from [AF_INET]203.0.113.9:1194, sid=2a3b4c5d 6e7f8091"), Some(LineState::Answered));
    }

    #[test]
    fn a_silent_server_fails_after_the_first_reply_time() {
        for c in [runtime_config("client\n", "TunRay", 1, "m", None, &[], true), runtime_config_fronted("client\n", "TunRay OpenVPN", 1, "m", None)] {
            assert!(c.contains(&format!("server-poll-timeout {FIRST_REPLY_SECS}\n")), "{c}");
        }
        const { assert!(FIRST_REPLY_SECS <= 10) };
    }

    #[test]
    fn counts_remotes() {
        assert_eq!(remote_count("client\nremote a 1\nremote b 2\nremote-random\nremote-cert-tls server\n"), 2);
        assert_eq!(remote_count("client\n"), 1);
    }

    #[test]
    fn remotes_pin_only_when_safe() {
        let r = pinnable_remotes("client\nproto tcp\nport 443\nremote vpn.example.com\nremote 1.2.3.4 1195 udp\nremote-random\n").unwrap();
        assert_eq!(r, vec![Remote { host: "vpn.example.com".into(), port: 443, udp: false }, Remote { host: "1.2.3.4".into(), port: 1195, udp: true }]);
        assert_eq!(pinnable_remotes("remote a\n").unwrap()[0].port, 1194);
        for unsafe_ in [
            "client\n",
            "remote a 1194\nhttp-proxy 10.0.0.1 8080\n",
            "remote a 1194\nsocks-proxy 10.0.0.1\n",
            "<connection>\nremote a 1194\n</connection>\n",
            "remote a 1194\nremote-random-hostname\n",
            "proto udp6\nremote a 1194\n",
            "remote a 1194 tcp6-client\n",
            "remote 2001:db8::1 1194\n",
            "remote a 53\n",
            "port 853\nremote a\n",
            "remote a notaport\n",
        ] {
            assert_eq!(pinnable_remotes(unsafe_), None, "{unsafe_}");
        }
    }

    #[test]
    fn pinned_remotes_keep_order_and_options() {
        let ip = |s: &str| s.parse::<std::net::Ipv4Addr>().unwrap();
        let clean = "client\nremote vpn.example.com 443 tcp\nremote 5.6.7.8 1194\nremote-random\n";
        let c = pin_remotes(clean, &[("vpn.example.com".into(), vec![ip("1.1.1.1"), ip("2.2.2.2")])]);
        assert_eq!(c, "client\nremote 1.1.1.1 443 tcp\nremote 2.2.2.2 443 tcp\nremote 5.6.7.8 1194\nremote-random");
        assert_eq!(remote_count(&c), 3);
        assert_eq!(pin_remotes("remote a 1\n", &[("a".into(), vec![])]), "remote a 1");
    }

    #[test]
    fn plans_pinning_from_lookups() {
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        let clean = "client\nremote a.example 443 tcp\nremote 9.9.9.9 1194\n";
        let resolved = vec![("a.example".to_string(), vec![ip("2001:db8::1"), ip("1.1.1.1")]), ("9.9.9.9".to_string(), vec![ip("9.9.9.9")])];
        let (text, ips) = pin_plan(clean, &resolved).unwrap();
        assert_eq!(text, "client\nremote 1.1.1.1 443 tcp\nremote 9.9.9.9 1194");
        assert_eq!(ips, vec!["1.1.1.1".parse::<std::net::Ipv4Addr>().unwrap(), "9.9.9.9".parse().unwrap()]);
        // A name with no IPv4 address, or no lookup at all, leaves OpenVPN to look names up itself.
        assert_eq!(pin_plan(clean, &[("a.example".into(), vec![ip("2001:db8::1")]), ("9.9.9.9".into(), vec![ip("9.9.9.9")])]), None);
        assert_eq!(pin_plan(clean, &resolved[1..]), None);
        assert_eq!(pin_plan("remote a.example 53\n", &resolved), None);
    }

    #[test]
    fn the_address_that_answered_goes_first() {
        let pinned = "client\nremote 1.1.1.1 443 tcp\nremote-random\nremote 2.2.2.2 443 tcp\nverb 3\nremote 3.3.3.3 1194 udp";
        assert_eq!(put_first(pinned, 2), "client\nremote 3.3.3.3 1194 udp\nremote 1.1.1.1 443 tcp\nverb 3\nremote 2.2.2.2 443 tcp");
        assert_eq!(put_first(pinned, 0), "client\nremote 1.1.1.1 443 tcp\nremote 2.2.2.2 443 tcp\nverb 3\nremote 3.3.3.3 1194 udp");
        assert_eq!(put_first(pinned, 3), pinned, "out of range keeps the config");
        assert_eq!(pinnable_remotes(&put_first(pinned, 1)).unwrap()[0], Remote { host: "2.2.2.2".into(), port: 443, udp: false });
    }

    #[test]
    fn every_address_gets_its_try() {
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        let clean = "remote a 1\nremote b 1\nremote c 1\n";
        assert_eq!(attempts(clean, &[("a".into(), vec![ip("1.1.1.1"), ip("2.2.2.2")]), ("b".into(), vec![])]), 4);
        assert_eq!(attempts("client\n", &[]), 1);
    }

    #[test]
    fn runtime_lines_come_after_the_config() {
        let c = runtime_config("client\nremote a 1\n", "TunRay", 7505, "C:\\p\\m.txt", Some("C:\\p\\a.txt"), &["1.1.1.1".into()], true);
        assert!(c.starts_with("client\nremote a 1"));
        let system: &[&str] = if cfg!(windows) {
            &["windows-driver wintun", "dev-node \"TunRay\"", "block-outside-dns"]
        } else if cfg!(target_os = "macos") {
            &["dev tun\n", "dev-node TunRay\n", "persist-tun\n"]
        } else {
            &["dev TunRay\n", "dev-type tun\n", "persist-tun\n"]
        };
        for l in system {
            assert!(c.contains(l), "{l}");
        }
        for l in ["management 127.0.0.1 7505", "auth-user-pass \"C:\\p\\a.txt\"", "redirect-gateway def1", "dhcp-option DNS 1.1.1.1"] {
            assert!(c.contains(l), "{l}");
        }
        assert!(!runtime_config("redirect-gateway def1 bypass-dhcp\n", "TunRay", 1, "m", None, &[], false).contains("auth-user-pass"));
    }

    #[test]
    fn a_retry_pauses_two_seconds_whatever_the_config_says() {
        for c in [runtime_config("client\nconnect-retry 5 300\n", "TunRay", 1, "m", None, &[], true), runtime_config_fronted("client\nconnect-retry 5 300\n", "TunRay OpenVPN", 1, "m", None)] {
            let ours = c.find("connect-retry 1 2\n").expect("connect-retry 1 2");
            assert!(ours > c.find("connect-retry 5 300").unwrap());
            assert!(ours > c.find("auth-retry nointeract").unwrap());
        }
    }

    #[test]
    fn a_reconnect_keeps_the_servers_address_alone_too() {
        assert!(runtime_config("client\nremote a 1\n", "TunRay", 1, "m", None, &[], true).contains("persist-remote-ip\n"));
    }

    #[test]
    fn behind_xray_routes_and_dns_are_left_to_it() {
        let clean = "client\nremote a 1\nredirect-gateway def1 ipv6\nroute 10.0.0.0 255.0.0.0\ndhcp-option DNS 9.9.9.9\nblock-outside-dns\npull-filter accept \"route \"\npull-filter ignore \"ifconfig-ipv6\"\n";
        let c = runtime_config_fronted(clean, "TunRay OpenVPN", 7505, "m.txt", None);
        for gone in ["def1 ipv6", "route 10.0.0.0", "9.9.9.9", "block-outside-dns\n", "accept"] {
            assert!(!c.contains(gone), "{gone} in {c}");
        }
        for kept in [
            if cfg!(windows) {
                "dev-node \"TunRay OpenVPN\""
            } else if cfg!(target_os = "macos") {
                "dev-node TunRay OpenVPN\n"
            } else {
                "dev TunRay OpenVPN\n"
            },
            if cfg!(target_os = "macos") { "redirect-private def1\n" } else { "redirect-gateway def1\n" },
            "pull-filter ignore \"ifconfig-ipv6\"",
            "pull-filter ignore \"route \"",
            "pull-filter ignore \"dhcp-option\"",
            "persist-remote-ip",
        ] {
            assert!(c.contains(kept), "{kept} missing in {c}");
        }
    }
}
