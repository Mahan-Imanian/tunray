// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Pipe protocol and input checks. One JSON object per line, like the engine's own pipe.
//!
//! The service runs as SYSTEM, so a client may only send typed server and routing data. There is
//! no way to pass a config, a file path or a log path; everything Xray reads is built here.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vpn_core::Profile;
use vpn_core::model::{Protocol, Security, Transport};
use vpn_core::routing::Routing;

/// Raised with each change an older service would refuse. The engine reads it from Hello before it sends new fields.
pub const PROTOCOL_VERSION: u32 = 13;
/// The first version that takes `kill_switch` in Start and answers Lookup.
pub const KILL_SWITCH_VERSION: u32 = 2;
/// The first version that takes `fragment` in Start.
pub const FRAGMENT_VERSION: u32 = 3;
/// The first version that takes SOCKS and HTTP proxy servers. An older one can't read the server and refuses Start.
pub const PROXY_SERVER_VERSION: u32 = 4;
/// The first version that answers Traffic.
pub const TRAFFIC_VERSION: u32 = 5;
/// The first version that passes a server's splits ("fm"), cipher suites ("cs") and curves ("cp") to Xray.
pub const FINALMASK_VERSION: u32 = 6;
/// The first version that takes SwapServer and SetKillSwitch.
pub const SWAP_VERSION: u32 = 7;
/// The first version that takes WARP MASQUE servers and servers behind an entry server.
pub const MASQUE_VERSION: u32 = 8;
/// The first version that takes DirectTest.
pub const DIRECT_TEST_VERSION: u32 = 9;
/// The first version with a decoy relay.
pub const DECOY_VERSION: u32 = 10;
/// The first version that answers DecoyRelay.
pub const DECOY_RELAY_VERSION: u32 = 11;
/// The first version that turns the kill switch on with no session running, and that takes Hold.
pub const HOLD_BLOCK_VERSION: u32 = 12;
/// The first version that takes TakeOver.
pub const TAKE_OVER_VERSION: u32 = 13;

/// Longest request line accepted. A profile with every field filled is a few KB.
pub const MAX_LINE: usize = 256 * 1024;
const MAX_STRING: usize = 2048;
const MAX_NAME: usize = 200;
const MAX_EXTRA_BYTES: usize = 16 * 1024;
const MAX_ENTRY_BYTES: usize = 64 * 1024;
const MAX_EXTRA_DEPTH: usize = 8;
const MAX_RULES: usize = 5000;
pub const MTU_RANGE: std::ops::RangeInclusive<u16> = 1280..=9000;
/// Part of a Start error when a firewall refused traffic from the VPN adapter. The engine looks for it.
pub const FIREWALL_BLOCKED: &str = "A firewall blocked traffic through the VPN adapter";
/// OpenVPN refusals, matched by the engine so the notice keeps them instead of a guess about the network.
pub const OVPN_AUTH_REFUSED: &str = "The OpenVPN server refused the username or password";
/// Followed by the server's own reason.
pub const OVPN_REFUSED_WHY: &str = "The OpenVPN server refused the sign-in and said";
pub const OVPN_NEEDS_CODE: &str = "The OpenVPN server asks for a one-time code, which TunRay can't send";
pub const OVPN_TURNED_AWAY: &str = "The OpenVPN server turned the connection down. It may be full, or it may need a username and password";
/// Every server address of an OpenVPN config went quiet or refused.
pub const OVPN_NO_ANSWER: &str = "The OpenVPN server didn't answer";
/// A start ended by a stop or a newer start. It isn't a failure of the server.
pub const CANCELLED: &str = "The start was cancelled";
/// Starts the error of a quick start whose check failed after it went live.
pub const QUICK_CHECK_FAILED: &str = "The server stopped answering after VPN mode went live";
/// Starts a Start error when Windows couldn't look up the server's name before VPN mode began.
pub const SERVER_LOOKUP_FAILED: &str = concat!(vpn_core::os_name!(), " couldn't look up the server's address");
/// The server carries traffic, but Xray's lookups through it fail, so apps in VPN mode can't find any site.
pub const SERVER_DNS_FAILED: &str = "Name lookups through the server failed";
/// Part of a Start error when the server answered through Xray but apps' traffic didn't make it through the adapter.
pub const ADAPTER_TRAFFIC_FAILED: &str = "Traffic did not pass through the VPN adapter";
/// Starts a Start error when OpenVPN on its own connected and was meant to carry all traffic, but Windows doesn't route
/// the test addresses into its adapter.
pub const OVPN_ROUTES_MISSING: &str = concat!("OpenVPN connected, but ", vpn_core::os_name!(), " doesn't send traffic into its tunnel");
/// Starts an error when OpenVPN signed in and Windows routes into its tunnel, but a TCP handshake from the tunnel's
/// own address got no answer. The server took the sign-in and passes nothing, which nothing on this PC can fix.
pub const OVPN_NO_TRAFFIC: &str = "OpenVPN signed in, but no traffic passed through its tunnel";
/// Starts a Start error when the kill switch was asked for while VPN mode goes through another VPN's adapter.
pub const KILL_SWITCH_CHAINED: &str = "The kill switch can't be used while VPN mode goes through another VPN";
/// Starts a Start error when the kill switch was asked for while another VPN is connected. It would cut that VPN off.
pub const KILL_SWITCH_OTHER_VPN: &str = "The kill switch can't be used while another VPN is connected";
/// Starts a Start error when Windows refused the kill switch's filters. VPN mode doesn't start without them.
pub const KILL_SWITCH_FAILED: &str = "The kill switch couldn't be turned on";
/// Starts a SwapServer error when the new server didn't answer. The session still runs on the one before.
pub const SWAP_NO_ANSWER: &str = "The server didn't answer, so VPN mode stays on the one before";
/// Starts a Start error when Windows holds Xray's adapter device until it restarts, so no retry can help.
pub const ADAPTER_NEEDS_RESTART: &str = concat!(vpn_core::os_name!(), " needs a restart before it can make TunRay's VPN adapter again");
/// Most names one Lookup takes.
pub const MAX_LOOKUP_NAMES: usize = 32;
/// Most addresses one direct test opens, and the longest it lasts.
pub const MAX_DIRECT_ADDRESSES: usize = 4;
pub const MAX_DIRECT_SECS: u32 = 15 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientMessage {
    pub id: u64,
    pub req: Request,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Hello,
    Start {
        profile: Box<Profile>,
        #[serde(default)]
        routing: Routing,
        #[serde(default)]
        dns: Option<String>,
        #[serde(default)]
        mtu: Option<u16>,
        /// The address the tunnel is checked against; Google's when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probe: Option<String>,
        /// Another VPN's adapter to send the tunnel through, when that VPN blocks the physical adapter.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interface: Option<String>,
        /// Report success once the adapter is up and check right after. A failed check stops VPN mode with an error
        /// that starts with QUICK_CHECK_FAILED. For a server that passed a test moments ago.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        quick: bool,
        /// Check lookups and traffic through the adapter before reporting success, as when a running connection
        /// should stay if VPN mode fails. Otherwise a start reports success once the server answers, and checks
        /// the adapter right after.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        check_first: bool,
        /// Block traffic outside TunRay's tunnel until Stop, or a Start without this. Needs KILL_SWITCH_VERSION.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kill_switch: Option<KillOptions>,
        /// Split the TLS hello of the connection to the server. Typed numbers only, checked by `validate_fragment`.
        /// Needs FRAGMENT_VERSION.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fragment: Option<vpn_core::antifilter::Fragment>,
    },
    Stop,
    Status,
    /// New rules for the running session, applied without restarting it. Fails when no session can take them, and the
    /// caller then reconnects instead.
    SetRouting {
        #[serde(default)]
        routing: Routing,
    },
    /// Moves the running session to another server, or dials the same one another way, without restarting it. Fails
    /// when the session or the server can't, and the caller then sends a Start instead. Needs SWAP_VERSION.
    SwapServer {
        profile: Box<Profile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        probe: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fragment: Option<vpn_core::antifilter::Fragment>,
        /// Ask the new server for the test address first. Not needed for one that just answered.
        #[serde(default)]
        check: bool,
        /// Reset the connections to the old server, so apps reconnect through the new one at once.
        #[serde(default)]
        reset: bool,
    },
    /// Turns the kill switch on, changes it or turns it off for the running session. Needs SWAP_VERSION. From
    /// HOLD_BLOCK_VERSION on it also turns it on without a session, which blocks traffic until a Start or a Stop.
    SetKillSwitch {
        #[serde(default)]
        kill_switch: Option<KillOptions>,
    },
    /// Lets apps reach these addresses outside the tunnel for `secs` while the kill switch is on, to test a server on
    /// the user's own line. It ends by itself, with a Stop and with the kill switch. No addresses end it now. Needs
    /// DIRECT_TEST_VERSION.
    DirectTest {
        #[serde(default)]
        addresses: Vec<String>,
        #[serde(default)]
        secs: u32,
    },
    /// Resets apps' loopback connections to the engine's own ports (App ports, Whole PC), so they reconnect and new
    /// rules reach them. Connections whose app-side port is in `keep` stay open.
    ResetConnections {
        ports: Vec<u16>,
        #[serde(default)]
        keep: Vec<u16>,
    },
    /// Ends VPN mode like Stop, but leaves the kill switch's block on. Needs HOLD_BLOCK_VERSION.
    Hold,
    /// Disconnects the other VPNs that take all traffic, for a start the user asked for. The service finds them itself
    /// and replies with a `TakenOver`. With `kill_switch`, the block is up before they go down. Needs
    /// TAKE_OVER_VERSION.
    TakeOver {
        #[serde(default)]
        kill_switch: Option<KillOptions>,
    },
    /// Looks server names up from the service. While the kill switch blocks traffic, Windows' own resolver can't
    /// reach the network, and the service still can. Needs KILL_SWITCH_VERSION.
    Lookup {
        names: Vec<String>,
    },
    /// Bytes apps sent and received through VPN mode's Xray since it started. Replies with a `Traffic`, or null when
    /// no Xray runs (OpenVPN on its own). Needs TRAFFIC_VERSION.
    Traffic,
    /// The service's decoy relay, for the engine on macOS, where only root can send a decoy. Null anywhere else, since
    /// the relay would be a way past the kill switch there. Needs DECOY_RELAY_VERSION.
    DecoyRelay,
}

/// The names of the other VPNs that were disconnected, and of those still on. Either all of them could go, or none
/// was touched.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct TakenOver {
    pub off: Vec<String>,
    pub left: Vec<String>,
}

/// Counters of the running session's Xray. `session` changes with every start, so the engine can tell a new Xray's
/// counters, which start from zero again, from the old one's.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Traffic {
    pub session: u64,
    pub up: u64,
    pub down: u64,
    /// What came back from the server alone. Added in SWAP_VERSION.
    #[serde(default)]
    pub server_down: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct KillOptions {
    /// Let traffic to the local network (private, link-local and multicast addresses) through.
    #[serde(default)]
    pub allow_lan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerMessage {
    Reply { id: u64, ok: bool, data: Value },
    Push { event: Event },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// One line of Xray output (access log and warnings), sent only while VPN mode runs.
    Log { line: String },
    /// Sent whenever the status changes, for example when Xray gives up and VPN mode turns off.
    Status { status: Status },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hello {
    pub version: u32,
    pub build: String,
    /// False when the service runs without administrator rights (run-console from a normal shell).
    pub elevated: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Starting,
    Running,
    Stopping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Status {
    pub running: bool,
    pub phase: Phase,
    pub profile: Option<String>,
    pub verified_ms: Option<u32>,
    pub adapter: Option<String>,
    pub error: Option<String>,
    /// The kill switch is on and no session runs, so traffic outside TunRay's tunnel is blocked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocking: bool,
    /// What a start is doing, while it runs. Older engines ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<StartStage>,
}

/// A step of an OpenVPN start, for the app to show under the server it connects to.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum StartStage {
    /// OpenVPN tries server address `n` of `of`.
    Address { n: u32, of: u32 },
    /// The server answered, and OpenVPN signs in.
    SigningIn,
    /// The server refused the sign-in, and OpenVPN tries again: try `n` of `of`.
    Refused { n: u32, of: u32 },
}

#[derive(Debug, Clone)]
pub struct StartPlan {
    pub profile: Profile,
    pub routing: Routing,
    pub dns: Option<IpAddr>,
    pub mtu: Option<u16>,
    pub probe: String,
    pub interface: Option<String>,
    pub quick: bool,
    pub check_first: bool,
    pub kill_switch: Option<KillOptions>,
    pub fragment: Option<vpn_core::antifilter::Fragment>,
}

fn check_strings(v: &Value, path: &str) -> Result<(), String> {
    match v {
        Value::String(s) => {
            if s.len() > MAX_STRING {
                return Err(format!("{path} is too long"));
            }
            if s.chars().any(char::is_control) {
                return Err(format!("{path} contains a control character"));
            }
            Ok(())
        }
        Value::Array(a) => a.iter().enumerate().try_for_each(|(i, x)| check_strings(x, &format!("{path}[{i}]"))),
        Value::Object(m) => m.iter().try_for_each(|(k, x)| {
            if k.len() > 128 || k.chars().any(char::is_control) {
                return Err(format!("{path} has a bad key"));
            }
            check_strings(x, &format!("{path}.{k}"))
        }),
        _ => Ok(()),
    }
}

/// Keys inside XHTTP `extra` that would make Xray read or write files, or leave the tunnel's
/// socket rules (certificate and key files, TLS key logs, sockopt).
const FORBIDDEN_EXTRA_KEYS: &[&str] = &["file", "log", "certificate", "location", "asset", "sockopt"];

fn check_extra(v: &Value, depth: usize) -> Result<(), String> {
    if depth > MAX_EXTRA_DEPTH {
        return Err("XHTTP extra settings are nested too deeply".into());
    }
    match v {
        Value::Object(m) => m.iter().try_for_each(|(k, x)| {
            let lower = k.to_ascii_lowercase();
            if FORBIDDEN_EXTRA_KEYS.iter().any(|f| lower.contains(f)) {
                return Err(format!("XHTTP extra setting “{k}” isn't allowed in VPN mode"));
            }
            check_extra(x, depth + 1)
        }),
        Value::Array(a) => a.iter().try_for_each(|x| check_extra(x, depth + 1)),
        _ => Ok(()),
    }
}

fn valid_address(a: &str) -> bool {
    if a.parse::<IpAddr>().is_ok() {
        return true;
    }
    !a.is_empty() && a.len() <= 253 && a.split('.').all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

pub fn validate_profile(p: &Profile) -> Result<(), String> {
    // An OpenVPN config is multi-line text, so it gets its own check: it must already be sanitised, since the service
    // runs OpenVPN as SYSTEM and anyone who can open this pipe can send one.
    let mut flat = p.clone();
    // The entry server rides along as JSON text, longer than other strings. It gets the same checks as a server.
    if let Some(via) = flat.extra.remove(vpn_core::chain::VIA) {
        if via.len() > MAX_ENTRY_BYTES {
            return Err("The entry server is too large".into());
        }
        let entry: Profile = serde_json::from_str(&via).map_err(|_| "The entry server can't be read".to_string())?;
        if entry.extra.contains_key(vpn_core::chain::VIA) || !vpn_core::chain::can_carry(&entry, p) {
            return Err("That entry server can't carry this server".into());
        }
        validate_profile(&entry).map_err(|e| format!("Entry server: {e}"))?;
    }
    if let Protocol::OpenVpn { config, auth, .. } = &mut flat.protocol {
        vpn_core::parse::ovpn::verify_clean(config).map_err(|e| format!("The OpenVPN config isn't allowed: {e}"))?;
        if let Some(a) = auth
            && (a.username.len() > 512 || a.password.len() > 512 || a.username.trim().is_empty())
        {
            return Err("The OpenVPN username or password is empty or too long".into());
        }
        config.clear();
    }
    let v = serde_json::to_value(&flat).map_err(|e| e.to_string())?;
    check_strings(&v, "profile")?;
    if p.name.trim().is_empty() || p.name.len() > MAX_NAME {
        return Err("The server name is empty or too long".into());
    }
    if !valid_address(&p.address) {
        return Err("The server address isn't a host name or IP address".into());
    }
    if p.port == 0 {
        return Err("The server port is 0".into());
    }
    if p.extra.len() > 64 {
        return Err("The server has too many extra fields".into());
    }
    match &p.protocol {
        Protocol::Wireguard { address, reserved, .. } if address.len() > 8 || reserved.as_ref().is_some_and(|r| r.len() > 3) => {
            return Err("The WireGuard settings are out of range".into());
        }
        Protocol::Masque { private_key, public_key, address, .. } if private_key.trim().is_empty() || public_key.trim().is_empty() || address.is_empty() || address.len() > 2 => {
            return Err("The WARP MASQUE settings are out of range".into());
        }
        _ => {}
    }
    if let Security::Tls { alpn, .. } = &p.security
        && alpn.len() > 8
    {
        return Err("Too many ALPN values".into());
    }
    if let Transport::Xhttp { extra: Some(extra), .. } = &p.transport {
        if !extra.is_object() {
            return Err("XHTTP extra settings must be an object".into());
        }
        if serde_json::to_vec(extra).map(|b| b.len()).unwrap_or(usize::MAX) > MAX_EXTRA_BYTES {
            return Err("XHTTP extra settings are too large".into());
        }
        check_extra(extra, 0)?;
    }
    Ok(())
}

/// Checks every rule and rewrites its matcher to the engine's normal form. Anything Xray would
/// treat as a file reference (`ext:`, `geosite:`) fails here.
pub fn validate_routing(r: &Routing) -> Result<Routing, String> {
    if r.rules.len() > MAX_RULES {
        return Err(format!("Too many rules (the limit is {MAX_RULES})"));
    }
    let v = serde_json::to_value(r).map_err(|e| e.to_string())?;
    check_strings(&v, "routing")?;
    let mut out = r.clone();
    for rule in &mut out.rules {
        if rule.id.len() > 128 || rule.preset.as_ref().is_some_and(|p| p.len() > 64) {
            return Err("A rule id is too long".into());
        }
        rule.matcher = vpn_core::routing::normalize(&rule.matcher).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn validate_start(profile: &Profile, routing: &Routing, dns: Option<&str>, mtu: Option<u16>, probe: Option<&str>, interface: Option<&str>) -> Result<StartPlan, String> {
    validate_profile(profile)?;
    let routing = validate_routing(routing)?;
    let dns = match dns.map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(s) => {
            let ip: IpAddr = s.parse().map_err(|_| format!("“{}” isn't an IP address", s.chars().take(64).collect::<String>()))?;
            if ip.is_unspecified() || ip.is_multicast() {
                return Err("The DNS address can't be used".into());
            }
            Some(ip)
        }
    };
    if let Some(m) = mtu
        && !MTU_RANGE.contains(&m)
    {
        return Err(format!("MTU must be between {} and {}", MTU_RANGE.start(), MTU_RANGE.end()));
    }
    let probe = match probe.map(str::trim).filter(|s| !s.is_empty()) {
        None => vpn_core::tester::DEFAULT_PROBE.to_string(),
        Some(s) if s.len() <= 512 && !s.chars().any(char::is_control) && (s.starts_with("https://") || s.starts_with("http://")) => s.to_string(),
        Some(_) => return Err("The test address must be a web address".into()),
    };
    let interface = match interface.map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(s) if s.len() <= 256 && !s.chars().any(char::is_control) => Some(s.to_string()),
        Some(_) => return Err("The adapter name isn't valid".into()),
    };
    Ok(StartPlan { profile: profile.clone(), routing, dns, mtu, probe, interface, quick: false, check_first: false, kill_switch: None, fragment: None })
}

/// What SwapServer takes, checked as for a Start.
pub fn validate_swap(profile: &Profile, probe: Option<&str>, fragment: Option<vpn_core::antifilter::Fragment>) -> Result<StartPlan, String> {
    let mut plan = validate_start(profile, &Routing::default(), None, None, probe, None)?;
    plan.fragment = validate_fragment(fragment)?;
    if !vpn_core::xray::config::swappable(&plan.profile) {
        return Err("This server needs a fresh start".into());
    }
    Ok(plan)
}

/// The TLS hello split for a Start: its ranges inside Xray's limits, and the packets either "tlshello" or a range.
pub fn validate_fragment(f: Option<vpn_core::antifilter::Fragment>) -> Result<Option<vpn_core::antifilter::Fragment>, String> {
    if let Some(f) = &f {
        f.validate()?;
    }
    Ok(f)
}

/// Names for Lookup: host names only, each once, a few dozen at most.
pub fn validate_lookup(names: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let n = n.trim().trim_end_matches('.').to_ascii_lowercase();
        if n.parse::<IpAddr>().is_ok() || !valid_address(&n) {
            return Err(format!("“{}” isn't a host name", n.chars().take(64).collect::<String>()));
        }
        if !out.contains(&n) {
            out.push(n);
        }
    }
    if out.is_empty() || out.len() > MAX_LOOKUP_NAMES {
        return Err(format!("Give between 1 and {MAX_LOOKUP_NAMES} names"));
    }
    Ok(out)
}

/// An address on the public internet. Local ones have their own switch, and a whole range can't be written as one.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || o[0] == 0 || o[0] >= 240 || (o[0] == 100 && o[1] & 0xc0 == 64))
        }
        IpAddr::V6(a) => a.segments()[0] & 0xe000 == 0x2000,
    }
}

/// Addresses and seconds for DirectTest. None ends the test.
pub fn validate_direct(addresses: &[String], secs: u32) -> Result<Option<(Vec<IpAddr>, u32)>, String> {
    if addresses.is_empty() {
        return Ok(None);
    }
    if addresses.len() > MAX_DIRECT_ADDRESSES {
        return Err(format!("A direct test takes up to {MAX_DIRECT_ADDRESSES} addresses"));
    }
    if !(1..=MAX_DIRECT_SECS).contains(&secs) {
        return Err(format!("A direct test lasts up to {} minutes", MAX_DIRECT_SECS / 60));
    }
    let mut out = Vec::new();
    for a in addresses {
        let ip = a.parse::<IpAddr>().ok().filter(|ip| is_public(*ip)).ok_or("A direct test needs the server's own internet address")?;
        if !out.contains(&ip) {
            out.push(ip);
        }
    }
    Ok(Some((out, secs)))
}

/// The engine's SOCKS, HTTP and Windows proxy ports, plus one spare.
pub const MAX_RESET_PORTS: usize = 4;
/// Far above the connections one PC keeps open through a local proxy.
pub const MAX_RESET_KEEP: usize = 8192;

/// Ports for ResetConnections: at least one, a few at most, none below 1024, so no system service is touched. Only
/// loopback connections are ever reset, which the service enforces where it picks them.
pub fn validate_reset(ports: &[u16], keep: &[u16]) -> Result<(Vec<u16>, Vec<u16>), String> {
    let mut p = ports.to_vec();
    p.sort_unstable();
    p.dedup();
    if p.is_empty() || p.len() > MAX_RESET_PORTS {
        return Err(format!("Give between 1 and {MAX_RESET_PORTS} local ports"));
    }
    if p.iter().any(|&x| x < 1024) {
        return Err("Local ports below 1024 can't be reset".into());
    }
    if keep.len() > MAX_RESET_KEEP {
        return Err("Too many connections to keep".into());
    }
    let mut k: Vec<u16> = keep.iter().copied().filter(|&x| x != 0).collect();
    k.sort_unstable();
    k.dedup();
    Ok((p, k))
}

/// Appends the next line to `buf`, without its newline, and never lets it grow past `max`. False at the end of the
/// stream. The caller clears `buf` after using a line. Safe to cancel: a line half read when the caller gives up
/// stays in `buf`, and the next call finishes it.
pub async fn read_line_capped<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R, buf: &mut Vec<u8>, max: usize) -> std::io::Result<bool> {
    use tokio::io::AsyncBufReadExt;
    loop {
        let avail = r.fill_buf().await?;
        if avail.is_empty() {
            return Ok(!buf.is_empty());
        }
        if let Some(i) = avail.iter().position(|&b| b == b'\n') {
            buf.extend_from_slice(&avail[..i]);
            r.consume(i + 1);
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            return Ok(true);
        }
        let n = avail.len();
        buf.extend_from_slice(avail);
        r.consume(n);
        if buf.len() > max {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "request line too long"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use vpn_core::routing::{Action, Rule};

    fn profile() -> Profile {
        serde_json::from_value(json!({
            "id": "abc", "name": "Test", "address": "example.com", "port": 443,
            "protocol": { "kind": "vless", "id": "00000000-0000-0000-0000-000000000000", "flow": null, "encryption": "none" },
            "transport": { "kind": "ws", "path": "/ws", "host": null },
            "security": { "kind": "tls", "sni": null, "alpn": [], "fingerprint": null, "allow_insecure": false },
            "extra": {}
        }))
        .unwrap()
    }

    #[test]
    fn parses_requests() {
        let m: ClientMessage = serde_json::from_str(r#"{"id":1,"req":{"type":"hello"}}"#).unwrap();
        assert!(matches!(m.req, Request::Hello));
        let m: ClientMessage = serde_json::from_str(r#"{"id":2,"req":{"type":"status"}}"#).unwrap();
        assert!(matches!(m.req, Request::Status));
        let m: ClientMessage = serde_json::from_str(r#"{"id":3,"req":{"type":"stop"}}"#).unwrap();
        assert!(matches!(m.req, Request::Stop));
        let line = json!({ "id": 4, "req": { "type": "start", "profile": profile() } }).to_string();
        let m: ClientMessage = serde_json::from_str(&line).unwrap();
        let Request::Start { routing, dns, mtu, .. } = m.req else { panic!() };
        assert!(routing.rules.is_empty() && dns.is_none() && mtu.is_none());
    }

    #[test]
    fn traffic_round_trips() {
        let line = serde_json::to_string(&ClientMessage { id: 9, req: Request::Traffic }).unwrap();
        assert_eq!(line, r#"{"id":9,"req":{"type":"traffic"}}"#);
        assert!(matches!(serde_json::from_str::<ClientMessage>(&line).unwrap().req, Request::Traffic));
        let t = Traffic { session: 3, up: 1_200, down: 9_000_000, server_down: 0 };
        let v = serde_json::to_value(t).unwrap();
        assert_eq!(v, json!({ "session": 3, "up": 1_200, "down": 9_000_000, "server_down": 0 }));
        assert_eq!(serde_json::from_value::<Traffic>(v).unwrap(), t);
        assert_eq!(serde_json::from_value::<Traffic>(json!({ "session": 3, "up": 1_200, "down": 9_000_000 })).unwrap(), t, "an older service leaves it out");
        const { assert!(TRAFFIC_VERSION <= PROTOCOL_VERSION && SWAP_VERSION <= PROTOCOL_VERSION) };
    }

    fn warp() -> Profile {
        let keys = vpn_core::warp::Keys { private_key: "a2V5".into(), public_key: "cHVi".into(), address: vec!["172.16.0.2/32".into()], ..Default::default() };
        vpn_core::warp::profile(&keys, "WARP", &vpn_core::warp::Options { http2: true, sni: "chatgpt.com".into(), ..Default::default() })
    }

    #[test]
    fn a_warp_server_and_an_entry_server_are_checked_like_any_server() {
        assert_eq!(validate_profile(&warp()), Ok(()));
        let mut keyless = warp();
        if let Protocol::Masque { address, .. } = &mut keyless.protocol {
            address.clear();
        }
        assert!(validate_profile(&keyless).is_err());
        let behind = vpn_core::chain::attach(&profile(), &warp());
        assert_eq!(validate_profile(&behind), Ok(()));
        // The entry's own fields get the same checks, and it can't be OpenVPN or have an entry of its own.
        let mut bad = warp();
        bad.name = "x\u{0}".into();
        assert!(validate_profile(&vpn_core::chain::attach(&profile(), &bad)).is_err());
        let mut nested = profile();
        nested.extra.insert(vpn_core::chain::VIA.into(), serde_json::to_string(&behind).unwrap());
        assert!(validate_profile(&nested).is_err());
        let mut huge = profile();
        huge.extra.insert(vpn_core::chain::VIA.into(), "x".repeat(MAX_ENTRY_BYTES + 1));
        assert!(validate_profile(&huge).is_err());
        let mut garbled = profile();
        garbled.extra.insert(vpn_core::chain::VIA.into(), "{".into());
        assert!(validate_profile(&garbled).is_err());
    }

    #[test]
    fn rejects_unknown_requests_and_raw_config_fields() {
        assert!(serde_json::from_str::<ClientMessage>(r#"{"id":1,"req":{"type":"run_config","config":{}}}"#).is_err());
        let line = json!({ "id": 1, "req": { "type": "start", "profile": profile(), "config": { "log": { "access": "C:\\x" } } } }).to_string();
        assert!(serde_json::from_str::<ClientMessage>(&line).is_err());
        let line = json!({ "id": 1, "req": { "type": "start", "profile": profile(), "log_path": "C:\\x" } }).to_string();
        assert!(serde_json::from_str::<ClientMessage>(&line).is_err());
    }

    #[test]
    fn reply_and_event_shapes() {
        let r = serde_json::to_value(ServerMessage::Reply { id: 7, ok: true, data: Value::Null }).unwrap();
        assert_eq!(r, json!({ "id": 7, "ok": true, "data": null }));
        let e = serde_json::to_value(ServerMessage::Push { event: Event::Log { line: "x".into() } }).unwrap();
        assert_eq!(e, json!({ "event": { "type": "log", "line": "x" } }));
        let s = serde_json::to_value(Status::default()).unwrap();
        assert_eq!(s, json!({ "running": false, "phase": "idle", "profile": null, "verified_ms": null, "adapter": null, "error": null }));
    }

    #[test]
    fn kill_switch_round_trips_and_stays_off_the_wire_when_unset() {
        let start = |kill: Option<KillOptions>| Request::Start {
            profile: Box::new(profile()),
            routing: Routing::default(),
            dns: None,
            mtu: None,
            probe: None,
            interface: None,
            quick: false,
            check_first: false,
            kill_switch: kill,
            fragment: None,
        };
        let v = serde_json::to_value(start(None)).unwrap();
        assert!(v.get("kill_switch").is_none(), "an older service would refuse the field");
        let v = serde_json::to_value(start(Some(KillOptions { allow_lan: true }))).unwrap();
        assert_eq!(v["kill_switch"], json!({ "allow_lan": true }));
        let back: Request = serde_json::from_value(v).unwrap();
        assert!(matches!(back, Request::Start { kill_switch: Some(KillOptions { allow_lan: true }), .. }));
        // An engine from before the kill switch sends no such field.
        let old = json!({ "type": "start", "profile": profile(), "dns": "1.1.1.1", "quick": true });
        assert!(matches!(serde_json::from_value::<Request>(old).unwrap(), Request::Start { kill_switch: None, .. }));
        let lan_default = json!({ "type": "start", "profile": profile(), "kill_switch": {} });
        assert!(matches!(serde_json::from_value::<Request>(lan_default).unwrap(), Request::Start { kill_switch: Some(KillOptions { allow_lan: false }), .. }));
        let junk = json!({ "type": "start", "profile": profile(), "kill_switch": { "allow_lan": true, "allow_app": "C:\\x.exe" } });
        assert!(serde_json::from_value::<Request>(junk).is_err());
        let junk = json!({ "type": "start", "profile": profile(), "kill_switch": { "allow_lan": true }, "permit": "all" });
        assert!(serde_json::from_value::<Request>(junk).is_err());
    }

    #[test]
    fn fragment_round_trips_and_bad_ranges_are_refused() {
        let line = json!({ "type": "start", "profile": profile(), "fragment": { "packets": "tlshello", "length": [100, 200], "delay": [10, 20] } });
        let Request::Start { fragment, .. } = serde_json::from_value::<Request>(line).unwrap() else { panic!() };
        assert_eq!(validate_fragment(fragment).unwrap(), Some(vpn_core::antifilter::Fragment::default()));
        let old = json!({ "type": "start", "profile": profile() });
        let Request::Start { fragment, .. } = serde_json::from_value::<Request>(old).unwrap() else { panic!() };
        assert_eq!(validate_fragment(fragment).unwrap(), None);
        for bad in [
            json!({ "packets": "0-3", "length": [1, 3], "delay": [0, 0] }),
            json!({ "packets": "tlshello", "length": [0, 3], "delay": [0, 0] }),
            json!({ "packets": "tlshello", "length": [1, 3], "delay": [5, 2000] }),
        ] {
            let line = json!({ "type": "start", "profile": profile(), "fragment": bad });
            let Request::Start { fragment, .. } = serde_json::from_value::<Request>(line).unwrap() else { panic!() };
            assert!(validate_fragment(fragment).is_err());
        }
        // Raw Xray settings can't ride along: only the three typed fields exist.
        for junk in [
            json!({ "packets": "tlshello", "length": [1, 3], "delay": [0, 0], "noises": [{ "type": "str", "packet": "x" }] }),
            json!({ "packets": "tlshello", "length": "1-3", "delay": [0, 0] }),
            json!({ "packets": "tlshello", "length": [1, 70000], "delay": [0, 0] }),
        ] {
            let line = json!({ "type": "start", "profile": profile(), "fragment": junk });
            assert!(serde_json::from_value::<Request>(line).is_err());
        }
        let wire = serde_json::to_value(Request::Start {
            profile: Box::new(profile()),
            routing: Routing::default(),
            dns: None,
            mtu: None,
            probe: None,
            interface: None,
            quick: false,
            check_first: false,
            kill_switch: None,
            fragment: None,
        })
        .unwrap();
        assert!(wire.get("fragment").is_none(), "an older service would refuse the field");
    }

    #[test]
    fn a_direct_test_takes_a_few_public_addresses_for_a_few_minutes() {
        let v = |a: &[&str], s| validate_direct(&a.iter().map(|x| x.to_string()).collect::<Vec<_>>(), s);
        assert_eq!(v(&[], 0), Ok(None));
        assert_eq!(v(&["8.8.4.4", "8.8.4.4", "2606:4700::1"], 60).unwrap().unwrap().0.len(), 2);
        for bad in [
            "0.0.0.0",
            "10.0.0.1",
            "127.0.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "::ffff:8.8.8.8",
            "8.8.8.8/0",
            "example.com",
            "",
        ] {
            assert!(v(&[bad], 60).is_err(), "{bad}");
        }
        assert!(v(&["8.8.8.8"], 0).is_err() && v(&["8.8.8.8"], MAX_DIRECT_SECS + 1).is_err());
        assert!(v(&["8.8.8.1", "8.8.8.2", "8.8.8.3", "8.8.8.4", "8.8.8.5"], 60).is_err());
    }

    #[test]
    fn blocking_shows_only_when_set() {
        let s = Status { blocking: true, ..Default::default() };
        assert_eq!(serde_json::to_value(&s).unwrap()["blocking"], json!(true));
        let back: Status = serde_json::from_value(json!({ "running": false, "phase": "idle", "profile": null, "verified_ms": null, "adapter": null, "error": null })).unwrap();
        assert!(!back.blocking);
    }

    #[test]
    fn lookup_names_are_checked() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(validate_lookup(&names(&["Srv.Example.com.", "srv.example.com", "b.example"])).unwrap(), ["srv.example.com", "b.example"]);
        for bad in ["1.2.3.4", "::1", "", "a b", "C:\\x", "x..y"] {
            assert!(validate_lookup(&names(&[bad])).is_err(), "{bad}");
        }
        assert!(validate_lookup(&[]).is_err());
        let many: Vec<String> = (0..MAX_LOOKUP_NAMES + 1).map(|i| format!("s{i}.example")).collect();
        assert!(validate_lookup(&many).is_err());
        let m: ClientMessage = serde_json::from_str(r#"{"id":1,"req":{"type":"lookup","names":["a.example"]}}"#).unwrap();
        assert!(matches!(m.req, Request::Lookup { ref names } if names == &["a.example"]));
        assert!(serde_json::from_str::<ClientMessage>(r#"{"id":1,"req":{"type":"lookup","names":["a.example"],"server":"9.9.9.9"}}"#).is_err());
    }

    #[test]
    fn accepts_a_normal_start() {
        let plan = validate_start(&profile(), &Routing::default(), Some("1.1.1.1"), Some(1400), None, None).unwrap();
        assert_eq!(plan.dns, Some("1.1.1.1".parse().unwrap()));
        assert_eq!(plan.probe, vpn_core::tester::DEFAULT_PROBE);
        assert!(validate_start(&profile(), &Routing::default(), None, None, Some("https://cp.cloudflare.com/generate_204"), None).is_ok());
        assert!(validate_start(&profile(), &Routing::default(), None, None, Some("file:///C:/x"), None).is_err());
        assert!(validate_start(&profile(), &Routing::default(), Some(""), None, None, None).unwrap().dns.is_none());
    }

    #[test]
    fn rejects_control_characters_and_long_fields() {
        let mut p = profile();
        p.name = "a\nb".into();
        assert!(validate_profile(&p).is_err());
        let mut p = profile();
        p.transport = Transport::Ws { path: "/x\r\nHost: y".into(), host: None };
        assert!(validate_profile(&p).is_err());
        let mut p = profile();
        p.transport = Transport::Ws { path: "a".repeat(MAX_STRING + 1), host: None };
        assert!(validate_profile(&p).is_err());
        let mut p = profile();
        p.extra.insert("k".into(), "v\u{0}".into());
        assert!(validate_profile(&p).is_err());
    }

    #[test]
    fn rejects_bad_addresses() {
        for a in ["", "/tmp/sock", "@abstract", "a b", "x..y", "-x.com", "C:\\Windows"] {
            let mut p = profile();
            p.address = a.into();
            assert!(validate_profile(&p).is_err(), "{a}");
        }
        for a in ["1.2.3.4", "::1", "srv-1.example.org", "x_y.example"] {
            let mut p = profile();
            p.address = a.into();
            assert!(validate_profile(&p).is_ok(), "{a}");
        }
        let mut p = profile();
        p.port = 0;
        assert!(validate_profile(&p).is_err());
    }

    #[test]
    fn xhttp_extra_cannot_reach_files() {
        let with = |extra: Value| {
            let mut p = profile();
            p.transport = Transport::Xhttp { path: "/".into(), host: None, mode: None, extra: Some(extra) };
            validate_profile(&p)
        };
        assert!(with(json!({ "xPaddingBytes": "100-1000", "xmux": { "maxConcurrency": "16-32" } })).is_ok());
        assert!(with(json!({ "downloadSettings": { "address": "x.com", "tlsSettings": { "certificates": [{ "certificateFile": "C:\\a" }] } } })).is_err());
        assert!(with(json!({ "downloadSettings": { "tlsSettings": { "masterKeyLog": "C:\\Windows\\x" } } })).is_err());
        assert!(with(json!({ "downloadSettings": { "sockopt": { "interface": "Wi-Fi" } } })).is_err());
        assert!(with(json!(["not", "an", "object"])).is_err());
        let mut deep = json!(1);
        for _ in 0..20 {
            deep = json!({ "a": deep });
        }
        assert!(with(deep).is_err());
    }

    #[test]
    fn accepts_hysteria2() {
        let mut p = profile();
        p.protocol = Protocol::Hysteria2 { password: "x".into(), obfs: None, obfs_password: None };
        assert!(validate_profile(&p).is_ok());
    }

    #[test]
    fn accepts_socks_and_http_proxies_with_checked_fields() {
        for protocol in [Protocol::Socks { user: Some("u".into()), pass: Some("p".into()) }, Protocol::Http { user: None, pass: None }] {
            let mut p = profile();
            p.protocol = protocol.clone();
            assert!(validate_profile(&p).is_ok(), "{protocol:?}");
            p.address = "bad host/name".into();
            assert!(validate_profile(&p).is_err(), "{protocol:?}");
        }
        let mut p = profile();
        p.protocol = Protocol::Socks { user: Some("u\nx".into()), pass: None };
        assert!(validate_profile(&p).is_err());
        p.protocol = Protocol::Http { user: Some("u".into()), pass: Some("p".repeat(MAX_STRING + 1)) };
        assert!(validate_profile(&p).is_err());
    }

    #[test]
    fn routing_is_normalized_and_file_matchers_fail() {
        let rule = |m: &str| Rule { id: "r".into(), matcher: m.into(), action: Action::Direct, enabled: true, preset: None };
        let r = validate_routing(&Routing { rules: vec![rule("Example.COM"), rule("10.0.0.0/8")], ..Default::default() }).unwrap();
        assert_eq!(r.rules[0].matcher, "domain:example.com");
        assert_eq!(r.rules[1].matcher, "10.0.0.0/8");
        for bad in ["ext:C:\\x.dat:tag", "geosite:cn", "regexp:.*", "a\nb", ""] {
            assert!(validate_routing(&Routing { rules: vec![rule(bad)], ..Default::default() }).is_err(), "{bad}");
        }
        let many = Routing { rules: (0..MAX_RULES + 1).map(|_| rule("example.com")).collect(), ..Default::default() };
        assert!(validate_routing(&many).is_err());
    }

    #[test]
    fn dns_and_mtu_are_checked() {
        let p = profile();
        let r = Routing::default();
        assert!(validate_start(&p, &r, Some("dns.google"), None, None, None).is_err());
        assert!(validate_start(&p, &r, Some("0.0.0.0"), None, None, None).is_err());
        assert!(validate_start(&p, &r, Some("1.1.1.1\n"), None, None, None).is_ok());
        assert!(validate_start(&p, &r, None, Some(100), None, None).is_err());
        assert!(validate_start(&p, &r, None, Some(65000), None, None).is_err());
        assert!(validate_start(&p, &r, None, Some(1500), None, None).is_ok());
    }

    #[test]
    fn reset_ports_are_checked() {
        assert_eq!(validate_reset(&[10881, 10880, 10880], &[0, 5, 5]).unwrap(), (vec![10880, 10881], vec![5]));
        assert!(validate_reset(&[], &[]).is_err());
        assert!(validate_reset(&[10880, 10881, 10882, 10883, 10884], &[]).is_err());
        assert!(validate_reset(&[445], &[]).is_err());
        assert!(validate_reset(&[10880], &vec![1u16; MAX_RESET_KEEP + 1]).is_err());
        let m: ClientMessage = serde_json::from_str(r#"{"id":1,"req":{"type":"reset_connections","ports":[10880]}}"#).unwrap();
        assert!(matches!(m.req, Request::ResetConnections { ref ports, ref keep } if ports == &[10880] && keep.is_empty()));
        assert!(serde_json::from_str::<ClientMessage>(r#"{"id":1,"req":{"type":"reset_connections","ports":[10880],"address":"10.0.0.1"}}"#).is_err());
    }

    #[test]
    fn a_start_stage_travels_and_older_statuses_still_read() {
        let s = Status { phase: Phase::Starting, stage: Some(StartStage::Address { n: 2, of: 3 }), ..Default::default() };
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains(r#""stage":{"step":"address","n":2,"of":3}"#), "{text}");
        assert_eq!(serde_json::from_str::<Status>(&text).unwrap(), s);
        let old: Status = serde_json::from_str(r#"{"running":false,"phase":"starting","profile":"a","verified_ms":null,"adapter":null,"error":null}"#).unwrap();
        assert_eq!(old.stage, None);
        assert!(!serde_json::to_string(&Status::default()).unwrap().contains("stage"));
    }

    #[tokio::test]
    async fn line_reader_caps_length() {
        let data = b"{\"id\":1}\r\nsecond\n".to_vec();
        let mut r = tokio::io::BufReader::new(&data[..]);
        let mut buf = Vec::new();
        assert!(read_line_capped(&mut r, &mut buf, 64).await.unwrap());
        assert_eq!(buf, b"{\"id\":1}");
        buf.clear();
        assert!(read_line_capped(&mut r, &mut buf, 64).await.unwrap());
        assert_eq!(buf, b"second");
        buf.clear();
        assert!(!read_line_capped(&mut r, &mut buf, 64).await.unwrap());

        let long = vec![b'a'; 10_000];
        let mut r = tokio::io::BufReader::with_capacity(512, &long[..]);
        assert!(read_line_capped(&mut r, &mut buf, 1024).await.is_err());
    }

    #[tokio::test]
    async fn a_line_read_in_two_tries_arrives_whole() {
        use tokio::io::AsyncWriteExt;
        let (mut w, r) = tokio::io::duplex(64);
        let mut r = tokio::io::BufReader::new(r);
        let mut buf = Vec::new();
        w.write_all(b"{\"id\":7,").await.unwrap();
        let first = tokio::time::timeout(std::time::Duration::from_millis(50), read_line_capped(&mut r, &mut buf, 1024)).await;
        assert!(first.is_err(), "the half line can't complete yet");
        w.write_all(
            b"\"ok\":true}
",
        )
        .await
        .unwrap();
        assert!(read_line_capped(&mut r, &mut buf, 1024).await.unwrap());
        assert_eq!(buf, b"{\"id\":7,\"ok\":true}");
    }
}

#[cfg(test)]
mod openvpn_tests {
    use super::*;

    fn ovpn(extra: &str) -> Profile {
        let mut p = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 443\nproto tcp\n<ca>\nsynthetic\n</ca>\n", Some("Test")).unwrap().profile;
        if let Protocol::OpenVpn { config, .. } = &mut p.protocol {
            config.push_str(extra);
        }
        p
    }

    #[test]
    fn a_sanitised_openvpn_config_passes() {
        assert!(validate_profile(&ovpn("")).is_ok());
    }

    #[test]
    fn a_config_that_was_not_sanitised_is_refused() {
        for bad in ["up evil.bat\n", "script-security 2\n", "ca C:\\x.crt\n", "management 127.0.0.1 1\n", "log C:\\Windows\\x\n"] {
            let e = validate_profile(&ovpn(bad)).unwrap_err();
            assert!(e.contains("OpenVPN config isn't allowed"), "{bad}: {e}");
        }
    }

    #[test]
    fn sign_in_details_are_bounded() {
        let mut p = ovpn("");
        if let Protocol::OpenVpn { auth, .. } = &mut p.protocol {
            *auth = Some(vpn_core::model::OvpnAuth { username: " ".into(), password: "x".into() });
        }
        assert!(validate_profile(&p).is_err());
    }
}
